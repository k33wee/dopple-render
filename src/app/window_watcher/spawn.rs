use super::state::WatcherState;
use super::types::WatcherData;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::thread;
use wayland_client::Connection;

pub fn spawn_watcher() -> WatcherData {
    let active_geometry = Arc::new(Mutex::new(None));
    let screen_size = Arc::new(Mutex::new((1920, 1080)));

    let active_geometry_clone = active_geometry.clone();
    let screen_size_clone = screen_size.clone();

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
            screen_size: screen_size_clone,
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
        screen_size,
    }
}
