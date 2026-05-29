use super::model::{AppModel, DEFAULT_SHARE_PORT, InteractionTuningProfile};
use super::popup::popup_content;
use super::update::handle_message;
use crate::app::Message;
use crate::app::screencast::StreamSettings;
use crate::app::server::ServerSecurityMode;
use cosmic::iced::window::Id;
use cosmic::iced::{Length, Rectangle, Subscription};
use cosmic::prelude::*;
use cosmic::surface::action::{app_popup, destroy_popup};
use cosmic::widget;
use std::time::Duration;

fn panel_icon_name(model: &AppModel) -> &'static str {
    if model.sharing_port.is_some() {
        "emblem-shared-symbolic"
    } else if model.capturing {
        "media-record-symbolic"
    } else {
        "display-symbolic"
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
        let stream_settings = StreamSettings::default();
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
                server_security_mode: ServerSecurityMode::InsecureHttp,
                tls_status: None,
                pointer_enabled: true,
                pointer_enabled_shared: None,
                viewer_url_expanded: false,
                session_info_expanded: false,
                require_password: false,
                password_input: String::new(),
                share_port_input: DEFAULT_SHARE_PORT.to_string(),
                gst_runtime: None,
                stream_settings,
                stream_fps_input: stream_settings.max_fps.to_string(),
                stream_quality_input: stream_settings.jpeg_quality.to_string(),
                applying_stream_settings: false,
                pointer_target_options: Vec::new(),
                pointer_target_selection: None,
                shared_source_pointer_target_available: false,
            },
            Task::none(),
        )
    }

    fn update(&mut self, message: Self::Message) -> Task<cosmic::Action<Self::Message>> {
        handle_message(self, message)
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
        let icon_name = panel_icon_name(self);
        let btn = self
            .core
            .applet
            .icon_button(icon_name)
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
                            // Keep popup grab enabled so text inputs (like access-password)
                            // reliably receive keyboard focus/events inside the applet popup.
                            popup_settings.grab = true;

                            popup_settings.positioner.anchor_rect = Rectangle {
                                x: (bounds.x - offset.x) as i32,
                                y: (bounds.y - offset.y) as i32,
                                width: bounds.width as i32,
                                height: bounds.height as i32,
                            };

                            popup_settings
                        },
                        Some(Box::new(popup_content)),
                    ))
                }
            });

        self.core
            .applet
            .applet_tooltip::<Message>(
                btn,
                "Dopple Render",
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
        if self.popup.is_some() && self.sharing_port.is_some() {
            cosmic::iced::time::every(Duration::from_millis(500))
                .map(|_| Message::RefreshPointerTargets)
        } else {
            Subscription::none()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::panel_icon_name;
    use crate::app::ui::AppModel;

    #[test]
    fn panel_icon_defaults_to_display_when_idle() {
        let model = AppModel::default();
        assert_eq!(panel_icon_name(&model), "display-symbolic");
    }

    #[test]
    fn panel_icon_uses_record_symbol_while_capturing() {
        let model = AppModel {
            capturing: true,
            ..AppModel::default()
        };
        assert_eq!(panel_icon_name(&model), "media-record-symbolic");
    }

    #[test]
    fn panel_icon_uses_shared_symbol_when_live() {
        let model = AppModel {
            sharing_port: Some(1234),
            ..AppModel::default()
        };
        assert_eq!(panel_icon_name(&model), "emblem-shared-symbolic");
    }
}
