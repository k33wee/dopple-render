use cosmic::prelude::*;
use cosmic::widget;
use cosmic::iced::{Length, Rectangle};
use cosmic::iced::window::Id;
use cosmic::surface::action::{app_popup, destroy_popup};
use ashpd::desktop::screencast::{Screencast, SourceType, CursorMode, PersistMode};
use ashpd::WindowIdentifier;
use cosmic::iced::Subscription;
use std::process::Command;
use std::process::Stdio;
use std::net::TcpListener;
use std::io::{BufRead, BufReader};
use std::sync::mpsc;
use std::time::{Duration, Instant};
use std::thread;
use std::os::fd::IntoRawFd;
use libc as libc_crate;
use wl_clipboard_rs::copy::{MimeType, Options, Source};

pub struct AppModel {
    core: cosmic::Core,
    popup: Option<Id>,
    capturing: bool,
    error: Option<String>,
    status: Option<String>,
    // PID of the external server (gst-launch) if running
    sharing_pid: Option<u32>,
    // Port on localhost where the stream is served
    sharing_port: Option<u16>,
    api_port: Option<u16>,
    // Token to restore screencast session
    restore_token: Option<String>,
    // Axum backend API management
    axum_shutdown_tx: Option<std::sync::mpsc::Sender<()>>,
    axum_thread: Option<std::thread::JoinHandle<()>>,
}

#[derive(Debug, Clone)]
pub enum Message {
    StartMirror,
    StopMirror,
    OpenBrowser,
    // (info, port, api_port, pid, restore_token, axum_shutdown, axum_thread)
    MirrorReady(Result<(
        String,
        Option<u16>,
        Option<u16>,
        Option<u32>,
        Option<String>,
        Option<std::sync::mpsc::Sender<()>>
    ), String>),
    Surface(cosmic::surface::Action),
    CopyUrlRequested(String),
}

impl Default for AppModel {
    fn default() -> Self {
        Self {
            core: cosmic::Core::default(),
            popup: None,
            capturing: false,
            error: None,
            status: None,
            sharing_pid: None,
            sharing_port: None,
            api_port: None,
            restore_token: None,
            axum_shutdown_tx: None,
            axum_thread: None,
        }
    }
}

impl cosmic::Application for AppModel {
    type Executor = cosmic::executor::Default;
    type Flags = ();
    type Message = Message;

    const APP_ID: &'static str = "io.github.dopple.cosmic_mirror";

    fn core(&self) -> &cosmic::Core {
        &self.core
    }

    fn core_mut(&mut self) -> &mut cosmic::Core {
        &mut self.core
    }

    fn init(core: cosmic::Core, _flags: Self::Flags) -> (Self, Task<cosmic::Action<Self::Message>>) {
        (
        Self {
            core,
            popup: None,
            capturing: false,
            error: None,
            status: None,
            sharing_pid: None,
            sharing_port: None,
            api_port: None,
            restore_token: None,
            axum_shutdown_tx: None,
            axum_thread: None,
        },
        Task::none(),
    )
    }

