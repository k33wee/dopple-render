use super::state::WatcherState;
use super::types::WindowGeometry;
use cosmic_protocols::toplevel_info::v1::client::{
    zcosmic_toplevel_handle_v1, zcosmic_toplevel_info_v1,
};
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle};
use wayland_protocols::ext::foreign_toplevel_list::v1::client::{
    ext_foreign_toplevel_handle_v1, ext_foreign_toplevel_list_v1,
};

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
            ext_foreign_toplevel_handle_v1::Event::AppId { app_id } => {
                window.app_id = app_id;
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
            let window = state.windows.entry(ext_id.clone()).or_default();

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
                        log::info!(
                            "Focused window geometry update: ext_id={:?} cosmic_id={:?} title={:?} app_id={:?} geom=({}, {}, {}x{})",
                            ext_id,
                            cosmic_id,
                            window.title,
                            window.app_id,
                            x,
                            y,
                            width,
                            height
                        );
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

                    if changed {
                        log::info!(
                            "Window focus changed: focused={} ext_id={:?} cosmic_id={:?} title={:?} app_id={:?} geom=({}, {}, {}x{})",
                            window.is_focused,
                            ext_id,
                            cosmic_id,
                            window.title,
                            window.app_id,
                            window.x,
                            window.y,
                            window.width,
                            window.height
                        );
                    }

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
