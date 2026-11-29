use super::types::{PointerTargetMode, Rect, TrackedWindow, WindowGeometry};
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
    pub(super) outputs_snapshot: Arc<Mutex<Vec<Rect>>>,
    pub(super) screen_size: Arc<Mutex<(i32, i32)>>,
    pub(super) windows_snapshot: Arc<Mutex<HashMap<String, TrackedWindow>>>,
    pub(super) selected_window_ext_id: Arc<Mutex<Option<String>>>,
    pub(super) pointer_target_mode: Arc<Mutex<PointerTargetMode>>,
}

/// The layout rectangle a virtual absolute device spans: the bounding box of
/// every output, origin included, so outputs left of or above `(0, 0)` map too.
fn compute_screen_bounds<'a, I>(outputs: I) -> Option<Rect>
where
    I: Iterator<Item = &'a OutputData>,
{
    Rect::bounding_box(&outputs.map(Rect::from).collect::<Vec<_>>())
}

impl From<&OutputData> for Rect {
    fn from(output: &OutputData) -> Self {
        Rect::new(output.x, output.y, output.width, output.height)
    }
}

impl WatcherState {
    /// Publishes the output layout after an output moved or was resized.
    pub(super) fn update_screen_size(&self) {
        let layout = compute_screen_bounds(self.outputs.values());
        if let Ok(mut outputs) = self.outputs_snapshot.lock() {
            *outputs = self.outputs.values().map(Rect::from).collect();
        }
        if let Some(layout) = layout {
            if let Ok(mut sz) = self.screen_size.lock() {
                *sz = layout.size();
            }
            log::info!(
                "Updated global logical screen size: {}x{} at ({}, {})",
                layout.width,
                layout.height,
                layout.x,
                layout.y
            );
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
    use crate::app::window_watcher::Rect;

    fn output(x: i32, y: i32, width: i32, height: i32) -> OutputData {
        OutputData {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn compute_screen_bounds_returns_none_for_empty_outputs() {
        let outputs: Vec<OutputData> = vec![];
        assert_eq!(compute_screen_bounds(outputs.iter()), None);
    }

    #[test]
    fn compute_screen_bounds_handles_single_output_origin() {
        let outputs = [output(0, 0, 1920, 1080)];

        assert_eq!(
            compute_screen_bounds(outputs.iter()),
            Some(Rect::new(0, 0, 1920, 1080))
        );
    }

    #[test]
    fn compute_screen_bounds_uses_max_right_and_bottom_across_outputs() {
        let outputs = [
            output(0, 0, 1920, 1080),
            output(1920, 0, 1600, 900),
            output(400, 1080, 800, 600),
        ];

        assert_eq!(
            compute_screen_bounds(outputs.iter()),
            Some(Rect::new(0, 0, 3520, 1680))
        );
    }

    #[test]
    fn compute_screen_bounds_keeps_origin_for_outputs_at_negative_coordinates() {
        let outputs = [output(0, 0, 2752, 1152), output(-1920, 0, 1920, 1080)];

        assert_eq!(
            compute_screen_bounds(outputs.iter()),
            Some(Rect::new(-1920, 0, 4672, 1152))
        );
    }
}
