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
                state.sync_window_snapshot(&id, None);
            }
            ext_foreign_toplevel_handle_v1::Event::AppId { app_id } => {
                window.app_id = app_id;
                state.sync_window_snapshot(&id, None);
            }
            ext_foreign_toplevel_handle_v1::Event::Closed => {
                state.windows.remove(&id);
                state.cosmic_to_ext.retain(|_, v| *v != id);
                if let Ok(mut windows_snapshot) = state.windows_snapshot.lock() {
                    windows_snapshot.remove(&format!("{:?}", id));
                }
                if let Ok(mut selected) = state.selected_window_ext_id.lock()
                    && selected.as_deref() == Some(&format!("{:?}", id))
                {
                    *selected = None;
                }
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
            match event {
                zcosmic_toplevel_handle_v1::Event::Geometry {
                    x,
                    y,
                    width,
                    height,
                    ..
                } => {
                    let (title, app_id, is_focused) = {
                        let window = state.windows.entry(ext_id.clone()).or_default();
                        window.x = x;
                        window.y = y;
                        window.width = width;
                        window.height = height;
                        (
                            window.title.clone(),
                            window.app_id.clone(),
                            window.is_focused,
                        )
                    };
                    state.sync_window_snapshot(&ext_id, Some(&cosmic_id));

                    let selected_matches = state
                        .selected_window_ext_id
                        .lock()
                        .ok()
                        .and_then(|selected| selected.clone())
                        .is_some_and(|selected| selected == format!("{:?}", ext_id));
                    let selected_window_pinned = state
                        .selected_window_ext_id
                        .lock()
                        .ok()
                        .and_then(|selected| selected.clone())
                        .is_some();

                    if selected_matches {
                        log::info!(
                            "Selected window geometry update: ext_id={:?} cosmic_id={:?} title={:?} app_id={:?} geom=({}, {}, {}x{})",
                            ext_id,
                            cosmic_id,
                            title,
                            app_id,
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
                    } else if is_focused && !selected_window_pinned {
                        log::info!(
                            "Focused window geometry update: ext_id={:?} cosmic_id={:?} title={:?} app_id={:?} geom=({}, {}, {}x{})",
                            ext_id,
                            cosmic_id,
                            title,
                            app_id,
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

                    let (changed, title, app_id, geom) = {
                        let window = state.windows.entry(ext_id.clone()).or_default();
                        let changed = focused != window.is_focused;
                        window.is_focused = focused;
                        (
                            changed,
                            window.title.clone(),
                            window.app_id.clone(),
                            WindowGeometry {
                                x: window.x,
                                y: window.y,
                                width: window.width,
                                height: window.height,
                            },
                        )
                    };
                    state.sync_window_snapshot(&ext_id, Some(&cosmic_id));

                    if changed {
                        log::info!(
                            "Window focus changed: focused={} ext_id={:?} cosmic_id={:?} title={:?} app_id={:?} geom=({}, {}, {}x{})",
                            focused,
                            ext_id,
                            cosmic_id,
                            title,
                            app_id,
                            geom.x,
                            geom.y,
                            geom.width,
                            geom.height
                        );
                    }

                    let selected_matches = state
                        .selected_window_ext_id
                        .lock()
                        .ok()
                        .and_then(|selected| selected.clone())
                        .is_some_and(|selected| selected == format!("{:?}", ext_id));
                    let selected_window_pinned = state
                        .selected_window_ext_id
                        .lock()
                        .ok()
                        .and_then(|selected| selected.clone())
                        .is_some();

                    if changed && focused && !selected_matches && !selected_window_pinned {
                        let mut active = state.active_geometry.lock().unwrap();
                        *active = Some(geom);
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
