use cosmic::Element;
use cosmic::iced::Length;
use cosmic::widget;

use super::super::{Applet, Message};
use crate::app::tuning::InteractionTuningProfile;

pub(super) fn page(app: &Applet) -> Element<'_, Message> {
    let mut profiles = widget::settings::section().title("Interaction profile");
    for profile in InteractionTuningProfile::ALL {
        profiles = profiles.add(
            widget::settings::item::builder(profile.label())
                .description(profile.description())
                .radio(profile, Some(app.profile), Message::Profile),
        );
    }
    widget::Column::new()
        .spacing(16)
        .width(Length::Fill)
        .push(profiles)
        .push(widget::text::caption(
            "Switching updates the viewer URL and QR code instantly. \
             Viewers pick it up on their next load.",
        ))
        .into()
}
