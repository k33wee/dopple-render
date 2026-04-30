use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, Copy, Default)]
pub struct WindowGeometry {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

pub struct WatcherData {
    pub active_geometry: Arc<Mutex<Option<WindowGeometry>>>,
    pub screen_size: Arc<Mutex<(i32, i32)>>,
}