    fn update(&mut self, message: Self::Message) -> Task<cosmic::Action<Self::Message>> {
        log::debug!("Received message: {:?}", message);
        match message {
            Message::CopyUrlRequested(text) => {
                // Copy to clipboard using wl-clipboard-rs (Wayland clipboard)
                let _ = Options::new().copy(
                    Source::Bytes(text.as_bytes().to_vec().into()),
                    MimeType::Autodetect,
                );
                self.status = Some("Viewer URL copied to clipboard!".to_string());
                Task::none()
            }
            Message::StartMirror => {
                self.capturing = true;
                self.status = None;
                let token = self.restore_token.clone();
                // Spawn an async task that will return a libcosmic Action wrapping our Message
                return cosmic::task::future(async move {
                    cosmic::action::app(Message::MirrorReady(request_screencast(token).await))
                });
            }
            Message::Surface(cosmic::surface::Action::DestroyPopup(id)) => {
                // Clear popup state when it's destroyed
                if self.popup == Some(id) {
                    log::debug!("Clearing popup state for id {:?}", id);
                    self.popup = None;
                }
                return cosmic::task::message(cosmic::Action::Cosmic(cosmic::app::Action::Surface(
                    cosmic::surface::Action::DestroyPopup(id)
                )));
            }
            Message::Surface(a) => {
                return cosmic::task::message(cosmic::Action::Cosmic(cosmic::app::Action::Surface(a)));
            }
            Message::MirrorReady(Ok((info, port, api_port, pid, token, api_shutdown_tx))) => {
                // The async task completed and may have started an external server.
                self.capturing = false;
                self.error = None;
                self.status = Some(info);
                self.sharing_port = port;
                self.api_port = api_port;
                self.sharing_pid = pid;
                if token.is_some() {
                    self.restore_token = token;
                }
                self.axum_shutdown_tx = api_shutdown_tx;
                // Note: We cannot track the thread handle without adding manual Drop/cleanup logic.
                Task::none()
            }
            Message::MirrorReady(Err(e)) => {
                self.capturing = false;
                self.error = Some(e);
                self.status = None;
                self.sharing_port = None;
                self.api_port = None;
                self.sharing_pid = None;
                Task::none()
            }
            Message::StopMirror => {
                // Attempt to stop the external server if we started one
                if let Some(pid) = self.sharing_pid {
                    unsafe {
                        // Try SIGTERM first
                        let r = libc_crate::kill(pid as i32, libc_crate::SIGTERM);
                        if r != 0 {
                            log::warn!("Failed to SIGTERM pid {}: {}", pid, std::io::Error::last_os_error());
                        } else {
                            log::info!("Sent SIGTERM to pid {}", pid);
                        }
                    }
                    self.sharing_pid = None;
                }
                self.sharing_port = None;
                self.api_port = None;
                self.restore_token = None;

                // Stop the Axum API server if running
                if let Some(tx) = self.axum_shutdown_tx.take() {
                    let _ = tx.send(());
                }
                if let Some(handle) = self.axum_thread.take() {
                    let _ = handle.join();
                }

                self.status = Some("Stopped sharing".to_string());
                Task::none()
            }
            Message::OpenBrowser => {
                // Open the MJPEG viewer in the default browser
                if let Some(port) = self.sharing_port {
                    // Try user install location first, fallback to /tmp
                    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
                    let viewer_path = format!("{}/.local/share/cosmic-mirror/viewer.html", home);
                    let fallback_path = "/tmp/mjpeg_viewer.html";
                    
                    let path = if std::path::Path::new(&viewer_path).exists() {
                        viewer_path
                    } else {
                        fallback_path.to_string()
                    };
                    
                    let url = format!("file://{}?port={}", path, port);
                    log::info!("Opening browser with URL: {}", url);
                    
                    // Use xdg-open to open the file in the default browser
                    let _ = Command::new("xdg-open")
                        .arg(&url)
                        .spawn();
                } else {
                    log::warn!("Cannot open browser: no sharing port available");
                }
                Task::none()
            }
        }
    }

    // Panel button view
    fn view(&self) -> Element<'_, Self::Message> {
        log::debug!("Rendering panel icon (capturing={}, error={:?}, sharing_pid={:?}, sharing_port={:?})", 
            self.capturing, self.error, self.sharing_pid, self.sharing_port);
        // Build the applet icon button which opens/closes a popup.
        let have_popup = self.popup.clone();

        let btn = self
            .core
            .applet
            .icon_button("display-symbolic")
            .on_press_with_rectangle(move |offset, bounds| {
                if let Some(id) = have_popup {
                    Message::Surface(destroy_popup(id))
                } else {
                    Message::Surface(app_popup::<AppModel>(
                        move |state: &mut AppModel| {
                            let new_id = Id::unique();
                            state.popup = Some(new_id);
                            let mut popup_settings = state.core.applet.get_popup_settings(
                                state.core.main_window_id().unwrap(),
                                new_id,
                                None,
                                None,
                                None,
                            );

                            popup_settings.positioner.anchor_rect = Rectangle {
                                x: (bounds.x - offset.x) as i32,
                                y: (bounds.y - offset.y) as i32,
                                width: bounds.width as i32,
                                height: bounds.height as i32,
                            };

                            popup_settings
                        },
                        Some(Box::new(move |state: &AppModel| {
                            // Build popup content using the same layout as view_window
                            log::debug!("Building popup content: capturing={}, sharing_pid={:?}, sharing_port={:?}", 
                                state.capturing, state.sharing_pid, state.sharing_port);
                            
                            let mut content = widget::list_column()
                                .padding(16)
                                .spacing(16);

                            if state.capturing {
                                log::debug!("Adding 'Mirroring...' text to popup");
                                content = content.add(widget::text("Mirroring...").width(Length::Fill));
                            } else if state.sharing_pid.is_some() {
                                log::debug!("Adding 'Stop Mirroring' button to popup");
                                content = content.add(widget::button::text("Stop Mirroring").on_press(Message::StopMirror));
if let Some(port) = state.sharing_port {
    log::debug!("Adding sharing URL and full viewer URL to popup: port={}", port);
    let api = state.api_port.unwrap_or(port);

    // Determine local IP for user-friendly URL
    let lan_url = if let Some(ip) = local_ipaddress::get() {
        format!("http://{}:{}/?port={}&api={}", ip, api, port, api)
    } else {
        format!("http://localhost:{}/?port={}&api={}", api, port, api)
    };

    // Display viewer URL and provide a copy-to-clipboard button
    content = content.add(widget::text("Viewer URL:").width(Length::Fill));
    content = content.add(widget::text(lan_url.clone()).width(Length::Fill));
    content = content.add(widget::button::text("Copy URL").on_press(Message::CopyUrlRequested(lan_url)));
    // Remove port info and browser button
}
                            } else {
                                log::debug!("Adding 'Start Mirroring' button to popup");
                                content = content.add(widget::button::text("Start Mirroring").on_press(Message::StartMirror));
                            }
                            if let Some(e) = &state.error {
                                content = content.add(widget::text(format!("Error: {}", e)).width(Length::Fill));
                            }
                            if let Some(s) = &state.status {
                                content = content.add(widget::text(format!("Status: {}", s)).width(Length::Fill));
                            }
                            Element::from(state.core.applet.popup_container(content)).map(cosmic::Action::App)
                        })),
                    ))
                }
            });

