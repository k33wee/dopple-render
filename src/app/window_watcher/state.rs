use super::types::WindowGeometry;
use cosmic_protocols::toplevel_info::v1::client::zcosmic_toplevel_info_v1;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use wayland_client::backend::ObjectId;
use wayland_client::protocol::wl_output::WlOutput;
use wayland_protocols::xdg::xdg_output::zv1::client::zxdg_output_manager_v1;

#[derive(Debug, Clone, Default)]
pub(super) struct WindowData {
    pub(super) title: String,
    pub(super) app_id: String,
    pub(super) x: i32,
    pub(super) y: i32,
    pub(super) width: i32,
    pub(super) height: i32,
    pub(super) is_focused: bool,
}

#[derive(Debug, Clone, Default)]
pub(super) struct OutputData {
    pub(super) x: i32,
    pub(super) y: i32,
    pub(super) width: i32,
    pub(super) height: i32,
}

pub(super) struct WatcherState {
    pub(super) windows: HashMap<ObjectId, WindowData>,
    pub(super) cosmic_to_ext: HashMap<ObjectId, ObjectId>,
    pub(super) cosmic_info: Option<zcosmic_toplevel_info_v1::ZcosmicToplevelInfoV1>,
    pub(super) xdg_output_manager: Option<zxdg_output_manager_v1::ZxdgOutputManagerV1>,
    pub(super) wl_outputs: Vec<WlOutput>,
    pub(super) outputs: HashMap<ObjectId, OutputData>,
    pub(super) active_geometry: Arc<Mutex<Option<WindowGeometry>>>,
    pub(super) screen_size: Arc<Mutex<(i32, i32)>>,
}

impl WatcherState {
    pub(super) fn update_screen_size(&self) {
        let mut max_x = 0;
        let mut max_y = 0;
        for output in self.outputs.values() {
            let right = output.x + output.width;
            let bottom = output.y + output.height;
            if right > max_x {
                max_x = right;
            }
            if bottom > max_y {
                max_y = bottom;
            }
        }

        if max_x > 0 && max_y > 0 {
            let mut sz = self.screen_size.lock().unwrap();
            *sz = (max_x, max_y);
            log::info!("Updated global logical screen size: {}x{}", max_x, max_y);
        }
    }
}
