use super::model::{AppModel, InteractionTuningProfile};
use super::share::build_lan_url;
use crate::app::Message;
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
            build_lan_url(state.api_port.unwrap_or(port), port, state.tuning_profile)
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
            widget::column::with_capacity(2)
                .spacing(6)
                .push(widget::text("Viewer URL:"))
                .push(
                    widget::text(share_url.clone())
                        .size(13)
                        .width(Length::Fill)
                        .wrapping(Wrapping::WordOrGlyph),
                ),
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
            .push(widget::text::caption(
                "A QR code will be generated automatically.",
            ));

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
    if let Some(s) = &state.status {
        content = content.push(
            widget::text(format!("Status: {}", s))
                .width(Length::Fill)
                .size(13),
        );
    }
    if state.sharing_port.is_some()
        && let Some(details) = &state.session_details
    {
        content = content.push(widget::text(format!("Session details: {}", details)).size(12));
    }

    Element::from(state.core.applet.popup_container(content)).map(cosmic::Action::App)
}
