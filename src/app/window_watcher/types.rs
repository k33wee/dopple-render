use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

const WINDOW_MATCH_TOLERANCE_PX: i32 = 16;
const WINDOW_RESOLVE_ATTEMPTS: usize = 15;
const WINDOW_RESOLVE_INTERVAL_MS: u64 = 100;

#[derive(Debug, Clone, Copy, Default)]
pub struct WindowGeometry {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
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

#[derive(Clone)]
pub struct WatcherData {
    pub active_geometry: Arc<Mutex<Option<WindowGeometry>>>,
    pub screen_size: Arc<Mutex<(i32, i32)>>,
    pub windows: Arc<Mutex<HashMap<String, TrackedWindow>>>,
    pub selected_window_ext_id: Arc<Mutex<Option<String>>>,
}

impl WatcherData {
    pub fn clear_selected_window(&self) {
        if let Ok(mut selected) = self.selected_window_ext_id.lock() {
            *selected = None;
        }
    }

    pub fn resolve_and_track_selected_window(
        &self,
        width: i32,
        height: i32,
    ) -> Option<TrackedWindow> {
        for _ in 0..WINDOW_RESOLVE_ATTEMPTS {
            let windows = self
                .windows
                .lock()
                .ok()
                .map(|windows| windows.values().cloned().collect::<Vec<_>>())
                .unwrap_or_default();

            if let Some(window) = resolve_selected_window_bridge(&windows, width, height) {
                if let Ok(mut selected) = self.selected_window_ext_id.lock() {
                    *selected = Some(window.ext_id.clone());
                }
                if let Ok(mut active) = self.active_geometry.lock() {
                    *active = Some(window.geometry);
                }
                log::info!(
                    "Resolved selected portal window to watcher ext_id={} cosmic_id={:?} title={:?} app_id={:?} geom=({}, {}, {}x{})",
                    window.ext_id,
                    window.cosmic_id,
                    window.title,
                    window.app_id,
                    window.geometry.x,
                    window.geometry.y,
                    window.geometry.width,
                    window.geometry.height
                );
                return Some(window);
            }

            thread::sleep(Duration::from_millis(WINDOW_RESOLVE_INTERVAL_MS));
        }

        log::warn!(
            "Failed to resolve selected portal window to watcher window for size {}x{}",
            width,
            height
        );
        None
    }
}

fn resolve_selected_window_bridge(
    windows: &[TrackedWindow],
    target_width: i32,
    target_height: i32,
) -> Option<TrackedWindow> {
    let mut candidates = windows
        .iter()
        .filter(|window| {
            window.geometry.width > 0
                && window.geometry.height > 0
                && (window.geometry.width - target_width).abs() <= WINDOW_MATCH_TOLERANCE_PX
                && (window.geometry.height - target_height).abs() <= WINDOW_MATCH_TOLERANCE_PX
        })
        .cloned()
        .collect::<Vec<_>>();

    if candidates.is_empty() {
        return None;
    }

    candidates.sort_by_key(|window| window_match_score(window, target_width, target_height));
    let best = candidates.first().cloned()?;
    let best_score = window_match_score(&best, target_width, target_height);

    if candidates
        .iter()
        .skip(1)
        .any(|w| window_match_score(w, target_width, target_height) == best_score)
    {
        return None;
    }

    Some(best)
}

fn window_match_score(
    window: &TrackedWindow,
    target_width: i32,
    target_height: i32,
) -> (i32, i32, i32, i32) {
    let applet_penalty = if window.app_id == "io.github.k33wee.dopple_render" {
        1
    } else {
        0
    };
    let focus_penalty = if window.is_focused { 0 } else { 1 };
    let width_error = (window.geometry.width - target_width).abs();
    let height_error = (window.geometry.height - target_height).abs();
    (applet_penalty, focus_penalty, width_error, height_error)
}

#[cfg(test)]
mod tests {
    use super::{TrackedWindow, WindowGeometry, resolve_selected_window_bridge};

    fn tracked(
        ext_id: &str,
        app_id: &str,
        width: i32,
        height: i32,
        focused: bool,
    ) -> TrackedWindow {
        TrackedWindow {
            ext_id: ext_id.to_string(),
            cosmic_id: None,
            title: String::new(),
            app_id: app_id.to_string(),
            geometry: WindowGeometry {
                x: 0,
                y: 0,
                width,
                height,
            },
            is_focused: focused,
        }
    }

    #[test]
    fn resolver_prefers_non_applet_focused_match() {
        let windows = vec![
            tracked("applet", "io.github.k33wee.dopple_render", 800, 600, true),
            tracked("firefox", "firefox", 800, 600, true),
        ];

        let resolved = resolve_selected_window_bridge(&windows, 800, 600).expect("resolved");
        assert_eq!(resolved.ext_id, "firefox");
    }

    #[test]
    fn resolver_returns_none_for_ambiguous_equal_candidates() {
        let windows = vec![
            tracked("w1", "firefox", 800, 600, false),
            tracked("w2", "org.gnome.Nautilus", 800, 600, false),
        ];

        assert!(resolve_selected_window_bridge(&windows, 800, 600).is_none());
    }

    #[test]
    fn resolver_accepts_small_size_tolerance() {
        let windows = vec![tracked("w1", "firefox", 805, 594, true)];

        let resolved = resolve_selected_window_bridge(&windows, 800, 600).expect("resolved");
        assert_eq!(resolved.ext_id, "w1");
    }
}
