use super::state::WatcherState;
use super::types::{PointerTargetMode, Rect, WatcherData};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use wayland_client::Connection;

static WATCHER_DATA: OnceLock<WatcherData> = OnceLock::new();

pub fn spawn_watcher() -> WatcherData {
    WATCHER_DATA
        .get_or_init(|| {
            let active_geometry = Arc::new(Mutex::new(None));
            let outputs: Arc<Mutex<Vec<Rect>>> = Arc::new(Mutex::new(Vec::new()));
            let screen_size = Arc::new(Mutex::new((1920, 1080)));
            let windows = Arc::new(Mutex::new(HashMap::new()));
            let selected_window_ext_id = Arc::new(Mutex::new(None));
            let pointer_target_mode = Arc::new(Mutex::new(PointerTargetMode::AwaitingSelection));

            let active_geometry_clone = active_geometry.clone();
            let outputs_clone = outputs.clone();
            let screen_size_clone = screen_size.clone();
            let windows_clone = windows.clone();
            let selected_window_ext_id_clone = selected_window_ext_id.clone();
            let pointer_target_mode_clone = pointer_target_mode.clone();

            thread::spawn(move || {
                let conn = match Connection::connect_to_env() {
                    Ok(conn) => conn,
                    Err(e) => {
                        log::error!("Failed to connect to wayland: {}", e);
                        return;
                    }
                };

                let mut event_queue = conn.new_event_queue();
                let qh = event_queue.handle();

                let display = conn.display();
                let _registry = display.get_registry(&qh, ());

                let mut state = WatcherState {
                    windows: HashMap::new(),
                    cosmic_to_ext: HashMap::new(),
                    cosmic_info: None,
                    xdg_output_manager: None,
                    wl_outputs: Vec::new(),
                    outputs: HashMap::new(),
                    active_geometry: active_geometry_clone,
                    outputs_snapshot: outputs_clone,
                    screen_size: screen_size_clone,
                    windows_snapshot: windows_clone,
                    selected_window_ext_id: selected_window_ext_id_clone,
                    pointer_target_mode: pointer_target_mode_clone,
                };

                loop {
                    if let Err(e) = event_queue.blocking_dispatch(&mut state) {
                        log::error!("Wayland dispatch error: {}", e);
                        break;
                    }
                }
            });

            WatcherData {
                active_geometry,
                outputs,
                screen_size,
                windows,
                selected_window_ext_id,
                pointer_target_mode,
            }
        })
        .clone()
}
