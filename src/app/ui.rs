use crate::app::Message;
use cosmic::iced::window::Id;
use cosmic::iced::Subscription;
use cosmic::iced::{Length, Rectangle};
use cosmic::prelude::*;
use cosmic::surface::action::{app_popup, destroy_popup};
use cosmic::widget;
use std::process::Command;
use wl_clipboard_rs::copy::{MimeType, Options, Source};

pub struct AppModel {
    core: cosmic::Core,
    popup: Option<Id>,
    capturing: bool,
    error: Option<String>,
    status: Option<String>,
    sharing_pid: Option<u32>,
    sharing_port: Option<u16>,
    api_port: Option<u16>,
    restore_token: Option<String>,
    axum_shutdown_tx: Option<std::sync::mpsc::Sender<()>>,
    axum_thread: Option<std::thread::JoinHandle<()>>,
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

    fn init(
        core: cosmic::Core,
        _flags: Self::Flags,
    ) -> (Self, Task<cosmic::Action<Self::Message>>) {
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
                return cosmic::task::future(async move {
                    cosmic::action::app(Message::MirrorReady(
                        crate::app::screencast::request_screencast(token).await,
                    ))
                });
            }
            Message::Surface(cosmic::surface::Action::DestroyPopup(id)) => {
                if self.popup == Some(id) {
                    log::debug!("Clearing popup state for id {:?}", id);
                    self.popup = None;
                }
                return cosmic::task::message(cosmic::Action::Cosmic(
                    cosmic::app::Action::Surface(cosmic::surface::Action::DestroyPopup(id)),
                ));
            }
            Message::Surface(a) => {
                return cosmic::task::message(cosmic::Action::Cosmic(
                    cosmic::app::Action::Surface(a),
                ));
            }
            Message::MirrorReady(Ok((info, port, api_port, pid, token, api_shutdown_tx))) => {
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
                if let Some(pid) = self.sharing_pid {
                    unsafe {
                        let r = libc::kill(pid as i32, libc::SIGTERM);
                        if r != 0 {
                            log::warn!(
                                "Failed to SIGTERM pid {}: {}",
                                pid,
                                std::io::Error::last_os_error()
                            );
                        } else {
                            log::info!("Sent SIGTERM to pid {}", pid);
                        }
                    }
                    self.sharing_pid = None;
                }
                self.sharing_port = None;
                self.api_port = None;
                self.restore_token = None;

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
                if let Some(port) = self.sharing_port {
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
                    let _ = Command::new("xdg-open").arg(&url).spawn();
                } else {
                    log::warn!("Cannot open browser: no sharing port available");
                }
                Task::none()
            }
        }
    }

    fn view(&self) -> Element<'_, Self::Message> {
        log::debug!(
            "Rendering panel icon (capturing={}, error={:?}, sharing_pid={:?}, sharing_port={:?})",
            self.capturing,
            self.error,
            self.sharing_pid,
            self.sharing_port
        );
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
                            log::debug!("Building popup content: capturing={}, sharing_pid={:?}, sharing_port={:?}",
                                state.capturing, state.sharing_pid, state.sharing_port);
                            let mut content = widget::list_column()
                                .padding(16)
                                .spacing(16);

                            if state.capturing {
                                log::debug!("Adding 'Mirroring...' text to popup");
                                content = content.add(widget::text("Mirroring...").width(Length::Fill));
                            } else if let Some(port) = state.sharing_port {
                                log::debug!("Adding 'Stop Mirroring' button to popup");
                                content = content.add(widget::button::text("Stop Mirroring").on_press(Message::StopMirror));
                                log::debug!("Adding sharing URL and full viewer URL to popup: port={}", port);
                                let api = state.api_port.unwrap_or(port);

                                let lan_url = if let Some(ip) = local_ipaddress::get() {
                                    format!("http://{}:{}/?port={}&api={}", ip, api, port, api)
                                } else {
                                    format!("http://localhost:{}/?port={}&api={}", api, port, api)
                                };

                                content = content.add(widget::text("Viewer URL:").width(Length::Fill));
                                content = content.add(widget::text(lan_url.clone()).width(Length::Fill));
                                content = content.add(widget::button::text("Copy URL").on_press(Message::CopyUrlRequested(lan_url.clone())));
                                content = content.add(widget::button::text("Open in Browser").on_press(Message::OpenBrowser));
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

        self.core
            .applet
            .applet_tooltip::<Message>(
                btn,
                "Screen mirroring",
                self.popup.is_some(),
                |a| Message::Surface(a),
                None,
            )
            .into()
    }

    fn view_window(&self, _id: cosmic::iced::window::Id) -> Element<'_, Self::Message> {
        let mut content = widget::list_column().padding(16).spacing(16);

        if self.capturing {
            content = content.add(widget::text("Mirroring...").width(Length::Fill));
        } else {
            content =
                content.add(widget::button::text("Start Mirroring").on_press(Message::StartMirror));
        }
        if let Some(e) = &self.error {
            content = content.add(widget::text(format!("Error: {}", e)).width(Length::Fill));
        }
        self.core.applet.popup_container(content).into()
    }

    fn subscription(&self) -> Subscription<Self::Message> {
        Subscription::none()
    }
}
