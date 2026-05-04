use super::{AppState, input_handler, viewer_asset_handler, viewer_handler};

pub fn start_raw_video_proxy(gst_port: u16) -> u16 {
    let listener = std::net::TcpListener::bind("0.0.0.0:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for mut client_stream in listener.incoming().flatten() {
            std::thread::spawn(move || {
                use std::io::{Read, Write};
                let mut buf = [0; 1024];
                let _ = client_stream.read(&mut buf);
                let header = "HTTP/1.0 200 OK
Content-Type: multipart/x-mixed-replace; boundary=ThisRandomString
Cache-Control: no-cache, private
Pragma: no-cache
Access-Control-Allow-Origin: *

";
                if client_stream.write_all(header.as_bytes()).is_err() {
                    return;
                }
                if let Ok(mut gst_stream) = std::net::TcpStream::connect(("127.0.0.1", gst_port)) {
                    let _ = std::io::copy(&mut gst_stream, &mut client_stream);
                }
            });
        }
    });
    port
}

pub fn start_axum_server(
    state: AppState,
    shutdown_rx: std::sync::mpsc::Receiver<()>,
) -> (std::thread::JoinHandle<()>, u16) {
    let (port_tx, port_rx) = std::sync::mpsc::channel();
    let handle = std::thread::spawn(move || {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async move {
            let app = axum::Router::new()
                .route("/input", axum::routing::post(input_handler))
                .route(
                    "/viewer-assets/{*path}",
                    axum::routing::get(viewer_asset_handler),
                )
                .route("/viewer.html", axum::routing::get(viewer_handler))
                .route("/", axum::routing::get(viewer_handler))
                .layer(tower_http::cors::CorsLayer::permissive())
                .with_state(state);
            let axum_listener = tokio::net::TcpListener::bind("0.0.0.0:0").await.unwrap();
            let app_port = axum_listener.local_addr().unwrap().port();
            let _ = port_tx.send(app_port);
            axum::serve(axum_listener, app)
                .with_graceful_shutdown(async move {
                    let _ = shutdown_rx.recv();
                })
                .await
                .unwrap();
        });
    });
    let port = port_rx.recv().unwrap();
    (handle, port)
}
