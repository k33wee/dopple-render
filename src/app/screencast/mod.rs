mod metadata;
mod runtime;

use ashpd::desktop::PersistMode;
use ashpd::desktop::screencast::{
    CursorMode, OpenPipeWireRemoteOptions, Screencast, SelectSourcesOptions, SourceType,
    StartCastOptions,
};
use std::net::TcpListener;
use std::os::fd::IntoRawFd;

use crate::app::MirrorResult;
use crate::app::server::{
    AppState, AuthState, ServerSecurityMode, ensure_lan_tls_certificate, start_axum_server,
};
use crate::app::window_watcher::spawn_watcher;

use metadata::extract_selected_stream;
use runtime::{create_mouse_uinput_device, create_pen_uinput_device, spawn_gstreamer};

pub async fn request_screencast(
    restore_token: Option<String>,
    security_mode: ServerSecurityMode,
    access_password: Option<String>,
) -> MirrorResult {
    let proxy = Screencast::new()
        .await
        .map_err(|e| format!("Failed to create Screencast proxy: {}", e))?;

    let session = proxy
        .create_session(Default::default())
        .await
        .map_err(|e| format!("Failed to create session: {}", e))?;

    let available_modes = proxy
        .available_cursor_modes()
        .await
        .map_err(|e| format!("Failed to query available cursor modes: {}", e))?;
    log::info!("Available cursor modes: {:?}", available_modes);

    let cursor_mode = if available_modes.contains(CursorMode::Metadata) {
        CursorMode::Metadata
    } else if available_modes.contains(CursorMode::Embedded) {
        CursorMode::Embedded
    } else {
        CursorMode::Hidden
    };
    log::info!("Using cursor mode: {:?}", cursor_mode);

    proxy
        .select_sources(
            &session,
            SelectSourcesOptions::default()
                .set_cursor_mode(cursor_mode)
                .set_sources(SourceType::Monitor | SourceType::Window)
                .set_multiple(true)
                .set_restore_token(restore_token.as_deref())
                .set_persist_mode(PersistMode::DoNot),
        )
        .await
        .map_err(|e| format!("Failed to select sources: {}", e))?;

    let start_result = proxy
        .start(
            &session,
            Some(&ashpd::WindowIdentifier::from_xid(0)),
            StartCastOptions::default(),
        )
        .await
        .map_err(|e| format!("Failed to start screencast: {}", e))?;

    let response = start_result
        .response()
        .map_err(|e| format!("Failed to get start response: {}", e))?;

    let new_restore_token = response.restore_token().map(|s| s.to_string());

    let mut info = String::new();
    let selected = extract_selected_stream(response.streams(), &mut info)?;
    log::info!("Using PipeWire node ID: {}", selected.node_id);

    match proxy
        .open_pipe_wire_remote(&session, OpenPipeWireRemoteOptions::default())
        .await
    {
        Ok(owned_fd) => {
            let fd = owned_fd.into_raw_fd();
            info.push_str(&format!("pipewire_fd={}; ", fd));

            unsafe {
                let flags = libc::fcntl(fd, libc::F_GETFD);
                if flags != -1 {
                    let new_flags = flags & !libc::FD_CLOEXEC;
                    libc::fcntl(fd, libc::F_SETFD, new_flags);
                }
            }

            let listener = TcpListener::bind(("127.0.0.1", 0)).map_err(|e| e.to_string())?;
            let gst_port = listener.local_addr().unwrap().port();
            drop(listener);

            let pid = spawn_gstreamer(fd, selected.node_id, gst_port)?;
            let mouse_uinput_dev = create_mouse_uinput_device();
            let pen_uinput_dev = create_pen_uinput_device();

            let watcher_data = spawn_watcher();
            let active_geometry = watcher_data.active_geometry;
            let screen_size = watcher_data.screen_size;

            let app_state = AppState {
                gst_port,
                mouse_device: std::sync::Arc::new(tokio::sync::Mutex::new(mouse_uinput_dev)),
                pen_device: std::sync::Arc::new(tokio::sync::Mutex::new(pen_uinput_dev)),
                width: selected.width,
                height: selected.height,
                is_window: selected.is_window,
                stream_position: selected.stream_position,
                active_geometry,
                screen_size,
                scroll_remainder: std::sync::Arc::new(std::sync::Mutex::new((0.0, 0.0))),
                zoom_remainder: std::sync::Arc::new(std::sync::Mutex::new(0.0)),
                auth: AuthState::new(access_password)?,
                security_mode,
            };

            let tls_status = match security_mode {
                ServerSecurityMode::InsecureHttp => None,
                ServerSecurityMode::SecureLanTls => Some(ensure_lan_tls_certificate()?),
            };

            let (api_shutdown_tx, api_shutdown_rx) = std::sync::mpsc::channel();
            let (_api_handle, api_port) = start_axum_server(
                app_state,
                security_mode,
                tls_status.clone(),
                api_shutdown_rx,
            )?;

            info.push_str(&format!(
                "stream_path=/stream; api_port={}; pid={}; security_mode={:?}; ",
                api_port, pid, security_mode
            ));

            if let Some(tls) = &tls_status {
                info.push_str(&format!(
                    "tls_cert={}; tls_key={}; tls_reused={}; ",
                    tls.cert_path.display(),
                    tls.key_path.display(),
                    tls.reused_existing
                ));
            }

            Ok((
                info,
                Some(api_port),
                Some(api_port),
                Some(pid),
                security_mode,
                tls_status,
                new_restore_token,
                Some(api_shutdown_tx),
            ))
        }
        Err(e) => Err(format!("Failed to open PipeWire remote: {}", e)),
    }
}
