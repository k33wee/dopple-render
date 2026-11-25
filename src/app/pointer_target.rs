//! Where remote pointer events are mapped: the whole shared source, or one window.

use std::fmt;

use crate::app::window_watcher::TrackedWindow;

const MAX_TITLE_CHARS: usize = 18;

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
    #[must_use]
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

fn compact_app_label(app_id: &str) -> &str {
    let raw = display_text(app_id, "app");
    raw.rsplit(['.', '-'])
        .next()
        .filter(|segment| !segment.is_empty())
        .unwrap_or(raw)
}

#[must_use]
pub fn window_target_label(window: &TrackedWindow) -> String {
    truncate_label(
        display_text(&window.title, display_text(&window.app_id, "Untitled")),
        MAX_TITLE_CHARS,
    )
}

#[must_use]
pub fn window_target_detail(window: &TrackedWindow) -> String {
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

#[cfg(test)]
mod tests {
    use super::{PointerTargetOption, window_target_detail, window_target_label};
    use crate::app::window_watcher::{TrackedWindow, WindowGeometry};

    #[test]
    fn shared_source_pointer_target_label_is_stable() {
        assert_eq!(
            PointerTargetOption::shared_source("detail".to_string()).to_string(),
            "Fullscreen / source"
        );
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
