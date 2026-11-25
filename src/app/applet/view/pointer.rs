use cosmic::Element;
use cosmic::iced::Length;
use cosmic::widget;

use super::super::{Applet, Message};

pub(super) fn page(app: &Applet) -> Element<'_, Message> {
    let selected = app
        .pointer_targets
        .iter()
        .position(|option| Some(&option.id) == app.pointer_target.as_ref());
    let mut target: widget::settings::Section<'_, Message> =
        widget::settings::section().title("Pointer target");
    for (index, option) in app.pointer_targets.iter().enumerate() {
        target = target.add(
            widget::settings::item::builder(option.label.clone())
                .description(option.detail.clone())
                .radio(index, selected, Message::PointerTarget),
        );
    }
    if app.pointer_targets.len() <= 1 {
        target = target.add(widget::text::caption(
            "Waiting for the compositor to report other windows...",
        ));
    }

    let mut content = widget::Column::new()
        .spacing(16)
        .width(Length::Fill)
        .push(widget::text::body(
            "Choose the window that remote pointer events land on, or use the \
             shared source for display-level mapping.",
        ))
        .push(target);
    if let Some(session) = &app.session {
        let note = if session.is_window_share && !session.shared_source_pointer_target_available {
            "The shared window has no known geometry; whole-desktop mapping is used instead."
        } else if session.is_window_share {
            "The shared window has known geometry, so it can be a pointer target."
        } else if session.shared_source_pointer_target_available {
            "The shared source has known geometry, so it can be a pointer target."
        } else {
            "A screen share always maps onto the whole display."
        };
        let remote_input: widget::settings::Section<'_, Message> = widget::settings::section()
            .title("Remote input")
            .add(
                widget::settings::item::builder("Allow remote input")
                    .description("Mouse, touch, and Pencil events from viewers.")
                    .checkbox(session.pointer_enabled(), |_| Message::TogglePointer),
            )
            .add(
                widget::settings::item::builder("Shared source")
                    .description(note)
                    .control(widget::Space::new().width(Length::Shrink)),
            );
        content = content.push(remote_input);
    }
    content.into()
}
