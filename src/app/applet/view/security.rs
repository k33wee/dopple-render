use cosmic::Element;
use cosmic::iced::Length;
use cosmic::widget;

use super::super::{Applet, Message};
use super::locked_note;
use crate::app::server::ServerSecurityMode;

pub(super) fn page(app: &Applet) -> Element<'_, Message> {
    let mut security = widget::settings::section().title("Connection security");
    for mode in [
        ServerSecurityMode::InsecureHttp,
        ServerSecurityMode::SecureLanTls,
    ] {
        security = security.add(
            widget::settings::item::builder(mode.label())
                .description(hint(mode))
                .radio(mode, Some(app.security_mode), Message::SecurityMode),
        );
    }
    let mut content = widget::Column::new()
        .spacing(16)
        .width(Length::Fill)
        .push(security);
    if app.security_mode == ServerSecurityMode::SecureLanTls {
        let mut access = widget::settings::section().title("Access control").add(
            widget::settings::item::builder("Require password")
                .description("Viewers must enter it before they see or control the stream.")
                .checkbox(app.require_password, Message::RequirePassword),
        );
        if app.require_password {
            access = access.add(
                widget::settings::item::builder("Password").control(
                    widget::text_input("Password", &app.password)
                        .on_input(Message::PasswordInput)
                        .password()
                        .width(Length::Fixed(220.0)),
                ),
            );
        }
        content = content.push(access);
    }
    content
        .push_maybe(locked_note(app).map(widget::text::caption))
        .into()
}

fn hint(mode: ServerSecurityMode) -> &'static str {
    match mode {
        ServerSecurityMode::InsecureHttp => "Plain HTTP. Fine on a trusted network.",
        ServerSecurityMode::SecureLanTls => {
            "HTTPS with a self-signed certificate made on this computer."
        }
    }
}
