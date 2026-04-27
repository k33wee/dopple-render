use cosmic::prelude::*;
use cosmic::widget;
use cosmic::iced::{Length, Rectangle};
use cosmic::iced::window::Id;
use cosmic::surface::action::{app_popup, destroy_popup};
use ashpd::desktop::screencast::{Screencast, SourceType, CursorMode, PersistMode};
use ashpd::WindowIdentifier;
use cosmic::iced::Subscription;
use std::process::Command;
use std::os::unix::io::RawFd;
use libc as libc_crate;

pub struct AppModel {
    core: cosmic::Core,
    popup: Option<Id>,
    capturing: bool,
    error: Option<String>,
    status: Option<String>,
}

#[derive(Debug, Clone)]
pub enum Message {
    StartMirror,
    MirrorReady(Result<String, String>),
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
                // Spawn an async task that will return a libcosmic Action wrapping our Message
                return cosmic::task::future(async move {
                    cosmic::action::app(Message::MirrorReady(request_screencast().await))
                });
            }
            Message::Surface(a) => {
                return cosmic::task::message(cosmic::Action::Cosmic(cosmic::app::Action::Surface(a)));
            }
            Message::MirrorReady(Ok(info)) => {
                self.capturing = false;
                self.error = None;
                self.status = Some(info);
                Task::none()
            }
            Message::MirrorReady(Err(e)) => {
                self.capturing = false;
                self.error = Some(e);
                self.status = None;
                Task::none()
            }
        }
    }

    // Panel button view
    fn view(&self) -> Element<'_, Self::Message> {
        log::debug!("Rendering panel icon (capturing={}, error={:?})", self.capturing, self.error);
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
                            let mut content = widget::list_column()
                                .padding(16)
                                .spacing(16);

                            if state.capturing {
                                content = content.add(widget::text("Mirroring...").width(Length::Fill));
                            } else {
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
async fn request_screencast() -> Result<String, String> {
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
            None,
            PersistMode::DoNot,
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

    // Collect streams metadata (node ids, size, position), if any
    let mut info = String::new();
    for stream in response.streams() {
        let line = format!(
            "node={} size={:?} pos={:?}; ",
            stream.pipe_wire_node_id(),
            stream.size(),
            stream.position()
        );
        log::info!("Screencast stream: {}", line);
        info.push_str(&line);
    }

    // Attempt to open the PipeWire remote so we can consume the streams
    match proxy.open_pipe_wire_remote(&session).await {
        Ok(fd) => {
            log::info!("Obtained PipeWire remote fd: {}", fd);
            info.push_str(&format!("pipewire_fd={}; ", fd));
            // Try a simple probe: check that fd is valid and dup it to ensure we can use it
            unsafe {
                if libc_crate::fcntl(fd, libc_crate::F_GETFD) == -1 {
                    log::warn!("PipeWire remote fd {} appears invalid", fd);
                } else {
                    // Duplicate the fd so we can safely close our copy later if needed
                    let dup_fd = libc_crate::dup(fd);
                    if dup_fd == -1 {
                        log::warn!("Failed to dup PipeWire fd {}", fd);
                    } else {
                        log::info!("Duplicated PipeWire fd: {}", dup_fd);
                        // close the duplicate immediately (this is just a probe)
                        libc_crate::close(dup_fd);
                    }
                }
            }
        }
        Err(e) => {
            log::warn!("Failed to open PipeWire remote: {}", e);
            // don't fail the whole operation; return stream info but note missing remote
            info.push_str("pipewire_fd=unavailable; ");
        }
    }

    if info.is_empty() {
        Ok("Started screencast (no streams returned)".to_string())
    } else {
        Ok(info)
    }
}