        self.core.applet.applet_tooltip::<Message>(
            btn,
            "Screen mirroring",
            self.popup.is_some(),
            |a| Message::Surface(a),
            None,
        ).into()
    }

    // Popup window (viewed when panel button is activated)
    fn view_window(&self, _id: cosmic::iced::window::Id) -> Element<'_, Self::Message> {
        let mut content = widget::list_column()
            .padding(16)
            .spacing(16);

        if self.capturing {
            content = content.add(widget::text("Mirroring...").width(Length::Fill));
        } else {
            content = content.add(widget::button::text("Start Mirroring").on_press(Message::StartMirror));
        }
        if let Some(e) = &self.error {
            content = content.add(widget::text(format!("Error: {}", e)).width(Length::Fill));
        }
        self.core.applet.popup_container(content).into()
    }

    // No additional subscriptions for now
    fn subscription(&self) -> Subscription<Self::Message> {
        Subscription::none()
    }
}


use axum::response::IntoResponse;

#[derive(Clone)]
struct AppState {
    gst_port: u16,
    device: std::sync::Arc<tokio::sync::Mutex<uinput::Device>>,
    width: f64,
    height: f64,
}

#[derive(serde::Deserialize)]
struct InputEvent {
    event_type: String,
    x: f64,
    y: f64,
    button: Option<u32>,
    state: Option<u32>,
}

async fn input_handler(axum::extract::State(state): axum::extract::State<AppState>, axum::extract::Json(event): axum::extract::Json<InputEvent>) -> impl axum::response::IntoResponse {
    let abs_x = (event.x * state.width) as i32;
    let abs_y = (event.y * state.height) as i32;

    log::info!("Received input: type={}, x={}, y={}, btn={:?}, st={:?}", event.event_type, abs_x, abs_y, event.button, event.state);

    let mut device = state.device.lock().await;

    match event.event_type.as_str() {
        "motion" => {
            let _ = device.send(uinput::event::absolute::Position::X, abs_x);
            let _ = device.send(uinput::event::absolute::Position::Y, abs_y);
            let _ = device.synchronize();
        }
        "button" => {
            let _ = device.send(uinput::event::absolute::Position::X, abs_x);
            let _ = device.send(uinput::event::absolute::Position::Y, abs_y);

            if let (Some(btn), Some(st)) = (event.button, event.state) {
                let mouse_btn = match btn {
                    0 => uinput::event::controller::Mouse::Left,
                    1 => uinput::event::controller::Mouse::Middle,
                    2 => uinput::event::controller::Mouse::Right,
                    _ => uinput::event::controller::Mouse::Left,
                };
                let _ = device.send(mouse_btn, st as i32);
                let _ = device.send(uinput::event::controller::Digi::Touch, st as i32);
                let _ = device.synchronize();
            }
        }
        _ => {}
    }
    axum::http::StatusCode::OK
}

fn start_raw_video_proxy(gst_port: u16) -> u16 {
    let listener = std::net::TcpListener::bind("0.0.0.0:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for client in listener.incoming() {
            if let Ok(mut client_stream) = client {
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
                    if client_stream.write_all(header.as_bytes()).is_err() { return; }
                    if let Ok(mut gst_stream) = std::net::TcpStream::connect(("127.0.0.1", gst_port)) {
                        let _ = std::io::copy(&mut gst_stream, &mut client_stream);
                    }
                });
            }
        }
    });
    port
}


