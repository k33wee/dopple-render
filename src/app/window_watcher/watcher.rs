use super::types::{WatcherData, WindowGeometry};
use cosmic_protocols::toplevel_info::v1::client::{
    zcosmic_toplevel_handle_v1, zcosmic_toplevel_info_v1,
};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::thread;
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, protocol::wl_registry};
use wayland_protocols::ext::foreign_toplevel_list::v1::client::{
    ext_foreign_toplevel_handle_v1, ext_foreign_toplevel_list_v1,
};
use wayland_protocols::xdg::xdg_output::zv1::client::{zxdg_output_manager_v1, zxdg_output_v1};

#[derive(Debug, Clone, Default)]
struct WindowData {
    title: String,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    is_focused: bool,
}

#[derive(Debug, Clone, Default)]
struct OutputData {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
}

struct WatcherState {
    windows: HashMap<wayland_client::backend::ObjectId, WindowData>,
    cosmic_to_ext: HashMap<wayland_client::backend::ObjectId, wayland_client::backend::ObjectId>,
    cosmic_info: Option<zcosmic_toplevel_info_v1::ZcosmicToplevelInfoV1>,
    xdg_output_manager: Option<zxdg_output_manager_v1::ZxdgOutputManagerV1>,
    wl_outputs: Vec<wayland_client::protocol::wl_output::WlOutput>,
    outputs: HashMap<wayland_client::backend::ObjectId, OutputData>,
    active_geometry: Arc<Mutex<Option<WindowGeometry>>>,
    screen_size: Arc<Mutex<(i32, i32)>>,
}

impl WatcherState {
    fn update_screen_size(&self) {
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

impl Dispatch<ext_foreign_toplevel_list_v1::ExtForeignToplevelListV1, ()> for WatcherState {
    fn event(
        state: &mut Self,
        _proxy: &ext_foreign_toplevel_list_v1::ExtForeignToplevelListV1,
        event: ext_foreign_toplevel_list_v1::Event,
        _data: &(),
        _conn: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let ext_foreign_toplevel_list_v1::Event::Toplevel { toplevel } = event {
            state.windows.entry(toplevel.id()).or_default();

            if let Some(cosmic_info) = &state.cosmic_info {
                let cosmic_handle = cosmic_info.get_cosmic_toplevel(&toplevel, qh, ());
                state
                    .cosmic_to_ext
                    .insert(cosmic_handle.id(), toplevel.id());
            }
        }
    }

    wayland_client::event_created_child!(WatcherState, ext_foreign_toplevel_list_v1::ExtForeignToplevelListV1, [
        0 => (ext_foreign_toplevel_handle_v1::ExtForeignToplevelHandleV1, ())
    ]);
}

impl Dispatch<ext_foreign_toplevel_handle_v1::ExtForeignToplevelHandleV1, ()> for WatcherState {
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
            ext_foreign_toplevel_handle_v1::Event::Closed => {
                state.windows.remove(&id);
                state.cosmic_to_ext.retain(|_, v| *v != id);
            }
            _ => {}
        }
    }
}

