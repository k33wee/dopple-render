use super::model::{AppModel, InteractionTuningProfile};
use crate::app::Message;
use cosmic::iced::Subscription;
use cosmic::iced::window::Id;
use cosmic::iced::{Length, Rectangle};
use cosmic::prelude::*;
use cosmic::surface::action::{app_popup, destroy_popup};
use cosmic::theme;
use cosmic::widget;
use wl_clipboard_rs::copy::{MimeType, Options, Source};

fn build_lan_url(api: u16, port: u16, profile: InteractionTuningProfile) -> String {
    if let Some(ip) = local_ipaddress::get() {
        format!(
            "http://{}:{}/?port={}&api={}&{}",
            ip,
            api,
            port,
            api,
            profile.query_string()
        )
    } else {
        format!(
            "http://localhost:{}/?port={}&api={}&{}",
            api,
            port,
            api,
            profile.query_string()
        )
    }
}

fn build_qr_data(url: &str) -> Option<cosmic::widget::qr_code::Data> {
    match cosmic::widget::qr_code::Data::new(url) {
        Ok(data) => Some(data),
        Err(err) => {
            log::warn!("Failed to generate QR code from URL: {}", err);
            None
        }
    }
}

impl AppModel {
    fn refresh_share_artifacts(&mut self) {
        if let Some(video_port) = self.sharing_port {
            let api = self.api_port.unwrap_or(video_port);
            let lan_url = build_lan_url(api, video_port, self.tuning_profile);
            self.qr_data = build_qr_data(&lan_url);
            self.share_url = Some(lan_url);
        } else {
            self.qr_data = None;
            self.share_url = None;
        }
    }
}

impl cosmic::Application for AppModel {
    type Executor = cosmic::executor::Default;
    type Flags = ();
    type Message = Message;

