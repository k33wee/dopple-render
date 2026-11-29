mod about;
mod home;
mod interaction;
mod pointer;
mod security;
mod stream;

use cosmic::iced::{Alignment, Length};
use cosmic::widget::{self, container, text};
use cosmic::{Element, theme};

use super::POPUP_SIZE;
use super::{Applet, Message, Page, Phase};
use crate::app::style as controls;

pub(super) fn popup(app: &Applet) -> Element<'_, Message> {
    let mut content = widget::Column::new()
        .spacing(12)
        .width(Length::Fill)
        .height(Length::Fill);
    if app.page == Page::Home {
        content = content.push(header());
    }
    let body = match app.page {
        Page::Home => home::page(app),
        Page::Security => security::page(app),
        Page::Interaction => interaction::page(app),
        Page::Stream => stream::page(app),
        Page::Pointer => pointer::page(app),
        Page::About => about::page(),
    };
    content = content
        .push(
            widget::scrollable(body)
                .width(Length::Fill)
                .height(Length::Fill),
        )
        .push(widget::divider::horizontal::light())
        .push(footer(app));
    // The panel popup is sized to whatever its content lays out to, with no
    // height to fill, so its content is pinned to the popup size and only the
    // body scrolls. A standalone window fills the window instead.
    let (width, height) = if app.standalone {
        (Length::Fill, Length::Fill)
    } else {
        (
            Length::Fixed(POPUP_SIZE.0 as f32),
            Length::Fixed(POPUP_SIZE.1 as f32),
        )
    };
    container(content)
        .padding(16)
        .width(width)
        .height(height)
        .into()
}

fn header() -> Element<'static, Message> {
    widget::Row::new()
        .height(32)
        .width(Length::Fill)
        .align_y(Alignment::Center)
        .push(widget::tooltip(
            icon_button("help-about-symbolic", Message::ShowAbout),
            text::body("About"),
            widget::tooltip::Position::Bottom,
        ))
        .into()
}

fn icon_button(
    name: &'static str,
    message: Message,
) -> widget::button::IconButton<'static, Message> {
    widget::button::icon(widget::icon::from_name(name).handle())
        .width(32)
        .height(32)
        .padding(6)
        .on_press(message)
}

fn footer(app: &Applet) -> Element<'_, Message> {
    if app.page != Page::Home {
        return back_button();
    }
    home::actions(app)
}

fn back_button() -> Element<'static, Message> {
    widget::button::text("Back")
        .leading_icon(widget::icon::from_name("go-previous-symbolic").handle())
        .on_press(Message::ShowHome)
        .into()
}

/// A row that opens a sub-page, showing the current value on the right.
pub(super) fn link_row<'a>(
    title: &'a str,
    value: String,
    message: Message,
) -> widget::list::ListButton<'a, Message> {
    widget::list::button(widget::settings::item(
        title,
        widget::Row::new()
            .spacing(8)
            .align_y(Alignment::Center)
            .push(text::body(value))
            .push(widget::icon::from_name("go-next-symbolic").icon().size(16)),
    ))
    .on_press(message)
}

pub(super) fn error_notice(error: &str) -> Element<'_, Message> {
    container(
        widget::Column::new()
            .spacing(8)
            .push(text::body(error))
            .push(controls::text("Dismiss").on_press(Message::DismissError)),
    )
    .padding(12)
    .width(Length::Fill)
    .class(theme::Container::Card)
    .into()
}

/// Mirroring is starting or live: settings that only apply to the next
/// session are locked until it ends.
pub(super) fn locked_note(app: &Applet) -> Option<&'static str> {
    (app.phase() != Phase::Idle).then_some("This unlocks again after mirroring stops.")
}
