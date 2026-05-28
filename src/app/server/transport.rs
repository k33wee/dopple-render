use super::viewer::stream_handler;
use super::{
    AppState, ServerSecurityMode, TlsStatus, auth_login_handler, auth_logout_handler,
    auth_status_handler, input_handler, stream_status_handler, viewer_asset_handler,
    viewer_handler,
};

pub fn start_axum_server(
    state: AppState,
    security_mode: ServerSecurityMode,
    tls_status: Option<TlsStatus>,
    shutdown_rx: std::sync::mpsc::Receiver<()>,
    requested_port: u16,
) -> Result<(std::thread::JoinHandle<()>, u16), String> {
    let listener = std::net::TcpListener::bind(("0.0.0.0", requested_port))
        .map_err(|e| format!("Failed to bind API listener: {}", e))?;
    listener
        .set_nonblocking(true)
        .map_err(|e| format!("Failed to set listener non-blocking mode: {}", e))?;
    let port = listener
        .local_addr()
        .map_err(|e| format!("Failed to read API listener address: {}", e))?
        .port();

    let (port_tx, port_rx) = std::sync::mpsc::channel::<Result<u16, String>>();
    let handle = std::thread::spawn(move || {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async move {
            let state_for_shutdown = state.clone();
            let app = axum::Router::new()
                .route("/auth/status", axum::routing::get(auth_status_handler))
                .route("/auth/login", axum::routing::post(auth_login_handler))
                .route("/auth/logout", axum::routing::post(auth_logout_handler))
                .route("/stream/status", axum::routing::get(stream_status_handler))
                .route("/stream", axum::routing::get(stream_handler))
                .route("/input", axum::routing::post(input_handler))
                .route(
                    "/viewer-assets/{*path}",
                    axum::routing::get(viewer_asset_handler),
                )
                .route("/viewer.html", axum::routing::get(viewer_handler))
                .route("/", axum::routing::get(viewer_handler))
                .layer(tower_http::cors::CorsLayer::permissive())
                .with_state(state);

            match security_mode {
                ServerSecurityMode::InsecureHttp => {
                    let axum_listener = match tokio::net::TcpListener::from_std(listener) {
                        Ok(listener) => listener,
                        Err(err) => {
                            let _ = port_tx.send(Err(format!(
                                "Failed to convert std listener to tokio: {}",
                                err
                            )));
                            log::error!("Failed to convert std listener to tokio: {}", err);
                            return;
                        }
                    };

                    let _ = port_tx.send(Ok(port));

                    if let Err(err) = axum::serve(axum_listener, app)
                        .with_graceful_shutdown(async move {
                            let _ = shutdown_rx.recv();
                            state_for_shutdown.gst_runtime.stop();
                        })
                        .await
                    {
                        log::error!("HTTP server failed: {}", err);
                    }
                }
                ServerSecurityMode::SecureLanTls => {
                    let Some(tls_status) = tls_status else {
                        let _ = port_tx.send(Err(
                            "TLS mode requested without certificate paths".to_string()
                        ));
                        log::error!("TLS mode requested without certificate paths");
                        return;
                    };

                    let rustls_cfg = match axum_server::tls_rustls::RustlsConfig::from_pem_file(
                        &tls_status.cert_path,
                        &tls_status.key_path,
                    )
                    .await
                    {
                        Ok(cfg) => cfg,
                        Err(err) => {
                            let _ = port_tx.send(Err(format!(
                                "Failed to load TLS cert {} and key {}: {}",
                                tls_status.cert_path.display(),
                                tls_status.key_path.display(),
                                err
                            )));
                            log::error!(
                                "Failed to load TLS cert {} and key {}: {}",
                                tls_status.cert_path.display(),
                                tls_status.key_path.display(),
                                err
                            );
                            return;
                        }
                    };

                    let server = match axum_server::from_tcp_rustls(listener, rustls_cfg) {
                        Ok(server) => server,
                        Err(err) => {
                            let _ = port_tx.send(Err(format!(
                                "Failed to create TLS server from listener: {}",
                                err
                            )));
                            log::error!("Failed to create TLS server from listener: {}", err);
                            return;
                        }
                    };

                    let _ = port_tx.send(Ok(port));

                    let handle = axum_server::Handle::new();
                    let shutdown_handle = handle.clone();
                    let state_for_shutdown = state_for_shutdown.clone();
                    std::thread::spawn(move || {
                        let _ = shutdown_rx.recv();
                        state_for_shutdown.gst_runtime.stop();
                        shutdown_handle.graceful_shutdown(Some(std::time::Duration::from_secs(2)));
                    });

                    if let Err(err) = server.handle(handle).serve(app.into_make_service()).await {
                        log::error!("HTTPS server failed: {}", err);
                    }
                }
            }
        });
    });

    let startup = port_rx
        .recv()
        .map_err(|e| format!("Failed to receive API server startup state: {}", e))?;
    let port = startup?;
    Ok((handle, port))
}
