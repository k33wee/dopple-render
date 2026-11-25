use cosmic::Element;
use cosmic::iced::Length;
use cosmic::iced::widget::text::Wrapping;
use cosmic::widget::{self, text};

use super::super::{Applet, Message, Phase};
use super::{error_notice, link_row};
use crate::app::style as controls;

pub(super) fn page(app: &Applet) -> Element<'_, Message> {
    let mut content = widget::Column::new().spacing(16).width(Length::Fill);
    content = content.push(text::heading(app.phase().label()));
    match app.phase() {
        Phase::Idle => content = content.push(idle(app)),
        Phase::Starting => {
            content = content.push(text::body(
                "Grant permission in the portal dialog to continue.",
            ));
        }
        Phase::Live => content = content.push(live(app)),
    }
    if let Some(error) = &app.error {
        content = content.push(error_notice(error));
    }
    if let Some(notice) = &app.notice {
        content = content.push(text::caption(notice));
    }
    content.into()
}

fn idle(app: &Applet) -> Element<'_, Message> {
    let mut content = widget::Column::new().spacing(16).width(Length::Fill);
    content = content.push(text::caption(
        "Start asks for a screen or window, then serves it to browsers on your LAN.",
    ));
    let port = widget::text_input("4242", &app.share_port)
        .on_input(Message::SharePortInput)
        .width(Length::Fixed(120.0));
    let summary: widget::settings::Section<'_, Message> =
        widget::settings::section().title("This mirror");
    content = content.push(
        summary
            .add(link_row(
                "Connection",
                app.security_mode.label().to_string(),
                Message::ShowSecurity,
            ))
            .add(link_row(
                "Interaction",
                app.profile.label().to_string(),
                Message::ShowInteraction,
            ))
            .add(link_row(
                "Stream",
                app.stream_settings.summary(),
                Message::ShowStream,
            ))
            .add(
                widget::settings::item::builder("Share port")
                    .description("The LAN port viewers connect to.")
                    .control(port),
            ),
    );
    content.into()
}

fn live(app: &Applet) -> Element<'_, Message> {
    let mut content = widget::Column::new().spacing(16).width(Length::Fill);
    let url = app.share_url().unwrap_or_default();
    let connect = widget::Column::new()
        .spacing(8)
        .push(text::body("Scan from another device, or copy the link."))
        .push_maybe(app.qr.as_ref().map(|data| {
            widget::container(widget::qr_code(data).total_size(148))
                .width(Length::Fill)
                .center_x(Length::Fill)
        }))
        .push(
            text(url)
                .size(13)
                .width(Length::Fill)
                .wrapping(Wrapping::WordOrGlyph),
        );
    content = content.push(
        widget::container(connect)
            .padding(16)
            .width(Length::Fill)
            .class(cosmic::theme::Container::Card),
    );

    let pointer_target = app
        .pointer_targets
        .iter()
        .find(|option| Some(&option.id) == app.pointer_target.as_ref())
        .map(|option| option.label.clone())
        .unwrap_or_else(|| "Choose a target".to_string());
    let stream = if app.applying_stream {
        "Applying...".to_string()
    } else {
        app.stream_settings.summary()
    };
    let mut summary: widget::settings::Section<'_, Message> = widget::settings::section()
        .title("This mirror")
        .add(link_row(
            "Connection",
            app.security_mode.label().to_string(),
            Message::ShowSecurity,
        ))
        .add(link_row(
            "Interaction",
            app.profile.label().to_string(),
            Message::ShowInteraction,
        ))
        .add(link_row("Stream", stream, Message::ShowStream))
        .add(link_row(
            "Pointer target",
            pointer_target,
            Message::ShowPointer,
        ));
    if let Some(session) = &app.session {
        summary = summary.add(
            widget::settings::item::builder("Remote input")
                .description("Mouse, touch, and Pencil events from viewers.")
                .control(
                    controls::standard(if session.pointer_enabled() {
                        "Disable"
                    } else {
                        "Enable"
                    })
                    .on_press(Message::TogglePointer),
                ),
        );
    }
    content = content.push(summary);

    if let Some(session) = &app.session {
        let mut details = widget::settings::section().title("Session");
        details = details.add(
            widget::settings::item::builder("Stream")
                .description(session.info.clone())
                .control(widget::Space::new().width(Length::Shrink)),
        );
        if let Some(pid) = session.pid {
            details = details.add(
                widget::settings::item::builder("Stream process")
                    .description(format!("GStreamer pid {pid}"))
                    .control(widget::Space::new().width(Length::Shrink)),
            );
        }
        if let Some(note) = session.tls_note() {
            details = details.add(
                widget::settings::item::builder("Certificate")
                    .description(note)
                    .control(widget::Space::new().width(Length::Shrink)),
            );
        }
        content = content.push(details);
    }
    content.into()
}

pub(super) fn actions(app: &Applet) -> Element<'_, Message> {
    match app.phase() {
        Phase::Idle => controls::suggested("Start mirroring")
            .on_press(Message::Start)
            .width(Length::Fill)
            .into(),
        Phase::Starting => controls::standard(app.phase().label())
            .width(Length::Fill)
            .into(),
        Phase::Live => widget::Row::new()
            .spacing(8)
            .push(
                controls::standard("Copy link")
                    .on_press(Message::CopyUrl)
                    .width(Length::Fill),
            )
            .push(
                controls::destructive("Stop mirroring")
                    .on_press(Message::Stop)
                    .width(Length::Fill),
            )
            .into(),
    }
}
