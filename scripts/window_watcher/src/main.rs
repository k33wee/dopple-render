use cosmic_protocols::toplevel_info::v1::client::{
    zcosmic_toplevel_handle_v1, zcosmic_toplevel_info_v1,
};
use wayland_protocols::ext::foreign_toplevel_list::v1::client::{
    ext_foreign_toplevel_handle_v1, ext_foreign_toplevel_list_v1,
};
use std::collections::HashMap;
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, protocol::wl_registry};

#[derive(Debug, Clone, Default)]
struct WindowData {
    title: String,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    is_focused: bool,
}

struct AppState {
    windows: HashMap<wayland_client::backend::ObjectId, WindowData>,
    cosmic_to_ext: HashMap<wayland_client::backend::ObjectId, wayland_client::backend::ObjectId>,
    // Store the cosmic info manager to upgrade foreign handles to cosmic handles
    cosmic_info: Option<zcosmic_toplevel_info_v1::ZcosmicToplevelInfoV1>,
}

impl Dispatch<ext_foreign_toplevel_list_v1::ExtForeignToplevelListV1, ()> for AppState {
    fn event(
        state: &mut Self,
        _proxy: &ext_foreign_toplevel_list_v1::ExtForeignToplevelListV1,
        event: ext_foreign_toplevel_list_v1::Event,
        _data: &(),
        _conn: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let ext_foreign_toplevel_list_v1::Event::Toplevel { toplevel } = event {
            eprintln!("(debug) ext_foreign_toplevel_list saw a new toplevel!");
            state.windows.entry(toplevel.id()).or_default();

            // Upgrade it to a cosmic toplevel immediately to get geometry
            if let Some(cosmic_info) = &state.cosmic_info {
                let cosmic_handle = cosmic_info.get_cosmic_toplevel(&toplevel, qh, ());
                state.cosmic_to_ext.insert(cosmic_handle.id(), toplevel.id());
            }
        }
    }

    wayland_client::event_created_child!(AppState, ext_foreign_toplevel_list_v1::ExtForeignToplevelListV1, [
        0 => (ext_foreign_toplevel_handle_v1::ExtForeignToplevelHandleV1, ())
    ]);
}

impl Dispatch<ext_foreign_toplevel_handle_v1::ExtForeignToplevelHandleV1, ()> for AppState {
    fn event(
        state: &mut Self,
        proxy: &ext_foreign_toplevel_handle_v1::ExtForeignToplevelHandleV1,
        event: ext_foreign_toplevel_handle_v1::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
        let id = proxy.id();
        let window = state.windows.entry(id.clone()).or_default();

        match event {
            ext_foreign_toplevel_handle_v1::Event::Title { title } => {
                window.title = title;
            }
            ext_foreign_toplevel_handle_v1::Event::AppId { app_id: _ } => {
                // Not strictly needed, but handy to know where it is
            }
            ext_foreign_toplevel_handle_v1::Event::Closed => {
                state.windows.remove(&id);
                // Also clean up the mapping
                state.cosmic_to_ext.retain(|_, v| *v != id);
            }
            _ => {}
        }
    }
}

