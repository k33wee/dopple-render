use super::types::{PointerTargetMode, TrackedWindow, WindowGeometry};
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
    pub(super) windows_snapshot: Arc<Mutex<HashMap<String, TrackedWindow>>>,
    pub(super) selected_window_ext_id: Arc<Mutex<Option<String>>>,
    pub(super) pointer_target_mode: Arc<Mutex<PointerTargetMode>>,
}

fn compute_screen_bounds<'a, I>(outputs: I) -> Option<(i32, i32)>
where
    I: Iterator<Item = &'a OutputData>,
{
    let mut max_x = 0;
    let mut max_y = 0;
    for output in outputs {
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
        Some((max_x, max_y))
    } else {
        None
    }
}

impl WatcherState {
    pub(super) fn update_screen_size(&self) {
        if let Some((max_x, max_y)) = compute_screen_bounds(self.outputs.values()) {
            let mut sz = self.screen_size.lock().unwrap();
            *sz = (max_x, max_y);
            log::info!("Updated global logical screen size: {}x{}", max_x, max_y);
        }
    }

    pub(super) fn sync_window_snapshot(&self, ext_id: &ObjectId, cosmic_id: Option<&ObjectId>) {
        let Some(window) = self.windows.get(ext_id) else {
            return;
        };

        let snapshot = TrackedWindow {
            ext_id: format!("{:?}", ext_id),
            cosmic_id: cosmic_id.map(|id| format!("{:?}", id)),
            title: window.title.clone(),
            app_id: window.app_id.clone(),
            geometry: WindowGeometry {
                x: window.x,
                y: window.y,
                width: window.width,
                height: window.height,
            },
            is_focused: window.is_focused,
        };

        if let Ok(mut windows_snapshot) = self.windows_snapshot.lock() {
            windows_snapshot.insert(format!("{:?}", ext_id), snapshot);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{OutputData, compute_screen_bounds};

    #[test]
    fn compute_screen_bounds_returns_none_for_empty_outputs() {
        let outputs: Vec<OutputData> = vec![];
        assert_eq!(compute_screen_bounds(outputs.iter()), None);
    }

    #[test]
    fn compute_screen_bounds_handles_single_output_origin() {
        let outputs = vec![OutputData {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        }];

        assert_eq!(compute_screen_bounds(outputs.iter()), Some((1920, 1080)));
    }

    #[test]
    fn compute_screen_bounds_uses_max_right_and_bottom_across_outputs() {
        let outputs = vec![
            OutputData {
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
            },
            OutputData {
                x: 1920,
                y: 0,
                width: 1600,
                height: 900,
            },
            OutputData {
                x: 400,
                y: 1080,
                width: 800,
                height: 600,
            },
        ];

        assert_eq!(compute_screen_bounds(outputs.iter()), Some((3520, 1680)));
    }
}
