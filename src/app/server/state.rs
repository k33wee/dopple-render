#[derive(Clone)]
pub struct AppState {
    pub _gst_port: u16,
    pub mouse_device: std::sync::Arc<tokio::sync::Mutex<uinput::Device>>,
    pub pen_device: std::sync::Arc<tokio::sync::Mutex<uinput::Device>>,
    pub width: f64,
    pub height: f64,
    pub is_window: bool,
    pub stream_position: Option<(i32, i32)>,
    pub active_geometry:
        std::sync::Arc<std::sync::Mutex<Option<crate::app::window_watcher::WindowGeometry>>>,
    pub screen_size: std::sync::Arc<std::sync::Mutex<(i32, i32)>>,
    pub scroll_remainder: std::sync::Arc<std::sync::Mutex<(f64, f64)>>,
    pub zoom_remainder: std::sync::Arc<std::sync::Mutex<f64>>,
}

#[derive(serde::Deserialize)]
pub struct InputEvent {
    pub event_type: String,
    pub x: f64,
    pub y: f64,
    pub pointer_type: Option<String>,
    pub pressure: Option<f64>,
    pub tilt_x: Option<f64>,
    pub tilt_y: Option<f64>,
    pub button: Option<u32>,
    pub state: Option<u32>,
    pub delta_x: Option<f64>,
    pub delta_y: Option<f64>,
    pub zoom_delta: Option<f64>,
}