impl Dispatch<zcosmic_toplevel_handle_v1::ZcosmicToplevelHandleV1, ()> for WatcherState {
    fn event(
        state: &mut Self,
        handle: &zcosmic_toplevel_handle_v1::ZcosmicToplevelHandleV1,
        event: zcosmic_toplevel_handle_v1::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
        let cosmic_id = handle.id();

        if let Some(ext_id) = state.cosmic_to_ext.get(&cosmic_id).cloned() {
            let window = state.windows.entry(ext_id).or_default();

            match event {
                zcosmic_toplevel_handle_v1::Event::Geometry {
                    x,
                    y,
                    width,
                    height,
                    ..
                } => {
                    window.x = x;
                    window.y = y;
                    window.width = width;
                    window.height = height;

                    if window.is_focused {
                        let mut active = state.active_geometry.lock().unwrap();
                        *active = Some(WindowGeometry {
                            x,
                            y,
                            width,
                            height,
                        });
                    }
                }
                zcosmic_toplevel_handle_v1::Event::State { state: states } => {
                    let mut focused = false;
                    for chunk in states.chunks_exact(4) {
                        if let Ok(bytes) = chunk.try_into() {
                            let state_val = u32::from_ne_bytes(bytes);
                            if state_val == 2 {
                                focused = true;
                                break;
                            }
                        }
                    }

                    let changed = focused != window.is_focused;
                    window.is_focused = focused;

                    if changed && window.is_focused {
                        let mut active = state.active_geometry.lock().unwrap();
                        *active = Some(WindowGeometry {
                            x: window.x,
                            y: window.y,
                            width: window.width,
                            height: window.height,
                        });
                    }
                }
                _ => {}
            }
        }
    }
}

impl Dispatch<zcosmic_toplevel_info_v1::ZcosmicToplevelInfoV1, ()> for WatcherState {
    fn event(
        _state: &mut Self,
        _proxy: &zcosmic_toplevel_info_v1::ZcosmicToplevelInfoV1,
        _event: zcosmic_toplevel_info_v1::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<zxdg_output_manager_v1::ZxdgOutputManagerV1, ()> for WatcherState {
    fn event(
        _state: &mut Self,
        _proxy: &zxdg_output_manager_v1::ZxdgOutputManagerV1,
        _event: zxdg_output_manager_v1::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<zxdg_output_v1::ZxdgOutputV1, wayland_client::backend::ObjectId> for WatcherState {
    fn event(
        state: &mut Self,
        _proxy: &zxdg_output_v1::ZxdgOutputV1,
        event: zxdg_output_v1::Event,
        wl_output_id: &wayland_client::backend::ObjectId,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
        let output = state.outputs.entry(wl_output_id.clone()).or_default();
        match event {
            zxdg_output_v1::Event::LogicalPosition { x, y } => {
                output.x = x;
                output.y = y;
                state.update_screen_size();
            }
            zxdg_output_v1::Event::LogicalSize { width, height } => {
                output.width = width;
                output.height = height;
                state.update_screen_size();
            }
            _ => {}
        }
    }
}

impl Dispatch<wayland_client::protocol::wl_output::WlOutput, ()> for WatcherState {
    fn event(
        _state: &mut Self,
        _proxy: &wayland_client::protocol::wl_output::WlOutput,
        _event: wayland_client::protocol::wl_output::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_registry::WlRegistry, ()> for WatcherState {
    fn event(
        state: &mut Self,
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
            if interface == "zcosmic_toplevel_info_v1" {
                let manager = registry
                    .bind::<zcosmic_toplevel_info_v1::ZcosmicToplevelInfoV1, _, _>(
                        name,
                        version,
                        qh,
                        (),
                    );
                state.cosmic_info = Some(manager);
            }
            if interface == "ext_foreign_toplevel_list_v1" {
                registry.bind::<ext_foreign_toplevel_list_v1::ExtForeignToplevelListV1, _, _>(
                    name,
                    version,
                    qh,
                    (),
                );
            }
            if interface == "zxdg_output_manager_v1" {
                let manager = registry.bind::<zxdg_output_manager_v1::ZxdgOutputManagerV1, _, _>(
                    name,
                    version,
                    qh,
                    (),
                );
                for output in &state.wl_outputs {
                    manager.get_xdg_output(output, qh, output.id());
                }
                state.xdg_output_manager = Some(manager);
            }
            if interface == "wl_output" {
                let output = registry.bind::<wayland_client::protocol::wl_output::WlOutput, _, _>(
                    name,
                    version,
                    qh,
                    (),
                );

                if let Some(manager) = &state.xdg_output_manager {
                    manager.get_xdg_output(&output, qh, output.id());
                }
                state.wl_outputs.push(output);
            }
        }
    }
}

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
