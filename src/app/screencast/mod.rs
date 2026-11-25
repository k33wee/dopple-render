mod metadata;
mod runtime;

pub use runtime::{
    GstRuntime, GstStreamState, MAX_JPEG_QUALITY, MAX_STREAM_FPS, MIN_JPEG_QUALITY, MIN_STREAM_FPS,
    StreamSettings,
};

use ashpd::desktop::PersistMode;
use ashpd::desktop::screencast::{
    CursorMode, OpenPipeWireRemoteOptions, Screencast, SelectSourcesOptions, SourceType,
    StartCastOptions,
};
use std::net::TcpListener;
use std::os::fd::IntoRawFd;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use crate::app::server::{
    AppState, AuthState, PenContactState, ServerSecurityMode, ensure_lan_tls_certificate,
    start_axum_server,
};
use crate::app::session::Session;
use crate::app::window_watcher::spawn_watcher;

use metadata::extract_selected_stream;
use runtime::{create_mouse_uinput_device, create_pen_uinput_device};

/// What to mirror, and how to serve it.
pub struct MirrorRequest {
    /// Token from an earlier session, so the portal can restore the same source.
    pub restore_token: Option<String>,
    pub security_mode: ServerSecurityMode,
    /// Password viewers must enter; only honored in TLS mode.
    pub access_password: Option<String>,
    /// Shared switch the applet flips to enable or disable remote input.
    pub pointer_enabled: Arc<AtomicBool>,
    /// Port for the viewer page and API. Binding fails if it is taken.
    pub port: u16,
    pub stream_settings: StreamSettings,
}

/// Asks the user to pick a screen or window, then streams it until the
/// returned session is dropped.
pub async fn request_screencast(request: MirrorRequest) -> Result<Session, String> {
    let MirrorRequest {
        restore_token,
        security_mode,
        access_password,
        pointer_enabled,
        port: requested_api_port,
        stream_settings,
    } = request;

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
                .set_multiple(false)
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
    if selected.is_window {
        log::info!(
            "Selected portal window identifiers: stream_id={:?} mapping_id={:?}",
            selected.stream_id,
            selected.mapping_id
        );
        info.push_str(&format!(
            "selected_stream_id={:?}; selected_mapping_id={:?}; ",
            selected.stream_id, selected.mapping_id
        ));
    }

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

            let gst_runtime = GstRuntime::new(fd, selected.node_id, gst_port, stream_settings)?;
            let mouse_uinput_dev = create_mouse_uinput_device();
            let pen_uinput_dev = create_pen_uinput_device();

            let watcher_data = spawn_watcher();
            watcher_data.clear_selected_window();
            let active_geometry = watcher_data.active_geometry;
            let pointer_target_mode = watcher_data.pointer_target_mode;
            let screen_size = watcher_data.screen_size;
            let shared_source_pointer_target_available =
                !selected.is_window || selected.stream_position.is_some();

            let app_state = AppState {
                gst_port,
                mouse_device: std::sync::Arc::new(tokio::sync::Mutex::new(mouse_uinput_dev)),
                pen_device: std::sync::Arc::new(tokio::sync::Mutex::new(pen_uinput_dev)),
                width: selected.width,
                height: selected.height,
                is_window: selected.is_window,
                stream_position: selected.stream_position,
                active_geometry,
                pointer_target_mode,
                screen_size,
                scroll_remainder: std::sync::Arc::new(std::sync::Mutex::new((0.0, 0.0))),
                zoom_remainder: std::sync::Arc::new(std::sync::Mutex::new(0.0)),
                pen_contact_state: std::sync::Arc::new(std::sync::Mutex::new(
                    PenContactState::default(),
                )),
                pen_warmup_done: std::sync::Arc::new(std::sync::Mutex::new(false)),
                gst_runtime: gst_runtime.clone(),
                auth: AuthState::new(access_password)?,
                security_mode,
                pointer_enabled: pointer_enabled.clone(),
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
                requested_api_port,
            )?;

            info.push_str(&format!(
                "stream_path=/stream; api_port={}; pid={}; security_mode={:?}; ",
                api_port,
                gst_runtime.pid().unwrap_or(0),
                security_mode
            ));

            if let Some(tls) = &tls_status {
                info.push_str(&format!(
                    "tls_cert={}; tls_key={}; tls_reused={}; ",
                    tls.cert_path.display(),
                    tls.key_path.display(),
                    tls.reused_existing
                ));
            }

            Ok(Session {
                info,
                port: api_port,
                pid: gst_runtime.pid(),
                gst_runtime: Some(gst_runtime),
                security_mode,
                tls: tls_status,
                restore_token: new_restore_token,
                is_window_share: selected.is_window,
                shared_source_pointer_target_available,
                pointer_enabled,
                shutdown_tx: Some(api_shutdown_tx),
            })
        }
        Err(e) => Err(format!("Failed to open PipeWire remote: {}", e)),
    }
}
