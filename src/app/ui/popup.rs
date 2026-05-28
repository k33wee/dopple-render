use super::model::{AppModel, InteractionTuningProfile};
use super::share::build_lan_url;
use crate::app::Message;
use crate::app::server::ServerSecurityMode;
use cosmic::iced::Length;
use cosmic::iced::widget::text::Wrapping;
use cosmic::prelude::*;
use cosmic::theme;
use cosmic::widget;

pub(super) fn popup_content(state: &AppModel) -> Element<'_, cosmic::Action<Message>> {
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

    if !state.capturing && state.sharing_port.is_none() {
        let security_row = [
            ServerSecurityMode::InsecureHttp,
            ServerSecurityMode::SecureLanTls,
        ]
        .iter()
        .fold(
            widget::row::with_capacity(2).spacing(8).width(Length::Fill),
            |row, mode| {
                let btn = if *mode == state.server_security_mode {
                    widget::button::suggested(mode.label())
                } else {
                    widget::button::standard(mode.label())
                }
                .width(Length::Fill)
                .on_press(Message::SelectServerSecurityMode(*mode));
                row.push(widget::container(btn).width(Length::FillPortion(1)))
            },
        );

        let security_sheet = widget::container(
            widget::column::with_capacity(3)
                .spacing(8)
                .push(widget::text::title4("Connection security"))
                .push(widget::text(
                    "Use Secure LAN for HTTPS with a local self-signed certificate.",
                ))
                .push(security_row),
        )
        .width(Length::Fill)
        .class(theme::Container::Card)
        .padding(12);

        content = content.push(security_sheet);

        if state.server_security_mode == ServerSecurityMode::SecureLanTls {
            let password_toggle = widget::toggler(state.require_password)
                .label(Some("Require password".to_string()))
                .on_toggle(Message::ToggleRequirePassword);

            let mut auth_column = widget::column::with_capacity(3)
                .spacing(8)
                .push(widget::text::title4("Access control"))
                .push(widget::text(
                    "Require a password before clients can view and control the stream.",
                ))
                .push(password_toggle);

            if state.require_password {
                auth_column = auth_column.push(
                    widget::text_input("Password", &state.password_input)
                        .on_input(Message::PasswordInputChanged)
                        .password(),
                );
            }

            let auth_sheet = widget::container(auth_column)
                .width(Length::Fill)
                .class(theme::Container::Card)
                .padding(12);

            content = content.push(auth_sheet);
        }
    }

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
        let share_url = state.share_url.clone().unwrap_or_else(|| {
            build_lan_url(
                state.api_port.unwrap_or(port),
                state.tuning_profile,
                state.server_security_mode,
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
                .width(Length::Fill)
                .on_press(Message::SelectInteractionProfile(*profile));
                row.push(widget::container(btn).width(Length::FillPortion(1)))
            },
        );

        let tuning_sheet = widget::container(
            widget::column::with_capacity(3)
                .spacing(8)
                .push(widget::text::title4("Interaction profile"))
                .push(widget::text("Switch tuning and QR/URL update instantly."))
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

        let pointer_target_helper =
            "Choose a window target or use Fullscreen / source for display-level mapping.";

        let selected_pointer_target =
            state
                .pointer_target_selection
                .as_ref()
                .and_then(|selected| {
                    state
                        .pointer_target_options
                        .iter()
                        .find(|option| &option.id == selected)
                });

        let target_picker = cosmic::iced::widget::pick_list(
            state.pointer_target_options.clone(),
            selected_pointer_target,
            |option| Message::SelectPointerTarget(option.id),
        )
        .placeholder("Choose pointer target...")
        .width(Length::Fill);

        let selected_pointer_target_detail =
            selected_pointer_target.map(|option| option.detail.clone());

        let target_sheet = widget::container(
            widget::column::with_capacity(5)
                .spacing(8)
                .push(widget::text::title4("Pointer target"))
                .push(widget::text(pointer_target_helper))
                .push(target_picker)
                .push_maybe(selected_pointer_target_detail.map(|detail| {
                    widget::text(detail)
                        .size(12)
                        .width(Length::Fill)
                        .wrapping(Wrapping::WordOrGlyph)
                }))
                .push_maybe((state.pointer_target_options.len() <= 1).then(|| {
                    widget::text::caption(
                        "Waiting for additional active windows from the compositor...",
                    )
                })),
        )
        .width(Length::Fill)
        .class(theme::Container::Card)
        .padding(12);

        content = content.push(target_sheet);

        if let Some(qr_data) = &state.qr_data {
            let qr_sheet = widget::container(
                widget::column::with_capacity(1).push(
                    widget::container(widget::qr_code(qr_data).total_size(176))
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
            widget::column::with_capacity(3)
                .spacing(6)
                .push(
                    widget::row::with_capacity(2)
                        .spacing(8)
                        .width(Length::Fill)
                        .push(
                            widget::container(widget::text::title4("Viewer URL"))
                                .width(Length::FillPortion(3)),
                        )
                        .push(
                            widget::button::standard(if state.viewer_url_expanded {
                                "Hide"
                            } else {
                                "Show"
                            })
                            .width(Length::FillPortion(1))
                            .on_press(Message::ToggleViewerUrlExpanded),
                        ),
                )
                .push_maybe(state.viewer_url_expanded.then(|| {
                    widget::text(share_url.clone())
                        .size(13)
                        .width(Length::Fill)
                        .wrapping(Wrapping::WordOrGlyph)
                })),
        )
        .width(Length::Fill)
        .class(theme::Container::Card)
        .padding(12);
        content = content.push(url_sheet);

        let tls_note = if state.server_security_mode == ServerSecurityMode::SecureLanTls {
            state.tls_status.as_ref().map(|tls_status| {
                if tls_status.reused_existing {
                    format!("TLS certificate in use: {}", tls_status.cert_path.display())
                } else {
                    format!(
                        "Generated TLS certificate: {}",
                        tls_status.cert_path.display()
                    )
                }
            })
        } else {
            None
        };

        if state.status.is_some() || state.session_details.is_some() || tls_note.is_some() {
            let info_sheet = widget::container(
                widget::column::with_capacity(5)
                    .spacing(6)
                    .push(
                        widget::row::with_capacity(2)
                            .spacing(8)
                            .width(Length::Fill)
                            .push(
                                widget::container(widget::text::title4("Session info"))
                                    .width(Length::FillPortion(3)),
                            )
                            .push(
                                widget::button::standard(if state.session_info_expanded {
                                    "Hide"
                                } else {
                                    "Show"
                                })
                                .width(Length::FillPortion(1))
                                .on_press(Message::ToggleSessionInfoExpanded),
                            ),
                    )
                    .push_maybe(state.session_info_expanded.then(|| {
                        let mut details_col = widget::column::with_capacity(3).spacing(6);
                        if let Some(status) = &state.status {
                            details_col = details_col.push(
                                widget::text(format!("Status: {}", status))
                                    .width(Length::Fill)
                                    .size(13),
                            );
                        }
                        if let Some(details) = &state.session_details {
                            details_col = details_col.push(
                                widget::text(format!("Session details: {}", details))
                                    .size(12)
                                    .width(Length::Fill)
                                    .wrapping(Wrapping::WordOrGlyph),
                            );
                        }
                        if let Some(tls_note) = tls_note.clone() {
                            details_col = details_col.push(
                                widget::text(tls_note)
                                    .size(12)
                                    .width(Length::Fill)
                                    .wrapping(Wrapping::WordOrGlyph),
                            );
                        }
                        details_col
                    })),
            )
            .width(Length::Fill)
            .class(theme::Container::Card)
            .padding(12);
            content = content.push(info_sheet);
        }

        let primary_actions = widget::row::with_capacity(2)
            .spacing(8)
            .width(Length::Fill)
            .push(
                widget::container(
                    if state.pointer_enabled {
                        widget::button::standard("Disable Input")
                    } else {
                        widget::button::suggested("Enable Input")
                    }
                    .width(Length::Fill)
                    .on_press(Message::TogglePointerControl),
                )
                .width(Length::FillPortion(1)),
            )
            .push(
                widget::container(
                    widget::button::standard("Copy Link")
                        .width(Length::Fill)
                        .on_press(Message::CopyUrlRequested(share_url.clone())),
                )
                .width(Length::FillPortion(1)),
            );

        let action_column = widget::column::with_capacity(2)
            .spacing(8)
            .push(primary_actions)
            .push(
                widget::button::destructive("Stop Sharing")
                    .width(Length::Fill)
                    .on_press(Message::StopMirror),
            );

        content = content.push(
            widget::container(action_column)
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
                .width(Length::Fill)
                .on_press(Message::SelectInteractionProfile(*profile));
                row.push(widget::container(btn).width(Length::FillPortion(1)))
            },
        );

        let port_input = widget::text_input("Share port", &state.share_port_input)
            .on_input(Message::SharePortInputChanged)
            .width(Length::Fill);

        let intro = widget::column::with_capacity(6)
            .spacing(8)
            .push(widget::text::title3("Dopple Render"))
            .push(widget::text("Start sharing and connect from any device."))
            .push(widget::text::caption(
                "A QR code will be generated automatically.",
            ))
            .push(widget::text::title4("Share port"))
            .push(widget::text(
                "Default is 4242. Change it only if you need a different LAN port.",
            ))
            .push(port_input);

        let tuning_sheet = widget::container(
            widget::column::with_capacity(3)
                .spacing(8)
                .push(widget::text::title4("Interaction profile"))
                .push(widget::text(
                    "Choose how responsive touch/pen gestures should feel.",
                ))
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
        content = content.push(
            widget::container(widget::text(format!("Error: {}", e)).width(Length::Fill))
                .class(theme::Container::Card)
                .padding(12),
        );
    }
    if state.sharing_port.is_none()
        && let Some(s) = &state.status
    {
        content = content.push(
            widget::text(format!("Status: {}", s))
                .width(Length::Fill)
                .size(13),
        );
    }

    Element::from(state.core.applet.popup_container(content)).map(cosmic::Action::App)
}