    const APP_ID: &'static str = "io.github.k33wee.dopple_render";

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
                share_url: None,
                qr_data: None,
                session_details: None,
                axum_shutdown_tx: None,
                axum_thread: None,
                tuning_profile: InteractionTuningProfile::Balanced,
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
                self.status = Some("Waiting for screen-share permission...".to_string());
                self.error = None;
                self.share_url = None;
                self.qr_data = None;
                self.session_details = None;
                let token = self.restore_token.clone();
                cosmic::task::future(async move {
                    cosmic::action::app(Message::MirrorReady(
                        crate::app::screencast::request_screencast(token).await,
                    ))
                })
            }
            Message::SelectInteractionProfile(profile) => {
                self.tuning_profile = profile;
                self.refresh_share_artifacts();
                self.status = Some(format!(
                    "Interaction profile set to {}",
                    self.tuning_profile.label()
                ));
                Task::none()
            }
            Message::Surface(cosmic::surface::Action::DestroyPopup(id)) => {
                if self.popup == Some(id) {
                    log::debug!("Clearing popup state for id {:?}", id);
                    self.popup = None;
                }
                cosmic::task::message(cosmic::Action::Cosmic(cosmic::app::Action::Surface(
                    cosmic::surface::Action::DestroyPopup(id),
                )))
            }
            Message::Surface(a) => {
                cosmic::task::message(cosmic::Action::Cosmic(cosmic::app::Action::Surface(a)))
            }
            Message::MirrorReady(Ok((info, port, api_port, pid, token, api_shutdown_tx))) => {
                self.capturing = false;
                self.error = None;
                self.status = Some("Mirroring is active".to_string());
                self.sharing_port = port;
                self.api_port = api_port;
                self.sharing_pid = pid;
                self.session_details = Some(info);
                if token.is_some() {
                    self.restore_token = token;
                }
                self.axum_shutdown_tx = api_shutdown_tx;

                self.refresh_share_artifacts();

                Task::none()
            }
            Message::MirrorReady(Err(e)) => {
                self.capturing = false;
                self.error = Some(e);
                self.status = None;
                self.sharing_port = None;
                self.api_port = None;
                self.sharing_pid = None;
                self.share_url = None;
                self.qr_data = None;
                self.session_details = None;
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
                self.share_url = None;
                self.qr_data = None;
                self.session_details = None;

                if let Some(tx) = self.axum_shutdown_tx.take() {
                    let _ = tx.send(());
                }
                if let Some(handle) = self.axum_thread.take() {
                    let _ = handle.join();
                }

                self.status = Some("Stopped sharing".to_string());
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
        let have_popup = self.popup;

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
                            log::debug!(
                                "Building popup content: capturing={}, sharing_pid={:?}, sharing_port={:?}",
                                state.capturing,
                                state.sharing_pid,
                                state.sharing_port
                            );
                            let mut content = widget::column::with_capacity(20)
                                .spacing(10)
                                .padding([10, 10])
                                .width(Length::Fill);

                            if state.capturing {
                                let header = widget::column::with_capacity(3)
                                    .spacing(8)
                                    .push(widget::text::title3("Starting mirroring..."))
                                    .push(widget::text(
                                        "Grant permission in the portal dialog to continue.",
                                    ))
                                    .push(widget::text::caption("Waiting for permission"));

                                content = content.push(
                                    widget::container(header)
                                        .width(Length::Fill)
                                        .class(theme::Container::Card)
                                        .padding(16),
                                );
                            } else if let Some(port) = state.sharing_port {
                                let share_url = state
                                    .share_url
                                    .clone()
                                    .unwrap_or_else(|| {
                                        build_lan_url(
                                            state.api_port.unwrap_or(port),
                                            port,
                                            state.tuning_profile,
                                        )
                                    });

                                let profile_row = InteractionTuningProfile::ALL.iter().fold(
                                    widget::row::with_capacity(3).spacing(8).width(Length::Fill),
                                    |row, profile| {
                                        let btn = if *profile == state.tuning_profile {
                                            widget::button::suggested(profile.label())
                                        } else {
                                            widget::button::standard(profile.label())
                                        }
                                        .width(Length::FillPortion(1))
                                        .on_press(Message::SelectInteractionProfile(*profile));
                                        row.push(btn)
                                    },
                                );

                                let tuning_sheet = widget::container(
                                    widget::column::with_capacity(3)
                                        .spacing(8)
                                        .push(widget::text::title4("Interaction profile"))
                                        .push(widget::text(
                                            "Switch tuning and QR/URL update instantly.",
                                        ))
                                        .push(profile_row),
                                )
                                .width(Length::Fill)
                                .class(theme::Container::Card)
                                .padding(12);

                                content = content.push(tuning_sheet);

                                let live_header = widget::column::with_capacity(2)
                                    .spacing(6)
                                    .push(widget::text::title3("Mirror is live"))
                                    .push(widget::text("Scan the QR code from another device."));

                                content = content.push(
                                    widget::container(live_header)
                                        .width(Length::Fill)
                                        .class(theme::Container::Card)
                                        .padding(16),
                                );

                                if let Some(qr_data) = &state.qr_data {
                                    let qr_sheet = widget::container(
                                        widget::column::with_capacity(1)
                                            .push(
                                                widget::container(
                                                    widget::qr_code(qr_data).total_size(176),
                                                )
                                                .width(Length::Fill)
                                                .center_x(Length::Fill),
                                            ),
                                    )
                                    .width(Length::Fill)
                                    .class(theme::Container::Card)
                                    .padding(12);
                                    content = content.push(qr_sheet);
                                }

                                let url_sheet = widget::container(
                                    widget::column::with_capacity(2)
                                        .spacing(6)
                                        .push(widget::text("Viewer URL:"))
                                        .push(widget::text(share_url.clone()).size(14).width(Length::Fill)),
                                )
                                .width(Length::Fill)
                                .class(theme::Container::Card)
                                .padding(12);
                                content = content.push(url_sheet);

                                let action_row = widget::row::with_capacity(2)
                                    .spacing(8)
                                    .width(Length::Fill)
                                    .push(
                                        widget::button::standard("Copy URL")
                                            .width(Length::FillPortion(1))
                                            .on_press(Message::CopyUrlRequested(share_url.clone())),
                                    )
                                    .push(
                                        widget::button::destructive("Stop Mirroring")
                                            .width(Length::FillPortion(1))
                                            .on_press(Message::StopMirror),
                                    );

                                content = content.push(
                                    widget::container(action_row)
                                        .width(Length::Fill)
                                        .class(theme::Container::Card)
                                        .padding(12),
                                );
                            } else {
                                let profile_row = InteractionTuningProfile::ALL.iter().fold(
                                    widget::row::with_capacity(3).spacing(8).width(Length::Fill),
                                    |row, profile| {
                                        let btn = if *profile == state.tuning_profile {
                                            widget::button::suggested(profile.label())
                                        } else {
                                            widget::button::standard(profile.label())
                                        }
                                        .width(Length::FillPortion(1))
                                        .on_press(Message::SelectInteractionProfile(*profile));
                                        row.push(btn)
                                    },
                                );

                                let intro = widget::column::with_capacity(3)
                                    .spacing(8)
                                    .push(widget::text::title3("Dopple Render"))
                                    .push(widget::text("Start sharing and connect from any device."))
                                    .push(widget::text::caption("A QR code will be generated automatically."));

                                let tuning_sheet = widget::container(
                                    widget::column::with_capacity(3)
                                        .spacing(8)
                                        .push(widget::text::title4("Interaction profile"))
                                        .push(widget::text("Choose how responsive touch/pen gestures should feel."))
                                        .push(profile_row),
                                )
                                .width(Length::Fill)
                                .class(theme::Container::Card)
                                .padding(12);

                                content = content
                                    .push(
                                        widget::container(intro)
                                            .width(Length::Fill)
                                            .class(theme::Container::Card)
                                            .padding(16),
                                    )
                                    .push(tuning_sheet)
                                    .push(
                                        widget::button::suggested("Start Mirroring")
                                            .width(Length::Fill)
                                            .on_press(Message::StartMirror),
                                    );
                            }

                            if let Some(e) = &state.error {
                                content = content
                                    .push(
                                        widget::container(
                                            widget::text(format!("Error: {}", e)).width(Length::Fill),
                                        )
                                        .class(theme::Container::Card)
                                        .padding(12),
                                    );
                            }
                            if let Some(s) = &state.status {
                                content = content
                                    .push(widget::text(format!("Status: {}", s)).width(Length::Fill).size(13));
                            }
                            if state.sharing_port.is_some()
                                && let Some(details) = &state.session_details
                            {
                                content = content.push(widget::text(format!("Session details: {}", details)).size(12));
                            }
                            Element::from(state.core.applet.popup_container(content))
                                .map(cosmic::Action::App)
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
                Message::Surface,
                None,
            )
            .into()
    }

    fn view_window(&self, _id: cosmic::iced::window::Id) -> Element<'_, Self::Message> {
        let mut content = widget::column::with_capacity(4).spacing(8);

        if self.capturing {
            content = content.push(widget::text("Mirroring...").width(Length::Fill));
        } else {
            content = content
                .push(widget::button::text("Start Mirroring").on_press(Message::StartMirror));
        }
        if let Some(e) = &self.error {
            content = content.push(widget::text(format!("Error: {}", e)).width(Length::Fill));
        }
        self.core.applet.popup_container(content).into()
    }

    fn subscription(&self) -> Subscription<Self::Message> {
        Subscription::none()
    }
}
