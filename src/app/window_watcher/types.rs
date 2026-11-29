use std::collections::HashMap;
use std::sync::{Arc, Mutex};

const APPLET_APP_ID: &str = "io.github.k33wee.dopple_render";

/// A rectangle in compositor logical pixels.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub const fn origin(self) -> (i32, i32) {
        (self.x, self.y)
    }

    pub const fn right(self) -> i32 {
        self.x.saturating_add(self.width)
    }

    pub const fn bottom(self) -> i32 {
        self.y.saturating_add(self.height)
    }

    pub const fn size(self) -> (i32, i32) {
        (self.width, self.height)
    }

    /// Smallest rectangle covering every non-empty `rects`, or `None` if there is none.
    #[must_use]
    pub fn bounding_box(rects: &[Self]) -> Option<Self> {
        rects
            .iter()
            .filter(|rect| rect.width > 0 && rect.height > 0)
            .copied()
            .reduce(|a, b| {
                let x = a.x.min(b.x);
                let y = a.y.min(b.y);
                Self::new(
                    x,
                    y,
                    a.right().max(b.right()) - x,
                    a.bottom().max(b.bottom()) - y,
                )
            })
    }
}

/// Where a window sits in the compositor layout.
pub type WindowGeometry = Rect;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PointerTargetMode {
    #[default]
    AwaitingSelection,
    SharedSource,
    Window,
}

#[derive(Debug, Clone, Default)]
pub struct TrackedWindow {
    pub ext_id: String,
    pub cosmic_id: Option<String>,
    pub title: String,
    pub app_id: String,
    pub geometry: WindowGeometry,
    pub is_focused: bool,
}

impl TrackedWindow {
    pub fn has_geometry(&self) -> bool {
        self.geometry.width > 0 && self.geometry.height > 0
    }
}

#[derive(Clone)]
pub struct WatcherData {
    pub active_geometry: Arc<Mutex<Option<WindowGeometry>>>,
    /// Logical rectangle of every output, as last reported by the compositor.
    pub outputs: Arc<Mutex<Vec<Rect>>>,
    pub screen_size: Arc<Mutex<(i32, i32)>>,
    pub windows: Arc<Mutex<HashMap<String, TrackedWindow>>>,
    pub selected_window_ext_id: Arc<Mutex<Option<String>>>,
    pub pointer_target_mode: Arc<Mutex<PointerTargetMode>>,
}

impl WatcherData {
    pub fn clear_selected_window(&self) {
        if let Ok(mut selected) = self.selected_window_ext_id.lock() {
            *selected = None;
        }
        if let Ok(mut active) = self.active_geometry.lock() {
            *active = None;
        }
        if let Ok(mut mode) = self.pointer_target_mode.lock() {
            *mode = PointerTargetMode::AwaitingSelection;
        }
    }

    pub fn select_shared_source(&self) {
        if let Ok(mut selected) = self.selected_window_ext_id.lock() {
            *selected = None;
        }
        if let Ok(mut active) = self.active_geometry.lock() {
            *active = None;
        }
        if let Ok(mut mode) = self.pointer_target_mode.lock() {
            *mode = PointerTargetMode::SharedSource;
        }
    }

    pub fn select_window(&self, ext_id: &str) -> bool {
        let window = self
            .windows
            .lock()
            .ok()
            .and_then(|windows| windows.get(ext_id).cloned());

        let Some(window) = window else {
            return false;
        };

        if let Ok(mut selected) = self.selected_window_ext_id.lock() {
            *selected = Some(ext_id.to_string());
        }
        if let Ok(mut mode) = self.pointer_target_mode.lock() {
            *mode = PointerTargetMode::Window;
        }

        if let Ok(mut active) = self.active_geometry.lock() {
            *active = window.has_geometry().then_some(window.geometry);
        }

        log::info!(
            "Selected manual pointer target: ext_id={} cosmic_id={:?} title={:?} app_id={:?} geom=({}, {}, {}x{})",
            window.ext_id,
            window.cosmic_id,
            window.title,
            window.app_id,
            window.geometry.x,
            window.geometry.y,
            window.geometry.width,
            window.geometry.height
        );

        true
    }

    pub fn selected_window(&self) -> Option<String> {
        self.selected_window_ext_id
            .lock()
            .ok()
            .and_then(|selected| selected.clone())
    }

    pub fn pointer_target_mode(&self) -> PointerTargetMode {
        self.pointer_target_mode
            .lock()
            .map(|mode| *mode)
            .unwrap_or(PointerTargetMode::AwaitingSelection)
    }

    pub fn current_windows(&self) -> Vec<TrackedWindow> {
        let mut windows = self
            .windows
            .lock()
            .ok()
            .map(|windows| windows.values().cloned().collect::<Vec<_>>())
            .unwrap_or_default();

        windows.retain(|window| window.app_id != APPLET_APP_ID);
        windows.sort_by_key(window_sort_key);
        windows
    }
}

fn window_sort_key(window: &TrackedWindow) -> (u8, u8, String, String, String) {
    (
        if window.is_focused { 0 } else { 1 },
        if window.has_geometry() { 0 } else { 1 },
        window.title.to_lowercase(),
        window.app_id.to_lowercase(),
        window.ext_id.clone(),
    )
}

