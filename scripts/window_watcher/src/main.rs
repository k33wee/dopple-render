use ashpd::desktop::{
    PersistMode,
    screencast::{CursorMode, Screencast, SelectSourcesOptions, SourceType},
};
use cosmic_protocols::toplevel_info::v1::client::{
    zcosmic_toplevel_handle_v1, zcosmic_toplevel_info_v1,
};
use wayland_protocols::ext::foreign_toplevel_list::v1::client::{
    ext_foreign_toplevel_handle_v1, ext_foreign_toplevel_list_v1,
};
use std::collections::HashMap;
use std::io::{self, Write};
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, protocol::wl_registry};

#[derive(Debug, Clone, Default)]
struct WindowData {
    window_id: u32,
    title: String,
    app_id: String,
    identifier: String,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    is_focused: bool,
}

#[derive(Debug, Clone)]
struct PortalSelection {
    pipewire_node_id: u32,
    stream_id: Option<String>,
    mapping_id: Option<String>,
}

impl PortalSelection {
    fn reliable_mapping_id(&self) -> Option<&str> {
        self.mapping_id.as_deref().filter(|id| !id.is_empty())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SelectionMethod {
    PortalMappingId,
    ManualFallback,
}

struct AppState {
    windows: HashMap<wayland_client::backend::ObjectId, WindowData>,
    cosmic_to_ext: HashMap<wayland_client::backend::ObjectId, wayland_client::backend::ObjectId>,
    discovery_order: Vec<wayland_client::backend::ObjectId>,
    initial_toplevel_sync_complete: bool,
    pending_direct_pick: bool,
    selected_window: Option<wayland_client::backend::ObjectId>,
    selection_done: bool,
    selection_method: Option<SelectionMethod>,
    portal_selection: Option<PortalSelection>,
    // Store the cosmic info manager to upgrade foreign handles to cosmic handles
    cosmic_info: Option<zcosmic_toplevel_info_v1::ZcosmicToplevelInfoV1>,
}

fn display_text<'a>(value: &'a str, fallback: &'a str) -> &'a str {
    if value.is_empty() {
        fallback
    } else {
        value
    }
}

impl AppState {
    fn selection_label(&self) -> &'static str {
        match self.selection_method {
            Some(SelectionMethod::PortalMappingId) => "CONFIRMED SHARING TARGET",
            Some(SelectionMethod::ManualFallback) => "MANUAL SHARING TARGET",
            None => "SHARING TARGET",
        }
    }

    fn select_window(
        &mut self,
        selected: wayland_client::backend::ObjectId,
        method: SelectionMethod,
    ) {
        self.selected_window = Some(selected);
        self.selection_done = true;
        self.selection_method = Some(method);
        self.pending_direct_pick = matches!(method, SelectionMethod::ManualFallback);
    }

    fn try_match_portal_selection(&mut self) {
        if self.selection_done {
            return;
        }

        let Some(portal_selection) = self.portal_selection.as_ref() else {
            return;
        };

        let Some(mapping_id) = portal_selection.reliable_mapping_id().map(str::to_owned) else {
            return;
        };

        let pipewire_node_id = portal_selection.pipewire_node_id;
        let stream_id = portal_selection.stream_id.clone();

        let matched_id = self.discovery_order.iter().find_map(|id| {
            self.windows
                .get(id)
                .filter(|window| window.identifier == mapping_id)
                .map(|_| id.clone())
        });

        if let Some(selected) = matched_id {
            let (window_id, title, app_id, identifier) = self
                .windows
                .get(&selected)
                .map(|window| {
                    (
                        window.window_id,
                        display_text(&window.title, "<untitled>").to_string(),
                        display_text(&window.app_id, "<unknown>").to_string(),
                        display_text(&window.identifier, "<missing>").to_string(),
                    )
                })
                .unwrap_or_else(|| {
                    (
                        selected.protocol_id(),
                        "<untitled>".to_string(),
                        "<unknown>".to_string(),
                        "<missing>".to_string(),
                    )
                });

            self.select_window(selected, SelectionMethod::PortalMappingId);

            println!(
                "Resolved shared window via portal mapping_id exact match: pipewire_node_id={} mapping_id='{}' stream_id={:?} wl_object_id={} identifier='{}' title='{}' app_id='{}'",
                pipewire_node_id,
                mapping_id,
                stream_id,
                window_id,
                identifier,
                title,
                app_id
            );
        }
    }

    fn maybe_pick_window(&mut self) {
        if !self.initial_toplevel_sync_complete || !self.pending_direct_pick || self.selection_done {
            return;
        }

        let mut candidates: Vec<wayland_client::backend::ObjectId> = Vec::new();
        for id in &self.discovery_order {
            if self.windows.contains_key(id) && !candidates.iter().any(|x| x == id) {
                candidates.push(id.clone());
            }
        }

        if candidates.is_empty() {
            return;
        }

        println!("\nPortal did not expose a reliable mapping_id for the selected window.");
        println!("Pick the shared window directly from compositor-visible metadata:");

        for (idx, id) in candidates.iter().enumerate() {
            if let Some(w) = self.windows.get(id) {
                println!(
                    "  [{}] wl_object_id={} identifier='{}' title='{}' app_id='{}'",
                    idx + 1,
                    w.window_id,
                    display_text(&w.identifier, "<missing>"),
                    display_text(&w.title, "<untitled>"),
                    display_text(&w.app_id, "<unknown>")
                );
            } else {
                println!(
                    "  [{}] wl_object_id={} identifier='<missing>' title='<unknown>' app_id='<unknown>'",
                    idx + 1,
                    id.protocol_id()
                );
            }
        }

        print!("Choose one window number (default 1): ");
        let _ = io::stdout().flush();

        let mut input = String::new();
        let parsed = match io::stdin().read_line(&mut input) {
            Ok(_) => input.trim().parse::<usize>().ok(),
            Err(_) => None,
        };

        let picked_index = parsed
            .filter(|n| *n >= 1 && *n <= candidates.len())
            .unwrap_or(1)
            - 1;

        let selected = candidates[picked_index].clone();
        self.select_window(selected.clone(), SelectionMethod::ManualFallback);

        let selected_id = selected.protocol_id();
        let (selected_identifier, selected_title, selected_app_id) = self
            .windows
            .get(&selected)
            .map(|w| {
                (
                    display_text(&w.identifier, "<missing>").to_string(),
                    display_text(&w.title, "<untitled>").to_string(),
                    display_text(&w.app_id, "<unknown>").to_string(),
                )
            })
            .unwrap_or_else(|| {
                (
                    "<missing>".to_string(),
                    "<untitled>".to_string(),
                    "<unknown>".to_string(),
                )
            });

        println!(
            "Manual sharing target selected: wl_object_id={} identifier='{}' title='{}' app_id='{}'",
            selected_id, selected_identifier, selected_title, selected_app_id
        );
    }

    fn is_selected(&self, ext_id: &wayland_client::backend::ObjectId) -> bool {
        self.selected_window.as_ref() == Some(ext_id)
    }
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
            let ext_id = toplevel.id();
            let window_id = ext_id.protocol_id();

            state
                .windows
                .entry(ext_id.clone())
                .or_insert_with(|| WindowData {
                    window_id,
                    ..Default::default()
                });

            if !state.discovery_order.iter().any(|id| id == &ext_id) {
                state.discovery_order.push(ext_id.clone());
            }

            println!("Discovered window id={}.", window_id);

            // Upgrade it to a cosmic toplevel immediately to get geometry
            if let Some(cosmic_info) = &state.cosmic_info {
                let cosmic_handle = cosmic_info.get_cosmic_toplevel(&toplevel, qh, ());
                state.cosmic_to_ext.insert(cosmic_handle.id(), ext_id);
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
        let window_id = id.protocol_id();

        match event {
            ext_foreign_toplevel_handle_v1::Event::Title { title } => {
                let window = state
                    .windows
                    .entry(id.clone())
                    .or_insert_with(|| WindowData {
                        window_id,
                        ..Default::default()
                    });
                window.title = title;
            }
            ext_foreign_toplevel_handle_v1::Event::AppId { app_id } => {
                let window = state
                    .windows
                    .entry(id.clone())
                    .or_insert_with(|| WindowData {
                        window_id,
                        ..Default::default()
                    });
                window.app_id = app_id;
            }
            ext_foreign_toplevel_handle_v1::Event::Identifier { identifier } => {
                let window = state
                    .windows
                    .entry(id.clone())
                    .or_insert_with(|| WindowData {
                        window_id,
                        ..Default::default()
                    });
                window.identifier = identifier;
            }
            ext_foreign_toplevel_handle_v1::Event::Done => {
                state.try_match_portal_selection();
                state.maybe_pick_window();
            }
            ext_foreign_toplevel_handle_v1::Event::Closed => {
                let was_selected = state.is_selected(&id);
                state.windows.remove(&id);
                // Also clean up the mapping
                state.cosmic_to_ext.retain(|_, v| *v != id);

                if was_selected {
                    println!(
                        "Selected window wl_object_id={} was closed; waiting for reselection.",
                        window_id
                    );
                    state.selected_window = None;
                    state.selection_done = false;
                    state.selection_method = None;

                    if state.pending_direct_pick {
                        state.maybe_pick_window();
                    }
                }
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
            let window_id = ext_id.protocol_id();

            match event {
                zcosmic_toplevel_handle_v1::Event::Geometry { x, y, width, height, .. } => {
                    let selection_label = state.selection_label();
                    let is_selected = state.is_selected(&ext_id);
                    let window = state
                        .windows
                        .entry(ext_id)
                        .or_insert_with(|| WindowData {
                            window_id,
                            ..Default::default()
                        });
                    window.x = x;
                    window.y = y;
                    window.width = width;
                    window.height = height;

                    if is_selected && window.is_focused {
                        println!(
                            "{} [id={} {}] Geometry update: {}x{} at ({}, {})",
                            selection_label,
                            window.window_id,
                            window.title,
                            width,
                            height,
                            x,
                            y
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

                    let (changed, focus_window_id, focus_title, focus_identifier, focus_x, focus_y, focus_width, focus_height) = {
                        let window = state
                            .windows
                            .entry(ext_id.clone())
                            .or_insert_with(|| WindowData {
                                window_id,
                                ..Default::default()
                            });
                        let changed = focused != window.is_focused;
                        window.is_focused = focused;
                        (
                            changed,
                            window.window_id,
                            display_text(&window.title, "<untitled>").to_string(),
                            display_text(&window.identifier, "<missing>").to_string(),
                            window.x,
                            window.y,
                            window.width,
                            window.height,
                        )
                    };

                    let is_selected = state.is_selected(&ext_id);
                    let selected_summary = state.selected_window.as_ref().and_then(|selected_id| {
                        state.windows.get(selected_id).map(|window| {
                            format!(
                                "wl_object_id={} identifier='{}' title='{}'",
                                window.window_id,
                                display_text(&window.identifier, "<missing>"),
                                display_text(&window.title, "<untitled>")
                            )
                        })
                    });
                    
                    if changed && focused {
                        println!(
                            "FOCUS SWITCH: wl_object_id={} identifier='{}' title='{}' selected_match={} selected_target={}",
                            focus_window_id,
                            focus_identifier,
                            focus_title,
                            if is_selected { "yes" } else { "no" },
                            selected_summary.as_deref().unwrap_or("<none>")
                        );

                        if is_selected {
                            let selection_label = state.selection_label();
                            let geometry_suffix = if focus_width > 0 && focus_height > 0 {
                                format!(" | Geometry: {}x{} at ({}, {})", focus_width, focus_height, focus_x, focus_y)
                            } else {
                                String::new()
                            };

                            println!(
                                "{} FOCUS MATCH: id={} {}{}",
                                selection_label,
                                focus_window_id,
                                focus_title,
                                geometry_suffix
                            );
                        }
                    } else if changed && !focused && is_selected {
                        println!(
                            "{} LOST FOCUS: id={} {}",
                            state.selection_label(),
                            focus_window_id,
                            focus_title
                        );
                    }

                    if changed && focused && is_selected {
                        println!(
                            "Selected target comparison result: focused window matches the shared selection."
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

async fn open_single_window_sharing_popup() -> Result<Option<PortalSelection>, Box<dyn std::error::Error>> {
    println!("Opening COSMIC screen-sharing popup (single window mode)...");

    let screencast = Screencast::new().await?;
    let session = screencast.create_session(Default::default()).await?;

    screencast
        .select_sources(
            &session,
            SelectSourcesOptions::default()
                .set_sources(SourceType::Window | SourceType::Window)
                .set_multiple(false)
                .set_cursor_mode(CursorMode::Embedded)
                .set_persist_mode(PersistMode::DoNot),
        )
        .await?;

    let request = screencast.start(&session, None, Default::default()).await?;
    let streams = match request.response() {
        Ok(streams) => streams,
        Err(err) => {
            eprintln!("Screen-sharing selection was cancelled or failed: {err}");
            return Ok(None);
        }
    };

    let selected_streams = streams.streams();

    if selected_streams.len() != 1 {
        eprintln!(
            "Expected exactly one selected source, got {}.",
            selected_streams.len()
        );
    }

    for stream in selected_streams {
        println!("Selected source type: {:?}", stream.source_type());
        println!("Selected stream node id: {}", stream.pipe_wire_node_id());
        println!("Selected stream id (session-local opaque portal id): {:?}", stream.id());
        println!("Selected stream mapping_id: {:?}", stream.mapping_id());
    }

    let selection = selected_streams.first().map(|stream| PortalSelection {
        pipewire_node_id: stream.pipe_wire_node_id(),
        stream_id: stream.id().map(ToOwned::to_owned),
        mapping_id: stream.mapping_id().map(ToOwned::to_owned),
    });

    if let Some(selection) = selection.as_ref() {
        if let Some(mapping_id) = selection.reliable_mapping_id() {
            println!(
                "Portal exposed mapping_id='{}'; exact compositor window matching is available.",
                mapping_id
            );
        } else {
            println!(
                "Portal did not expose a reliable mapping_id; automatic exact window resolution is unavailable."
            );

            if let Some(stream_id) = selection.stream_id.as_deref() {
                println!(
                    "Portal stream id='{}' is session-local and will not be used for exact compositor matching.",
                    stream_id
                );
            }
        }
    }

    println!("Single-window screen-sharing selection completed.");
    Ok(selection)
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let portal_selection = match open_single_window_sharing_popup().await {
        Ok(selection) => selection,
        Err(err) => {
            eprintln!("Failed to open screen-sharing popup: {err}");
            None
        }
    };

    let pending_direct_pick = portal_selection
        .as_ref()
        .map(|selection| selection.reliable_mapping_id().is_none())
        .unwrap_or(false);

    let conn = Connection::connect_to_env()?;
    let mut event_queue = conn.new_event_queue();
    let qh = event_queue.handle();

    let display = conn.display();
    let _registry = display.get_registry(&qh, ());

    let mut state = AppState {
        windows: HashMap::new(),
        cosmic_to_ext: HashMap::new(),
        discovery_order: Vec::new(),
        initial_toplevel_sync_complete: false,
        pending_direct_pick,
        selected_window: None,
        selection_done: false,
        selection_method: None,
        portal_selection,
        cosmic_info: None,
    };

    if let Some(mapping_id) = state
        .portal_selection
        .as_ref()
        .and_then(PortalSelection::reliable_mapping_id)
    {
        println!(
            "Waiting to resolve the selected shared window via portal mapping_id='{}'...",
            mapping_id
        );
    } else if state.pending_direct_pick {
        println!("Listening for compositor toplevels to resolve selected window Wayland ID...");
    } else {
        println!("Listening for selected window events in COSMIC...");
    }

    event_queue.roundtrip(&mut state)?;
    event_queue.roundtrip(&mut state)?;
    state.initial_toplevel_sync_complete = true;
    state.try_match_portal_selection();
    state.maybe_pick_window();

    loop {
        println!("(debug) Event loop tick");
        // Process new events from the Wayland stream in a loop
        event_queue.blocking_dispatch(&mut state)?;
    }
}
