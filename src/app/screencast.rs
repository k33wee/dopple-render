use ashpd::desktop::PersistMode;
use ashpd::desktop::screencast::{
    CursorMode, OpenPipeWireRemoteOptions, Screencast, SelectSourcesOptions, SourceType,
    StartCastOptions,
};
use std::net::TcpListener;
use std::os::fd::IntoRawFd;
use std::process::{Command, Stdio};

use crate::app::server::{AppState, start_axum_server, start_raw_video_proxy};
use crate::app::window_watcher::spawn_watcher;

pub async fn request_screencast(
    restore_token: Option<String>,
) -> Result<
    (
        String,
        Option<u16>,
        Option<u16>,
        Option<u32>,
        Option<String>,
        Option<std::sync::mpsc::Sender<()>>,
    ),
    String,
> {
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
    let mut node_id: Option<u32> = None;
    let mut width = 1920.0;
    let mut height = 1080.0;
    let mut is_window = false;
    let mut stream_position = None;

    for stream in response.streams() {
        let line = format!(
            "node={} size={:?} pos={:?}; ",
            stream.pipe_wire_node_id(),
            stream.size(),
            stream.position()
        );
        log::info!("Screencast stream: {}", line);
        info.push_str(&line);

        if node_id.is_none() {
            node_id = Some(stream.pipe_wire_node_id());
            if let Some(sz) = stream.size() {
                width = sz.0 as f64;
                height = sz.1 as f64;
            }
            if let Some(pos) = stream.position() {
                stream_position = Some(pos);
            }
            if let Some(st) = stream.source_type() {
                is_window = matches!(st, SourceType::Window);
            }
        }
    }

    let node_id = node_id.ok_or("No streams available from portal".to_string())?;
    log::info!("Using PipeWire node ID: {}", node_id);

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

            let gst_launch = "gst-launch-1.0";
            let child = Command::new(gst_launch)
                .arg("pipewiresrc")
                .arg(format!("fd={}", fd))
                .arg(format!("path={}", node_id))
                .arg("!")
                .arg("videoconvert")
                .arg("!")
                .arg("jpegenc")
                .arg("!")
                .arg("multipartmux")
                .arg("!")
                .arg("tcpserversink")
                .arg(format!("host=127.0.0.1"))
                .arg(format!("port={}", gst_port))
                .stderr(Stdio::piped())
                .spawn()
                .map_err(|e| e.to_string())?;

            let pid = child.id();
            std::mem::forget(child);

            let uinput_dev = uinput::default()
                .unwrap()
                .name("dopple-render-virtual-mouse")
                .unwrap()
                .event(uinput::event::Controller::Mouse(
                    uinput::event::controller::Mouse::Left,
                ))
                .unwrap()
                .event(uinput::event::Controller::Mouse(
                    uinput::event::controller::Mouse::Right,
                ))
                .unwrap()
                .event(uinput::event::Controller::Mouse(
                    uinput::event::controller::Mouse::Middle,
                ))
                .unwrap()
                .event(uinput::event::Controller::Digi(
                    uinput::event::controller::Digi::Touch,
                ))
                .unwrap()
                .event(uinput::event::absolute::Position::X)
                .unwrap()
                .max(32767)
                .event(uinput::event::absolute::Position::Y)
                .unwrap()
                .max(32767)
                .create()
                .unwrap();

            let watcher_data = spawn_watcher();
            let active_geometry = watcher_data.active_geometry;
            let screen_size = watcher_data.screen_size;

            let app_state = AppState {
                _gst_port: gst_port,
                device: std::sync::Arc::new(tokio::sync::Mutex::new(uinput_dev)),
                width,
                height,
                is_window,
                stream_position,
                active_geometry,
                screen_size,
            };

            let (api_shutdown_tx, api_shutdown_rx) = std::sync::mpsc::channel();
            let (_api_handle, api_port) = start_axum_server(app_state, api_shutdown_rx);
            let video_port = start_raw_video_proxy(gst_port);

            info.push_str(&format!(
                "video_port={}; api_port={}; pid={}; ",
                video_port, api_port, pid
            ));
            Ok((
                info,
                Some(video_port),
                Some(api_port),
                Some(pid),
                new_restore_token,
                Some(api_shutdown_tx),
            ))
        }
        Err(e) => Err(format!("Failed to open PipeWire remote: {}", e)),
    }
}