#[cfg(test)]
mod tests {
    use super::{PointerTargetMode, Rect, TrackedWindow, WatcherData, WindowGeometry};
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};

    // Each field is set independently by the tests; a struct would only add a layer.
    #[allow(clippy::too_many_arguments)]
    fn tracked(
        ext_id: &str,
        title: &str,
        app_id: &str,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        focused: bool,
    ) -> TrackedWindow {
        TrackedWindow {
            ext_id: ext_id.to_string(),
            cosmic_id: None,
            title: title.to_string(),
            app_id: app_id.to_string(),
            geometry: WindowGeometry {
                x,
                y,
                width,
                height,
            },
            is_focused: focused,
        }
    }

    fn watcher_with_windows(windows: Vec<TrackedWindow>) -> WatcherData {
        let snapshot = windows
            .into_iter()
            .map(|window| (window.ext_id.clone(), window))
            .collect::<HashMap<_, _>>();

        WatcherData {
            active_geometry: Arc::new(Mutex::new(None)),
            screen_size: Arc::new(Mutex::new((2560, 1440))),
            windows: Arc::new(Mutex::new(snapshot)),
            selected_window_ext_id: Arc::new(Mutex::new(None)),
            pointer_target_mode: Arc::new(Mutex::new(PointerTargetMode::AwaitingSelection)),
            outputs: Arc::new(Mutex::new(Vec::new())),
        }
    }

    fn outputs(rects: &[(i32, i32, i32, i32)]) -> Vec<Rect> {
        rects
            .iter()
            .map(|&(x, y, width, height)| Rect::new(x, y, width, height))
            .collect()
    }

    #[test]
    fn bounding_box_returns_none_without_outputs() {
        assert_eq!(Rect::bounding_box(&[]), None);
        assert_eq!(
            Rect::bounding_box(&[Rect::new(0, 0, 0, 0), Rect::new(0, 0, 1920, 0)]),
            None
        );
    }

    #[test]
    fn bounding_box_covers_single_output() {
        let outputs = outputs(&[(0, 0, 2752, 1152)]);
        assert_eq!(
            Rect::bounding_box(&outputs),
            Some(Rect::new(0, 0, 2752, 1152))
        );
    }

    #[test]
    fn bounding_box_includes_outputs_left_and_above_the_origin() {
        let outputs = outputs(&[(0, 0, 2752, 1152), (-1920, -200, 1920, 1080)]);
        let layout = Rect::bounding_box(&outputs).expect("layout");

        assert_eq!(layout, Rect::new(-1920, -200, 4672, 1352));
        assert_eq!((layout.right(), layout.bottom()), (2752, 1152));
    }

    #[test]
    fn current_windows_filters_applet_and_sorts_focused_first() {
        let watcher = watcher_with_windows(vec![
            tracked(
                "applet",
                "Dopple Render",
                "io.github.k33wee.dopple_render",
                0,
                0,
                600,
                400,
                true,
            ),
            tracked(
                "term",
                "Terminal",
                "org.wezfurlong.wezterm",
                50,
                60,
                900,
                700,
                false,
            ),
            tracked("firefox", "Firefox", "firefox", 10, 20, 1200, 900, true),
        ]);

        let windows = watcher.current_windows();
        assert_eq!(windows.len(), 2);
        assert_eq!(windows[0].ext_id, "firefox");
        assert_eq!(windows[1].ext_id, "term");
    }

    #[test]
    fn select_window_updates_selected_id_and_active_geometry() {
        let watcher = watcher_with_windows(vec![tracked(
            "firefox", "Firefox", "firefox", 100, 200, 1280, 720, true,
        )]);

        assert!(watcher.select_window("firefox"));
        assert_eq!(watcher.selected_window().as_deref(), Some("firefox"));
        assert_eq!(watcher.pointer_target_mode(), PointerTargetMode::Window);
        assert_eq!(
            *watcher
                .active_geometry
                .lock()
                .expect("active geometry lock"),
            Some(WindowGeometry {
                x: 100,
                y: 200,
                width: 1280,
                height: 720,
            })
        );
    }

    #[test]
    fn clear_selected_window_resets_selection_and_geometry() {
        let watcher = watcher_with_windows(vec![tracked(
            "firefox", "Firefox", "firefox", 100, 200, 1280, 720, true,
        )]);

        assert!(watcher.select_window("firefox"));
        watcher.clear_selected_window();

        assert_eq!(watcher.selected_window(), None);
        assert_eq!(
            watcher.pointer_target_mode(),
            PointerTargetMode::AwaitingSelection
        );
        assert_eq!(
            *watcher
                .active_geometry
                .lock()
                .expect("active geometry lock"),
            None
        );
    }

    #[test]
    fn select_shared_source_sets_explicit_shared_source_mode() {
        let watcher = watcher_with_windows(vec![tracked(
            "firefox", "Firefox", "firefox", 100, 200, 1280, 720, true,
        )]);

        watcher.select_shared_source();

        assert_eq!(watcher.selected_window(), None);
        assert_eq!(
            watcher.pointer_target_mode(),
            PointerTargetMode::SharedSource
        );
        assert_eq!(
            *watcher
                .active_geometry
                .lock()
                .expect("active geometry lock"),
            None
        );
    }
}
