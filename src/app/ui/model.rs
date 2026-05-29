use crate::app::screencast::{
    GstRuntime, MAX_JPEG_QUALITY, MAX_STREAM_FPS, MIN_JPEG_QUALITY, MIN_STREAM_FPS, StreamSettings,
};
use crate::app::server::{ServerSecurityMode, TlsStatus};
use crate::app::window_watcher::{TrackedWindow, spawn_watcher};
use cosmic::iced::window::Id;
use std::fmt;
use std::sync::{Arc, atomic::AtomicBool};

pub const DEFAULT_SHARE_PORT: u16 = 4242;
const MAX_POINTER_TARGET_TITLE_CHARS: usize = 18;
const MAX_STREAM_SETTING_INPUT_CHARS: usize = 3;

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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PointerTargetId {
    SharedSource,
    Window(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PointerTargetOption {
    pub id: PointerTargetId,
    pub label: String,
    pub detail: String,
}

impl PointerTargetOption {
    pub fn shared_source(detail: String) -> Self {
        Self {
            id: PointerTargetId::SharedSource,
            label: "Fullscreen / source".to_string(),
            detail,
        }
    }
}

impl fmt::Display for PointerTargetOption {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.label)
    }
}

fn display_text<'a>(value: &'a str, fallback: &'a str) -> &'a str {
    if value.trim().is_empty() {
        fallback
    } else {
        value
    }
}

fn truncate_label(value: &str, max_chars: usize) -> String {
    let trimmed = value.trim();
    if trimmed.chars().count() <= max_chars {
        return trimmed.to_string();
    }

    let keep = max_chars.saturating_sub(1);
    format!("{}…", trimmed.chars().take(keep).collect::<String>())
}

fn compact_app_label(app_id: &str) -> String {
    let raw = display_text(app_id, "app");
    raw.rsplit(['.', '-'])
        .next()
        .filter(|segment| !segment.is_empty())
        .unwrap_or(raw)
        .to_string()
}

fn window_target_label(window: &TrackedWindow) -> String {
    truncate_label(
        display_text(&window.title, display_text(&window.app_id, "Untitled")),
        MAX_POINTER_TARGET_TITLE_CHARS,
    )
}

fn window_target_detail(window: &TrackedWindow) -> String {
    let focused_suffix = if window.is_focused {
        " • Focused"
    } else {
        ""
    };
    format!(
        "{} — {} • {}x{}{}",
        display_text(&window.title, "Untitled"),
        compact_app_label(&window.app_id),
        window.geometry.width,
        window.geometry.height,
        focused_suffix,
    )
}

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
    pub(super) share_port_input: String,
    pub(super) gst_runtime: Option<GstRuntime>,
    pub(super) stream_settings: StreamSettings,
    pub(super) stream_fps_input: String,
    pub(super) stream_quality_input: String,
    pub(super) applying_stream_settings: bool,
    pub(super) pointer_target_options: Vec<PointerTargetOption>,
    pub(super) pointer_target_selection: Option<PointerTargetId>,
    pub(super) shared_source_pointer_target_available: bool,
}

impl Default for AppModel {
    fn default() -> Self {
        let stream_settings = StreamSettings::default();
        Self {
            core: Default::default(),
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
        }
    }
}

impl AppModel {
    fn sanitize_numeric_input(value: &str, max_chars: usize) -> String {
        value
            .chars()
            .filter(|ch| ch.is_ascii_digit())
            .take(max_chars)
            .collect()
    }

    pub(super) fn sanitize_share_port_input(value: &str) -> String {
        Self::sanitize_numeric_input(value, 5)
    }

    pub(super) fn sanitize_stream_fps_input(value: &str) -> String {
        Self::sanitize_numeric_input(value, MAX_STREAM_SETTING_INPUT_CHARS)
    }

    pub(super) fn sanitize_stream_quality_input(value: &str) -> String {
        Self::sanitize_numeric_input(value, MAX_STREAM_SETTING_INPUT_CHARS)
    }

    pub(super) fn requested_share_port(&self) -> Result<u16, String> {
        let trimmed = self.share_port_input.trim();
        if trimmed.is_empty() {
            return Err("Share port is required.".to_string());
        }

        let port = trimmed
            .parse::<u16>()
            .map_err(|_| "Share port must be a number between 1 and 65535.".to_string())?;

        if port == 0 {
            return Err("Share port must be between 1 and 65535.".to_string());
        }

        Ok(port)
    }

    pub(super) fn requested_stream_settings_from_inputs(&self) -> Result<StreamSettings, String> {
        let fps_text = self.stream_fps_input.trim();
        if fps_text.is_empty() {
            return Err(format!(
                "FPS is required and must be between {} and {}.",
                MIN_STREAM_FPS, MAX_STREAM_FPS
            ));
        }

        let fps = fps_text.parse::<u16>().map_err(|_| {
            format!(
                "FPS must be a number between {} and {}.",
                MIN_STREAM_FPS, MAX_STREAM_FPS
            )
        })?;

        let quality_text = self.stream_quality_input.trim();
        if quality_text.is_empty() {
            return Err(format!(
                "JPEG quality is required and must be between {} and {}.",
                MIN_JPEG_QUALITY, MAX_JPEG_QUALITY
            ));
        }

        let quality = quality_text.parse::<u16>().map_err(|_| {
            format!(
                "JPEG quality must be a number between {} and {}.",
                MIN_JPEG_QUALITY, MAX_JPEG_QUALITY
            )
        })?;

        if !((MIN_JPEG_QUALITY as u16)..=(MAX_JPEG_QUALITY as u16)).contains(&quality) {
            return Err(format!(
                "JPEG quality must be between {} and {}.",
                MIN_JPEG_QUALITY, MAX_JPEG_QUALITY
            ));
        }

        StreamSettings::new(fps, quality as u8)
    }

