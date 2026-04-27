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
    // Token to restore screencast session
    restore_token: Option<String>,
}

#[derive(Debug, Clone)]
pub enum Message {
    StartMirror,
    StopMirror,
    OpenBrowser,
    // (info, port, pid, restore_token)
    MirrorReady(Result<(String, Option<u16>, Option<u32>, Option<String>), String>),
    Surface(cosmic::surface::Action),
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
            restore_token: None,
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
                restore_token: None,
            },
            Task::none(),
        )
    }

    fn update(&mut self, message: Self::Message) -> Task<cosmic::Action<Self::Message>> {
        log::debug!("Received message: {:?}", message);
        match message {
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
            Message::MirrorReady(Ok((info, port, pid, token))) => {
                // The async task completed and may have started an external server.
                self.capturing = false;
                self.error = None;
                self.status = Some(info);
                self.sharing_port = port;
                self.sharing_pid = pid;
                if token.is_some() {
                    self.restore_token = token;
                }
                Task::none()
            }
            Message::MirrorReady(Err(e)) => {
                self.capturing = false;
                self.error = Some(e);
                self.status = None;
                self.sharing_port = None;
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
                                    log::debug!("Adding sharing URL to popup: port={}", port);
                                    content = content.add(widget::text(format!("Sharing at http://127.0.0.1:{}", port)).width(Length::Fill));
                                    content = content.add(widget::button::text("Open in Browser").on_press(Message::OpenBrowser));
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

// Async screencast/pipewire routine wrapped in a Task for the runtime
async fn request_screencast(restore_token: Option<String>) -> Result<(String, Option<u16>, Option<u32>, Option<String>), String> {
    // Create a screencast session and attempt to start it.
    // Note: full PipeWire wiring (consuming the returned streams) is out of scope here,
    // but we'll at least create a session, select sources and call start so the portal
    // flow executes and returns stream metadata.
    let proxy = Screencast::new()
        .await
        .map_err(|e| format!("Failed to create Screencast proxy: {}", e))?;

    // Create session
    let session = proxy
        .create_session()
        .await
        .map_err(|e| format!("Failed to create session: {}", e))?;

    // Query available cursor modes and pick one that the portal supports
    let available_modes = proxy
        .available_cursor_modes()
        .await
        .map_err(|e| format!("Failed to query available cursor modes: {}", e))?;
    log::info!("Available cursor modes: {:?}", available_modes);

    // Prefer Metadata when available, otherwise Embedded, otherwise Hidden
    let cursor_mode = if available_modes.contains(CursorMode::Metadata) {
        CursorMode::Metadata
    } else if available_modes.contains(CursorMode::Embedded) {
        CursorMode::Embedded
    } else {
        CursorMode::Hidden
    };
    log::info!("Using cursor mode: {:?}", cursor_mode);

    // Select sources: monitors + windows with the chosen cursor mode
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

    // Call start. This may prompt the portal UI on desktop and/or require user action.
    let start_result = proxy
        .start(&session, &WindowIdentifier::default())
        .await
        .map_err(|e| format!("Failed to start screencast: {}", e))?;

    // The start call returns an object that can produce a response with stream info
    let response = start_result
        .response()
        .map_err(|e| format!("Failed to get start response: {}", e))?;

    let new_restore_token = response.restore_token().map(|s| s.to_string());

    // Collect streams metadata (node ids, size, position), if any
    let mut info = String::new();
    let mut node_id: Option<u32> = None;
    for stream in response.streams() {
        let line = format!(
            "node={} size={:?} pos={:?}; ",
            stream.pipe_wire_node_id(),
            stream.size(),
            stream.position()
        );
        log::info!("Screencast stream: {}", line);
        info.push_str(&line);
        
        // Store the first node ID for use with pipewiresrc
        if node_id.is_none() {
            node_id = Some(stream.pipe_wire_node_id());
        }
    }
    
    // Check if we got a node ID
    let node_id = node_id.ok_or("No streams available from portal".to_string())?;
    log::info!("Using PipeWire node ID: {}", node_id);

    // Attempt to open the PipeWire remote so we can consume the streams
    match proxy.open_pipe_wire_remote(&session).await {
        Ok(owned_fd) => {
            // Convert OwnedFd to raw fd and leak it to prevent it from being closed
            // when this function returns (gst-launch needs the fd to stay open)
            let fd = owned_fd.into_raw_fd();
            log::info!("Obtained PipeWire remote fd: {} (leaked to keep alive)", fd);
            info.push_str(&format!("pipewire_fd={}; ", fd));

            // Clear FD_CLOEXEC so child gst process can inherit it
            unsafe {
                let flags = libc_crate::fcntl(fd, libc_crate::F_GETFD);
                if flags != -1 {
                    let new_flags = flags & !libc_crate::FD_CLOEXEC;
                    if libc_crate::fcntl(fd, libc_crate::F_SETFD, new_flags) == -1 {
                        log::warn!("Failed to clear FD_CLOEXEC on fd {}: {}", fd, std::io::Error::last_os_error());
                    } else {
                        log::info!("Cleared FD_CLOEXEC on fd {}", fd);
                    }
                }
            }

            // Reserve an ephemeral port on localhost
            let listener = TcpListener::bind(("127.0.0.1", 0)).map_err(|e| format!("Failed to bind ephemeral port: {}", e))?;
            let port = listener.local_addr().map_err(|e| format!("Failed to read port: {}", e))?.port();
            drop(listener);

            // Build gst-launch pipeline
            let gst_launch = "gst-launch-1.0";
            log::info!("Starting gst-launch pipeline with pipewiresrc fd={} path={} port={}", fd, node_id, port);

            // Spawn gst-launch with proper argument structure (not as a single string)
            // Use both fd and path properties for pipewiresrc
            let mut child = match Command::new(gst_launch)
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
                .arg(format!("port={}", port))
                .stderr(Stdio::piped())
                .spawn()
            {
                Ok(c) => c,
                Err(e) => {
                    log::warn!("Failed to spawn gst-launch: {}", e);
                    info.push_str("gst_launch_failed; ");
                    return Ok((info, None, None, new_restore_token));
                }
            };

            // Read stderr asynchronously for a short time to detect immediate pipeline errors
            if let Some(stderr) = child.stderr.take() {
                let (tx, rx) = mpsc::channel();
                let mut reader = BufReader::new(stderr);
                thread::spawn(move || {
                    let mut buf = String::new();
                    // Read a few lines or until timeout
                    loop {
                        buf.clear();
                        match reader.read_line(&mut buf) {
                            Ok(0) => break, // EOF
                            Ok(_) => {
                                let _ = tx.send(buf.clone());
                            }
                            Err(_) => break,
                        }
                    }
                });

                // Wait up to 1.5s for stderr output indicating an error
                let start = Instant::now();
                let mut saw_error = false;
                while start.elapsed() < Duration::from_millis(1500) {
                    if let Ok(line) = rx.try_recv() {
                        log::info!("gst-launch stderr: {}", line.trim());
                        if line.to_lowercase().contains("erroneous pipeline") || line.to_lowercase().contains("error") {
                            saw_error = true;
                            break;
                        }
                    } else {
                        thread::sleep(Duration::from_millis(50));
                    }
                }

                if saw_error {
                    // Kill the previous child and try without fd parameter
                    let _ = child.kill();
                    let _ = child.wait();
                    info.push_str("pipewiresrc_failed; trying path-only pipeline; ");

                    // Try simpler pipeline: just use pipewiresrc with path (no fd)
                    log::info!("Starting alternative gst-launch pipeline (path={}) on port {}", node_id, port);

                    match Command::new(gst_launch)
                        .arg("pipewiresrc")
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
                        .arg(format!("port={}", port))
                        .spawn()
                    {
                        Ok(fchild) => {
                            let pid = fchild.id();
                            let app_port = spawn_http_proxy(port).unwrap_or(port);
                            log::info!("Spawned fallback gst-launch with pid {} serving on {} (HTTP proxy on {})", pid, port, app_port);
                            info.push_str(&format!("serve_port={}; pid={}; ", app_port, pid));
                            // Forget the child handle to prevent it from being killed when dropped
                            std::mem::forget(fchild);
                            return Ok((info, Some(app_port), Some(pid), new_restore_token));
                        }
                        Err(e) => {
                            log::warn!("Failed to spawn fallback gst-launch: {}", e);
                            info.push_str("gst_launch_fallback_failed; ");
                            return Ok((info, None, None, new_restore_token));
                        }
                    }
                } else {
                    let pid = child.id();
                    let app_port = spawn_http_proxy(port).unwrap_or(port);
                    log::info!("Spawned gst-launch with pid {} serving on {} (HTTP proxy on {})", pid, port, app_port);
                    info.push_str(&format!("serve_port={}; pid={}; ", app_port, pid));
                    // Forget the child handle to prevent it from being killed when dropped
                    std::mem::forget(child);
                    return Ok((info, Some(app_port), Some(pid), new_restore_token));
                }
            } else {
                // No stderr to read; just return child
                let pid = child.id();
                let app_port = spawn_http_proxy(port).unwrap_or(port);
                log::info!("Spawned gst-launch with pid {} serving on {} (no stderr) (HTTP proxy on {})", pid, port, app_port);
                info.push_str(&format!("serve_port={}; pid={}; ", app_port, pid));
                // Forget the child handle to prevent it from being killed when dropped
                std::mem::forget(child);
                return Ok((info, Some(app_port), Some(pid), new_restore_token));
            }
        }
        Err(e) => {
            log::warn!("Failed to open PipeWire remote: {}", e);
            // don't fail the whole operation; return stream info but note missing remote
            info.push_str("pipewire_fd=unavailable; ");
            return Ok((info, None, None, new_restore_token));
        }
    }
}

// Proxies raw tcpserversink to proper HTTP/1.1 MJPEG for browsers
fn spawn_http_proxy(gst_port: u16) -> Result<u16, String> {
    // Bind to 0.0.0.0 to allow access from other devices on the network
    let listener = std::net::TcpListener::bind(("0.0.0.0", 0)).map_err(|e| e.to_string())?;
    let app_port = listener.local_addr().unwrap().port();
    
    std::thread::spawn(move || {
        for client in listener.incoming() {
            if let Ok(mut client_stream) = client {
                std::thread::spawn(move || {
                    use std::io::{Read, Write};
                    // Optional: read HTTP request
                    let mut buf = [0; 1024];
                    let _ = client_stream.read(&mut buf);
                    
                    // Write proper HTTP/1.1 headers
                    let header = "HTTP/1.1 200 OK\r\n\
                                  Content-Type: multipart/x-mixed-replace; boundary=ThisRandomString\r\n\
                                  Cache-Control: no-cache, no-store, must-revalidate\r\n\
                                  Pragma: no-cache\r\n\
                                  Expires: 0\r\n\
                                  Access-Control-Allow-Origin: *\r\n\
                                  Connection: close\r\n\r\n";
                    if client_stream.write_all(header.as_bytes()).is_err() { return; }
                    
                    // Connect to gst-launch TCP stream
                    if let Ok(mut gst_stream) = std::net::TcpStream::connect(("127.0.0.1", gst_port)) {
                        // Pump bytes continuously
                        let _ = std::io::copy(&mut gst_stream, &mut client_stream);
                    }
                });
            }
        }
    });
    
    Ok(app_port)
}

