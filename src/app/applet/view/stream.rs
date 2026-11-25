use cosmic::Element;
use cosmic::iced::Length;
use cosmic::widget::{self, text};

use super::super::{Applet, Message, Phase};
use crate::app::screencast::{MAX_JPEG_QUALITY, MAX_STREAM_FPS, MIN_JPEG_QUALITY, MIN_STREAM_FPS};
use crate::app::style as controls;

pub(super) fn page(app: &Applet) -> Element<'_, Message> {
    let stream = widget::settings::section()
        .title("Stream")
        .add(
            widget::settings::item::builder("Frames per second")
                .description(format!("{MIN_STREAM_FPS} to {MAX_STREAM_FPS}"))
                .control(number_input(&app.stream_fps, Message::StreamFpsInput, "60")),
        )
        .add(
            widget::settings::item::builder("JPEG quality")
                .description(format!("{MIN_JPEG_QUALITY} to {MAX_JPEG_QUALITY}"))
                .control(number_input(
                    &app.stream_quality,
                    Message::StreamQualityInput,
                    "50",
                )),
        );
    let mut content = widget::Column::new()
        .spacing(16)
        .width(Length::Fill)
        .push(stream);
    if app.phase() == Phase::Live {
        content = content.push(widget::text::caption(
            "Applying restarts the pipeline and briefly reconnects viewers.",
        ));
        let apply = if app.applying_stream {
            controls::standard("Applying...")
        } else {
            controls::suggested("Apply").on_press(Message::ApplyStream)
        };
        content = content.push(apply.width(Length::Fill));
    } else {
        content = content.push(text::caption(
            "These settings are used when mirroring starts.",
        ));
    }
    content.into()
}

/// A short digits-only field; `placeholder` shows the default.
fn number_input<'a>(
    value: &'a str,
    on_input: fn(String) -> Message,
    placeholder: &'a str,
) -> widget::TextInput<'a, Message> {
    widget::text_input(placeholder, value)
        .on_input(on_input)
        .width(Length::Fixed(100.0))
}