    pub(super) fn sync_stream_settings_inputs(&mut self) {
        self.stream_fps_input = self.stream_settings.max_fps.to_string();
        self.stream_quality_input = self.stream_settings.jpeg_quality.to_string();
    }

    pub(super) fn refresh_pointer_target_options(&mut self) {
        if self.sharing_port.is_none() {
            self.pointer_target_options.clear();
            self.pointer_target_selection = None;
            return;
        }

        let watcher = spawn_watcher();
        let mut options = Vec::new();
        let shared_source_detail = if self.shared_source_pointer_target_available {
            "Uses the shared source geometry for fullscreen or display-level mapping."
        } else {
            "Uses fullscreen-style desktop mapping when no shared-source geometry is available."
        };
        options.push(PointerTargetOption::shared_source(
            shared_source_detail.to_string(),
        ));

        options.extend(
            watcher
                .current_windows()
                .into_iter()
                .map(|window| PointerTargetOption {
                    id: PointerTargetId::Window(window.ext_id.clone()),
                    label: window_target_label(&window),
                    detail: window_target_detail(&window),
                }),
        );

        self.pointer_target_options = options;

        self.pointer_target_selection = match watcher.pointer_target_mode() {
            crate::app::window_watcher::PointerTargetMode::SharedSource => {
                Some(PointerTargetId::SharedSource)
            }
            crate::app::window_watcher::PointerTargetMode::Window => {
                watcher.selected_window().map(PointerTargetId::Window)
            }
            crate::app::window_watcher::PointerTargetMode::AwaitingSelection => None,
        };

        if let Some(selected) = self.pointer_target_selection.as_ref()
            && !self
                .pointer_target_options
                .iter()
                .any(|option| &option.id == selected)
        {
            self.pointer_target_selection = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        AppModel, DEFAULT_SHARE_PORT, InteractionTuningProfile, PointerTargetOption,
        window_target_detail, window_target_label,
    };
    use crate::app::screencast::{
        DEFAULT_JPEG_QUALITY, DEFAULT_STREAM_FPS, MAX_JPEG_QUALITY, MAX_STREAM_FPS, StreamSettings,
    };
    use crate::app::window_watcher::{TrackedWindow, WindowGeometry};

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

    #[test]
    fn shared_source_pointer_target_label_is_stable() {
        assert_eq!(
            PointerTargetOption::shared_source("detail".to_string()).to_string(),
            "Fullscreen / source"
        );
    }

    #[test]
    fn share_port_input_sanitizes_to_digits_only() {
        assert_eq!(AppModel::sanitize_share_port_input("42a80x"), "4280");
        assert_eq!(AppModel::sanitize_share_port_input("1234567"), "12345");
    }

    #[test]
    fn stream_setting_inputs_sanitize_to_digits_only() {
        assert_eq!(AppModel::sanitize_stream_fps_input("6o0fps"), "60");
        assert_eq!(AppModel::sanitize_stream_quality_input("9!5%"), "95");
        assert_eq!(AppModel::sanitize_stream_quality_input("12345"), "123");
    }

    #[test]
    fn requested_share_port_validates_expected_range() {
        let mut model = AppModel::default();
        model.share_port_input = DEFAULT_SHARE_PORT.to_string();
        assert_eq!(
            model.requested_share_port().expect("default port"),
            DEFAULT_SHARE_PORT
        );

        model.share_port_input = "0".to_string();
        assert!(model.requested_share_port().is_err());

        model.share_port_input = "70000".to_string();
        assert!(model.requested_share_port().is_err());
    }

    #[test]
    fn requested_stream_settings_validate_expected_ranges() {
        let mut model = AppModel::default();
        model.stream_fps_input = DEFAULT_STREAM_FPS.to_string();
        model.stream_quality_input = DEFAULT_JPEG_QUALITY.to_string();
        assert_eq!(
            model
                .requested_stream_settings_from_inputs()
                .expect("default stream settings"),
            StreamSettings::default()
        );

        model.stream_fps_input = "0".to_string();
        assert!(model.requested_stream_settings_from_inputs().is_err());

        model.stream_fps_input = (MAX_STREAM_FPS + 1).to_string();
        assert!(model.requested_stream_settings_from_inputs().is_err());

        model.stream_fps_input = DEFAULT_STREAM_FPS.to_string();
        model.stream_quality_input = "0".to_string();
        assert!(model.requested_stream_settings_from_inputs().is_err());

        model.stream_quality_input = (MAX_JPEG_QUALITY as u16 + 1).to_string();
        assert!(model.requested_stream_settings_from_inputs().is_err());
    }

    #[test]
    fn pointer_target_label_truncates_long_titles() {
        let window = TrackedWindow {
            ext_id: "firefox".to_string(),
            cosmic_id: None,
            title: "Bloodborne Is Literally Built Different - YouTube".to_string(),
            app_id: "org.mozilla.firefox".to_string(),
            geometry: WindowGeometry {
                x: 0,
                y: 0,
                width: 1280,
                height: 720,
            },
            is_focused: true,
        };

        let label = window_target_label(&window);
        let detail = window_target_detail(&window);

        assert!(!label.contains("1280x720"));
        assert!(label.contains('…'));
        assert!(detail.contains("1280x720"));
        assert!(detail.contains("firefox"));
    }
}
