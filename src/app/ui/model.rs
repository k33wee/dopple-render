use crate::app::server::{ServerSecurityMode, TlsStatus};
use cosmic::iced::window::Id;
use std::sync::{Arc, atomic::AtomicBool};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum InteractionTuningProfile {
    Precision,
    #[default]
    Balanced,
    Fast,
}

impl InteractionTuningProfile {
    pub const ALL: [InteractionTuningProfile; 3] = [
        InteractionTuningProfile::Precision,
        InteractionTuningProfile::Balanced,
        InteractionTuningProfile::Fast,
    ];

    pub fn label(self) -> &'static str {
        match self {
            InteractionTuningProfile::Precision => "Precision",
            InteractionTuningProfile::Balanced => "Balanced",
            InteractionTuningProfile::Fast => "Fast",
        }
    }

    pub fn query_string(self) -> &'static str {
        match self {
            // Slower + tighter gesture thresholds for deliberate control.
            InteractionTuningProfile::Precision => {
                "tap_ms=220&tap_move=9&double_tap_ms=260&double_tap_move=18&long_press_ms=420&drag_px=11&drag_px_touch=5&drag_px_pen=3&pan_scale=1.25&pinch_scale=0.85&pinch_activation_px=10&touch_pan_mode=two_finger"
            }
            // Default mixed profile for iPad Pencil + touch.
            InteractionTuningProfile::Balanced => {
                "tap_ms=250&tap_move=12&double_tap_ms=300&double_tap_move=24&long_press_ms=450&drag_px=14&drag_px_touch=6&drag_px_pen=4&pan_scale=1.7&pinch_scale=1.0&pinch_activation_px=12&touch_pan_mode=two_finger"
            }
            // Quicker interactions + higher pan sensitivity.
            InteractionTuningProfile::Fast => {
                "tap_ms=300&tap_move=16&double_tap_ms=360&double_tap_move=32&long_press_ms=520&drag_px=18&drag_px_touch=8&drag_px_pen=5&pan_scale=2.15&pinch_scale=1.2&pinch_activation_px=14&touch_pan_mode=two_finger"
            }
        }
    }
}

#[derive(Default)]
pub struct AppModel {
    pub(super) core: cosmic::Core,
    pub(super) popup: Option<Id>,
    pub(super) capturing: bool,
    pub(super) error: Option<String>,
    pub(super) status: Option<String>,
    pub(super) sharing_pid: Option<u32>,
    pub(super) sharing_port: Option<u16>,
    pub(super) api_port: Option<u16>,
    pub(super) restore_token: Option<String>,
    pub(super) share_url: Option<String>,
    pub(super) qr_data: Option<cosmic::widget::qr_code::Data>,
    pub(super) session_details: Option<String>,
    pub(super) axum_shutdown_tx: Option<std::sync::mpsc::Sender<()>>,
    pub(super) axum_thread: Option<std::thread::JoinHandle<()>>,
    pub(super) tuning_profile: InteractionTuningProfile,
    pub(super) server_security_mode: ServerSecurityMode,
    pub(super) tls_status: Option<TlsStatus>,
    pub(super) pointer_enabled: bool,
    pub(super) pointer_enabled_shared: Option<Arc<AtomicBool>>,
    pub(super) viewer_url_expanded: bool,
    pub(super) session_info_expanded: bool,
    pub(super) require_password: bool,
    pub(super) password_input: String,
}

#[cfg(test)]
mod tests {
    use super::InteractionTuningProfile;

    #[test]
    fn profile_labels_are_stable() {
        assert_eq!(InteractionTuningProfile::Precision.label(), "Precision");
        assert_eq!(InteractionTuningProfile::Balanced.label(), "Balanced");
        assert_eq!(InteractionTuningProfile::Fast.label(), "Fast");
    }

    #[test]
    fn profile_all_contains_expected_order() {
        assert_eq!(
            InteractionTuningProfile::ALL,
            [
                InteractionTuningProfile::Precision,
                InteractionTuningProfile::Balanced,
                InteractionTuningProfile::Fast,
            ]
        );
    }

    #[test]
    fn profile_query_strings_contain_required_parameters() {
        for profile in InteractionTuningProfile::ALL {
            let qs = profile.query_string();
            assert!(qs.contains("tap_ms="));
            assert!(qs.contains("tap_move="));
            assert!(qs.contains("double_tap_ms="));
            assert!(qs.contains("double_tap_move="));
            assert!(qs.contains("long_press_ms="));
            assert!(qs.contains("drag_px="));
            assert!(qs.contains("drag_px_touch="));
            assert!(qs.contains("drag_px_pen="));
            assert!(qs.contains("pan_scale="));
            assert!(qs.contains("pinch_scale="));
            assert!(qs.contains("pinch_activation_px="));
            assert!(qs.contains("touch_pan_mode=two_finger"));
        }
    }

    #[test]
    fn profile_query_strings_are_distinct() {
        let p = InteractionTuningProfile::Precision.query_string();
        let b = InteractionTuningProfile::Balanced.query_string();
        let f = InteractionTuningProfile::Fast.query_string();
        assert_ne!(p, b);
        assert_ne!(b, f);
        assert_ne!(p, f);
    }
}