use axum::response::Html;
use tokio::fs;

async fn viewer_handler() -> Result<Html<String>, axum::http::StatusCode> {
    // Adjust the path as needed; here, the file is served from the repo root.
    match fs::read_to_string("viewer.html").await {
        Ok(content) => Ok(Html(content)),
        Err(_) => Err(axum::http::StatusCode::NOT_FOUND)
    }
}

fn start_axum_server(state: AppState, shutdown_rx: std::sync::mpsc::Receiver<()>) -> (std::thread::JoinHandle<()>, u16) {
    let (port_tx, port_rx) = std::sync::mpsc::channel();
    let handle = std::thread::spawn(move || {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async move {
            let app = axum::Router::new()
                .route("/input", axum::routing::post(input_handler))
                .route("/viewer.html", axum::routing::get(viewer_handler))
                .route("/", axum::routing::get(viewer_handler)) // convenience: allow / as the viewer
                .layer(tower_http::cors::CorsLayer::permissive())
                .with_state(state);
            let axum_listener = tokio::net::TcpListener::bind("0.0.0.0:0").await.unwrap();
            let app_port = axum_listener.local_addr().unwrap().port();
            let _ = port_tx.send(app_port);
            axum::serve(axum_listener, app)
                .with_graceful_shutdown(async move { let _ = shutdown_rx.recv(); })
                .await
                .unwrap();
        });
    });
    let port = port_rx.recv().unwrap();
    (handle, port)
}

// Async screencast/pipewire routine wrapped in a Task for the runtime
async fn request_screencast(restore_token: Option<String>) -> Result<(
    String,
    Option<u16>,
    Option<u16>,
    Option<u32>,
    Option<String>,
    Option<std::sync::mpsc::Sender<()>>
), String> {
    use ashpd::desktop::screencast::{CursorMode, PersistMode, Screencast, SourceType};

    let proxy = Screencast::new()
        .await
        .map_err(|e| format!("Failed to create Screencast proxy: {}", e))?;

    let session = proxy
        .create_session()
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
            cursor_mode,
            SourceType::Monitor | SourceType::Window,
            true,
            restore_token.as_deref(),
            PersistMode::ExplicitlyRevoked,
        )
        .await
        .map_err(|e| format!("Failed to select sources: {}", e))?;

    let start_result = proxy
        .start(&session, &ashpd::WindowIdentifier::default())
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
        }
    }
    
    let node_id = node_id.ok_or("No streams available from portal".to_string())?;
    log::info!("Using PipeWire node ID: {}", node_id);

    match proxy.open_pipe_wire_remote(&session).await {
        Ok(owned_fd) => {
            use std::os::fd::IntoRawFd;
            use std::process::{Command, Stdio};
            use std::net::TcpListener;
            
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

            // Initialize uinput device
            let uinput_dev = uinput::default().unwrap()
                .name("cosmic-mirror-virtual-mouse").unwrap()
                .event(uinput::event::Controller::Mouse(uinput::event::controller::Mouse::Left)).unwrap()
                .event(uinput::event::Controller::Mouse(uinput::event::controller::Mouse::Right)).unwrap()
                .event(uinput::event::Controller::Mouse(uinput::event::controller::Mouse::Middle)).unwrap()
                .event(uinput::event::Controller::Digi(uinput::event::controller::Digi::Touch)).unwrap()
                .event(uinput::event::absolute::Position::X).unwrap().max(width as i32)
                .event(uinput::event::absolute::Position::Y).unwrap().max(height as i32)
                .create().unwrap();

            let app_state = AppState {
                gst_port,
                device: std::sync::Arc::new(tokio::sync::Mutex::new(uinput_dev)),
                width,
                height,
            };

            let (api_shutdown_tx, api_shutdown_rx) = std::sync::mpsc::channel();
            let (_api_handle, api_port) = start_axum_server(app_state, api_shutdown_rx);
            let video_port = start_raw_video_proxy(gst_port);

            info.push_str(&format!("video_port={}; api_port={}; pid={}; ", video_port, api_port, pid));
            Ok((info, Some(video_port), Some(api_port), Some(pid), new_restore_token, Some(api_shutdown_tx)))
        }
        Err(e) => {
            Err(format!("Failed to open PipeWire remote: {}", e))
        }
    }
}