// Dispatcher for individual windows (Cosmic Handle - gives geometry and state)
impl Dispatch<zcosmic_toplevel_handle_v1::ZcosmicToplevelHandleV1, ()> for AppState {
    fn event(
        state: &mut Self,
        handle: &zcosmic_toplevel_handle_v1::ZcosmicToplevelHandleV1,
        event: zcosmic_toplevel_handle_v1::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
        let cosmic_id = handle.id();
        
        // Find the matching ext_foreign_toplevel_handle ID
        if let Some(ext_id) = state.cosmic_to_ext.get(&cosmic_id).cloned() {
            let window = state.windows.entry(ext_id).or_default();

            match event {
                zcosmic_toplevel_handle_v1::Event::Geometry { x, y, width, height, .. } => {
                    window.x = x;
                    window.y = y;
                    window.width = width;
                    window.height = height;

                    if window.is_focused {
                        println!(
                            "FOCUSED [{}] Geometry update: {}x{} at ({}, {})",
                            window.title, width, height, x, y
                        );
                    }
                }
                zcosmic_toplevel_handle_v1::Event::State { state: states } => {
                    // States array contains little-endian u32s.
                    // State 2 is 'activated' (focused)
                    let mut focused = false;
                    for chunk in states.chunks_exact(4) {
                        if let Ok(bytes) = chunk.try_into() {
                            let state_val = u32::from_ne_bytes(bytes);
                            if state_val == 2 { // 2 = activated
                                focused = true;
                                break;
                            }
                        }
                    }

                    let changed = focused != window.is_focused;
                    window.is_focused = focused;
                    
                    if changed && window.is_focused {
                        println!(
                            "FOCUS GAINED: {} | Geometry: {}x{} at ({}, {})",
                            window.title, window.width, window.height, window.x, window.y
                        );
                    }
                }
                _ => {}
            }
        }
    }
}

// Dispatcher for the global Toplevel Manager
impl Dispatch<zcosmic_toplevel_info_v1::ZcosmicToplevelInfoV1, ()> for AppState {
    fn event(
        _state: &mut Self,
        _proxy: &zcosmic_toplevel_info_v1::ZcosmicToplevelInfoV1,
        _event: zcosmic_toplevel_info_v1::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
        eprintln!("(debug) Entered manager event: {:?}", _event);
        // Manager events can be ignored as we handle properties per handle
    }
}


impl Dispatch<wayland_client::protocol::wl_output::WlOutput, ()> for AppState {
    fn event(
        _state: &mut Self,
        _proxy: &wayland_client::protocol::wl_output::WlOutput,
        _event: wayland_client::protocol::wl_output::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
        // We just need wl_output bound so the server can send us geometry events!
    }
}

// Global registry binding
impl Dispatch<wl_registry::WlRegistry, ()> for AppState {
    fn event(
        _state: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _data: &(),
        _conn: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_registry::Event::Global {
            name,
            interface,
            version,
        } = event
        {
            println!("[registry] name={} interface={} version={}", name, interface, version);
            if interface == "zcosmic_toplevel_info_v1" {
                println!("Binding zcosmic_toplevel_info_v1 (name: {}, registry version: {}, but asking for version: 1)", name, version);
                
                let manager = registry.bind::<zcosmic_toplevel_info_v1::ZcosmicToplevelInfoV1, _, _>(
                    name,
                    version, // Bind highest version again
                    qh,
                    (),
                );
                _state.cosmic_info = Some(manager);
                
                println!("(debug) Bound toplevel_info_v1 (v3). Waiting for ext_foreign_toplevel_list..." );
            }
            if interface == "ext_foreign_toplevel_list_v1" {
                println!("Binding ext_foreign_toplevel_list_v1 (name: {}, version: {})", name, version);
                let _list = registry.bind::<ext_foreign_toplevel_list_v1::ExtForeignToplevelListV1, _, _>(
                    name,
                    version,
                    qh,
                    (),
                );
            }
            if interface == "wl_output" {
                println!("Binding wl_output (name: {}, version: {})", name, version);
                registry.bind::<wayland_client::protocol::wl_output::WlOutput, _, _>(
                    name,
                    version,
                    qh,
                    (),
                );
            }
        }
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let conn = Connection::connect_to_env()?;
    let mut event_queue = conn.new_event_queue();
    let qh = event_queue.handle();

    let display = conn.display();
    let _registry = display.get_registry(&qh, ());

    let mut state = AppState {
        windows: HashMap::new(),
        cosmic_to_ext: HashMap::new(),
        cosmic_info: None,
    };

    println!("Listening for selected window events in COSMIC...");

    loop {
        println!("(debug) Event loop tick");
        // Process new events from the Wayland stream in a loop
        event_queue.blocking_dispatch(&mut state)?;
    }
}
