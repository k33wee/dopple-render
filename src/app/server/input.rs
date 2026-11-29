use super::device::{Devices, VirtualDevice};
use super::mapping::map_to_device;
use super::{AppState, InputEvent, InputPayload};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use uinput::event::absolute::{Digi, Position};
use uinput::event::controller::{Digi as DigiKey, Mouse};
use uinput::event::keyboard::Key;
use uinput::event::relative::Wheel;

const MAX_PRESSURE: i32 = 4095;
const ZOOM_WHEEL_SCALE: f64 = 0.12;
const PEN_DISCONTINUITY_GAP_MS: u64 = 24;
const PEN_DISCONTINUITY_DISTANCE_PX: i32 = 900;

fn is_pen_event(event: &InputEvent) -> bool {
    event.pointer_type.as_deref() == Some("pen")
}

fn pressure_value(event: &InputEvent) -> i32 {
    (event.pressure.unwrap_or(0.0).clamp(0.0, 1.0) * MAX_PRESSURE as f64).round() as i32
}

fn tilt_value(value: Option<f64>) -> i32 {
    value.unwrap_or(0.0).round().clamp(-90.0, 90.0) as i32
}

// Each value comes from a different remote event field; a struct would only add a layer.
#[allow(clippy::too_many_arguments)]
fn should_force_pen_lift(
    in_contact: bool,
    last_abs_x: i32,
    last_abs_y: i32,
    last_event_at: Option<Instant>,
    abs_x: i32,
    abs_y: i32,
    pressure: i32,
    now: Instant,
) -> bool {
    if !in_contact || pressure <= 0 {
        return false;
    }

    let Some(last_t) = last_event_at else {
        return false;
    };

    if now.duration_since(last_t) < Duration::from_millis(PEN_DISCONTINUITY_GAP_MS) {
        return false;
    }

    let dx = abs_x - last_abs_x;
    let dy = abs_y - last_abs_y;
    let dist_sq = (dx as i64 * dx as i64) + (dy as i64 * dy as i64);
    let threshold_sq =
        (PEN_DISCONTINUITY_DISTANCE_PX as i64) * (PEN_DISCONTINUITY_DISTANCE_PX as i64);
    dist_sq >= threshold_sq
}

/// Queues the absolute position of the virtual mouse.
fn mouse_move(mouse: &mut dyn VirtualDevice, abs_x: i32, abs_y: i32) {
    mouse.emit(Position::X.into(), abs_x);
    mouse.emit(Position::Y.into(), abs_y);
}

// Each value is a distinct uinput axis; a struct would only add a layer.
#[allow(clippy::too_many_arguments)]
fn sync_pen_frame(
    device: &mut dyn VirtualDevice,
    event: &InputEvent,
    abs_x: i32,
    abs_y: i32,
    pressure: i32,
    touch: i32,
    stylus: i32,
    stylus2: i32,
    tool_pen: i32,
) {
    // Position, pressure, and tilt go out before BTN_TOUCH so a new contact never
    // lands at the previous frame's coordinates.
    device.emit(Position::X.into(), abs_x);
    device.emit(Position::Y.into(), abs_y);
    device.emit(Digi::Pressure.into(), pressure);
    device.emit(Digi::TiltX.into(), tilt_value(event.tilt_x));
    device.emit(Digi::TiltY.into(), tilt_value(event.tilt_y));
    device.emit(DigiKey::Stylus.into(), stylus);
    device.emit(DigiKey::Stylus2.into(), stylus2);
    device.emit(DigiKey::Pen.into(), tool_pen);
    device.emit(DigiKey::Touch.into(), touch);
}

fn ensure_pen_device_warmed(
    state: &AppState,
    device: &mut dyn VirtualDevice,
    event: &InputEvent,
    abs_x: i32,
    abs_y: i32,
) {
    let Ok(mut warmed) = state.pen_warmup_done.lock() else {
        return;
    };
    if *warmed {
        return;
    }

    sync_pen_frame(device, event, abs_x, abs_y, 0, 0, 0, 0, 1);
    device.sync();
    sync_pen_frame(device, event, abs_x, abs_y, 0, 0, 0, 0, 0);
    device.sync();

    *warmed = true;
    log::info!(
        "Completed deferred pen warm-up at first pen coordinates abs_x={}, abs_y={}",
        abs_x,
        abs_y
    );
}

/// Tracks pen contact so a stale stroke never bridges to a later one.
fn update_pen_contact(state: &AppState, in_contact: bool, abs_x: i32, abs_y: i32, now: Instant) {
    if let Ok(mut pen_state) = state.pen_contact_state.lock() {
        pen_state.in_contact = in_contact;
        pen_state.last_abs_x = abs_x;
        pen_state.last_abs_y = abs_y;
        pen_state.last_event_at = Some(now);
    }
}

pub async fn input_handler(
    axum::extract::State(state): axum::extract::State<AppState>,
    headers: axum::http::HeaderMap,
    axum::extract::Json(payload): axum::extract::Json<InputPayload>,
) -> impl axum::response::IntoResponse {
    if !state.auth.is_authorized_headers(&headers) {
        return axum::http::StatusCode::UNAUTHORIZED;
    }

    if !state.pointer_enabled.load(Ordering::Relaxed) {
        return axum::http::StatusCode::OK;
    }

    for event in payload.into_events() {
        process_input_event(&state, event).await;
    }

    axum::http::StatusCode::OK
}

async fn process_input_event(state: &AppState, event: InputEvent) {
    let (abs_x, abs_y) = map_to_device(event.x, event.y, &state.pointer_geometry());

    log::info!(
        "Received input: type={}, ptr={:?}, pressure={:?}, tilt_x={:?}, tilt_y={:?}, x={}, y={}, btn={:?}, st={:?}, dx={:?}, dy={:?}, zoom={:?} | mapped to abs_x={}, abs_y={}",
        event.event_type,
        event.pointer_type,
        event.pressure,
        event.tilt_x,
        event.tilt_y,
        event.x,
        event.y,
        event.button,
        event.state,
        event.delta_x,
        event.delta_y,
        event.zoom_delta,
        abs_x,
        abs_y
    );

    // One lock for both devices keeps every event of a request in order.
    let mut devices = state.devices.lock().await;
    let Devices { mouse, pen } = &mut *devices;
    let (mouse, pen): (&mut dyn VirtualDevice, &mut dyn VirtualDevice) =
        (mouse.as_mut(), pen.as_mut());

    match event.event_type.as_str() {
        "motion" => {
            if is_pen_event(&event) {
                ensure_pen_device_warmed(state, pen, &event, abs_x, abs_y);
                let pressure = pressure_value(&event);
                let pressure_active = if pressure > 0 { 1 } else { 0 };

                let now = Instant::now();
                let force_lift = {
                    let pen_state = state.pen_contact_state.lock().unwrap();
                    should_force_pen_lift(
                        pen_state.in_contact,
                        pen_state.last_abs_x,
                        pen_state.last_abs_y,
                        pen_state.last_event_at,
                        abs_x,
                        abs_y,
                        pressure,
                        now,
                    )
                };

                if force_lift {
                    // Break stale stroke continuity before resuming at a far point.
                    sync_pen_frame(pen, &event, abs_x, abs_y, 0, 0, 0, 0, 0);
                    pen.sync();
                }

                sync_pen_frame(
                    pen,
                    &event,
                    abs_x,
                    abs_y,
                    pressure,
                    pressure_active,
                    0,
                    0,
                    1,
                );
                pen.sync();

                update_pen_contact(state, pressure_active == 1, abs_x, abs_y, now);
            } else {
                mouse_move(mouse, abs_x, abs_y);
                mouse.sync();
            }
        }
        "button" => {
            if let (Some(btn), Some(st)) = (event.button, event.state) {
                if is_pen_event(&event) {
                    ensure_pen_device_warmed(state, pen, &event, abs_x, abs_y);
                    // For pen tip release, force contact/pressure to 0 even if browser
                    // reports a stale non-zero pressure sample on pointer/button up.
                    // This prevents accidental stroke bridging on resume in drawing apps.
                    let pressure = if btn == 0 && st == 0 {
                        0
                    } else {
                        pressure_value(&event)
                    };

                    let pressure_or_touch = if btn == 0 {
                        if st == 0 {
                            0
                        } else if pressure > 0 {
                            1
                        } else {
                            0
                        }
                    } else if pressure > 0 {
                        1
                    } else {
                        0
                    };
                    let stylus = if btn == 2 { st as i32 } else { 0 };
                    let stylus2 = if btn == 1 { st as i32 } else { 0 };
                    let tool_pen = if btn == 0 && st == 0 && pressure_or_touch == 0 {
                        0
                    } else {
                        1
                    };

                    sync_pen_frame(
                        pen,
                        &event,
                        abs_x,
                        abs_y,
                        pressure,
                        pressure_or_touch,
                        stylus,
                        stylus2,
                        tool_pen,
                    );

                    pen.sync();

                    update_pen_contact(state, pressure_or_touch == 1, abs_x, abs_y, Instant::now());
                } else {
                    mouse_move(mouse, abs_x, abs_y);

                    let mouse_btn = match btn {
                        0 => Mouse::Left,
                        1 => Mouse::Middle,
                        2 => Mouse::Right,
                        _ => Mouse::Left,
                    };
                    mouse.emit(mouse_btn.into(), st as i32);
                    mouse.emit(DigiKey::Touch.into(), st as i32);
                    mouse.sync();
                }
            }
        }
        "scroll" => {
            if let (Some(dx), Some(dy)) = (event.delta_x, event.delta_y) {
                // Conventional wheel mapping with remainder accumulation so
                // small touch/pinch deltas are not dropped on each event.
                //  - vertical up => positive wheel, down => negative
                //  - horizontal left => positive hwheel, right => negative
                let wheel_scale = if event.pointer_type.as_deref() == Some("touch") {
                    0.08
                } else {
                    0.12
                };
                let (wheel_x, wheel_y) = {
                    let mut rem = state.scroll_remainder.lock().unwrap();
                    rem.0 += -dx * wheel_scale;
                    rem.1 += -dy * wheel_scale;

                    let wheel_x = rem.0.trunc() as i32;
                    let wheel_y = rem.1.trunc() as i32;

                    rem.0 -= wheel_x as f64;
                    rem.1 -= wheel_y as f64;
                    (wheel_x, wheel_y)
                };

                if wheel_y != 0 {
                    mouse.emit(Wheel::Vertical.into(), wheel_y);
                }
                if wheel_x != 0 {
                    mouse.emit(Wheel::Horizontal.into(), wheel_x);
                }

                if wheel_x != 0 || wheel_y != 0 {
                    mouse.sync();
                }
            }
        }
        "zoom" => {
            if let Some(delta) = event.zoom_delta {
                let wheel_y = {
                    let mut rem = state.zoom_remainder.lock().unwrap();
                    *rem += delta * ZOOM_WHEEL_SCALE;
                    let wheel_y = rem.trunc() as i32;
                    *rem -= wheel_y as f64;
                    wheel_y
                };

                if wheel_y != 0 {
                    mouse_move(mouse, abs_x, abs_y);
                    mouse.emit(Key::LeftControl.into(), 1);
                    mouse.sync();
                    mouse.emit(Wheel::Vertical.into(), wheel_y);
                    mouse.sync();
                    mouse.emit(Key::LeftControl.into(), 0);
                    mouse.sync();
                }
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Digi, DigiKey, InputEvent, Ordering, PEN_DISCONTINUITY_GAP_MS, input_handler, is_pen_event,
        pressure_value, process_input_event, should_force_pen_lift, tilt_value,
    };
    use crate::app::screencast::GstRuntime;
    use crate::app::server::device::{Devices, RecordingDevice, RecordingHandle};
    use crate::app::server::mapping::StreamGeometry;
    use crate::app::server::state::{AppState, AuthState, InputPayload, PenContactState};
    use crate::app::window_watcher::{PointerTargetMode, Rect, TrackedWindow, WatcherData};
    use axum::extract::{Json, State};
    use axum::http::HeaderMap;
    use axum::response::IntoResponse;
    use std::collections::HashMap;
    use std::sync::atomic::AtomicBool;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};
    use uinput::event::Event;
    use uinput::event::absolute::Position;
    use uinput::event::controller::Mouse;
    use uinput::event::keyboard::Key;
    use uinput::event::relative::Wheel;

    /// This machine's display: 3440x1440 at 125 %, which the portal advertises
    /// by its physical size while the compositor lays it out as 2752x1152.
    const SCALED_MONITOR: StreamGeometry = StreamGeometry {
        size: (3440, 1440),
        position: Some((0, 0)),
        is_window: false,
    };
    const SCALED_OUTPUT: Rect = Rect::new(0, 0, 2752, 1152);

    fn event_with_pressure_and_tilt(
        pressure: Option<f64>,
        tilt_x: Option<f64>,
        tilt_y: Option<f64>,
    ) -> InputEvent {
        InputEvent {
            event_type: "motion".to_string(),
            x: 0.0,
            y: 0.0,
            pointer_type: Some("pen".to_string()),
            pressure,
            tilt_x,
            tilt_y,
            button: None,
            state: None,
            delta_x: None,
            delta_y: None,
            zoom_delta: None,
        }
    }

    fn motion(x: f64, y: f64, pointer_type: &str) -> InputEvent {
        InputEvent {
            event_type: "motion".to_string(),
            x,
            y,
            pointer_type: Some(pointer_type.to_string()),
            pressure: None,
            tilt_x: None,
            tilt_y: None,
            button: None,
            state: None,
            delta_x: None,
            delta_y: None,
            zoom_delta: None,
        }
    }

    fn button(x: f64, y: f64, pointer_type: &str, button: u32, state: u32) -> InputEvent {
        InputEvent {
            event_type: "button".to_string(),
            x,
            y,
            pointer_type: Some(pointer_type.to_string()),
            pressure: Some(0.5),
            tilt_x: Some(0.0),
            tilt_y: Some(0.0),
            button: Some(button),
            state: Some(state),
            delta_x: None,
            delta_y: None,
            zoom_delta: None,
        }
    }

    /// A live server state whose devices only record, over the given layout.
    struct Harness {
        state: AppState,
        watcher: WatcherData,
        mouse: RecordingHandle,
        pen: RecordingHandle,
    }

    fn harness(stream: StreamGeometry, outputs: &[Rect]) -> Harness {
        let watcher = WatcherData {
            active_geometry: Arc::new(Mutex::new(None)),
            outputs: Arc::new(Mutex::new(outputs.to_vec())),
            screen_size: Arc::new(Mutex::new(
                Rect::bounding_box(outputs).map_or((1920, 1080), Rect::size),
            )),
            windows: Arc::new(Mutex::new(HashMap::new())),
            selected_window_ext_id: Arc::new(Mutex::new(None)),
            pointer_target_mode: Arc::new(Mutex::new(PointerTargetMode::AwaitingSelection)),
        };
        let (mouse, mouse_log) = RecordingDevice::new();
        let (pen, pen_log) = RecordingDevice::new();
        let state = AppState::new(
            0,
            GstRuntime::detached(),
            Devices {
                mouse: Box::new(mouse),
                pen: Box::new(pen),
            },
            stream,
            &watcher,
            AuthState::new(None).expect("auth state"),
            crate::app::server::ServerSecurityMode::InsecureHttp,
            Arc::new(AtomicBool::new(true)),
        );
        Harness {
            state,
            watcher,
            mouse: mouse_log,
            pen: pen_log,
        }
    }

    fn tracked(ext_id: &str, rect: Rect) -> TrackedWindow {
        TrackedWindow {
            ext_id: ext_id.to_string(),
            cosmic_id: None,
            title: "Window".to_string(),
            app_id: "app".to_string(),
            geometry: rect,
            is_focused: false,
        }
    }

    /// The `(Position::X, Position::Y)` pair of each mouse frame.
    fn mouse_positions(harness: &Harness) -> Vec<(i32, i32)> {
        harness
            .mouse
            .frames()
            .into_iter()
            .map(|frame| {
                let value = |event: Event| {
                    frame
                        .iter()
                        .find(|(e, _)| *e == event)
                        .map_or(0, |(_, v)| *v)
                };
                (value(Position::X.into()), value(Position::Y.into()))
            })
            .collect()
    }

    #[tokio::test]
    async fn center_tap_on_a_scaled_monitor_lands_in_the_center() {
        let h = harness(SCALED_MONITOR, &[SCALED_OUTPUT]);

        process_input_event(&h.state, motion(0.5, 0.5, "mouse")).await;

        assert_eq!(mouse_positions(&h), [(16384, 16384)]);
    }

    #[tokio::test]
    async fn far_edges_of_a_scaled_monitor_are_reachable() {
        let h = harness(SCALED_MONITOR, &[SCALED_OUTPUT]);

        // Before the fix the 125 % stretch clamped everything past 80 % here.
        for (x, expected) in [(0.8, 26214), (0.9, 29490), (1.0, 32767)] {
            process_input_event(&h.state, motion(x, 0.0, "mouse")).await;
            assert_eq!(mouse_positions(&h).last().map(|p| p.0), Some(expected));
        }
        process_input_event(&h.state, motion(0.0, 1.0, "touch")).await;
        assert_eq!(mouse_positions(&h).last().map(|p| p.1), Some(32767));
    }

    #[tokio::test]
    async fn click_reports_position_button_and_touch_in_one_frame() {
        let h = harness(SCALED_MONITOR, &[SCALED_OUTPUT]);

        process_input_event(&h.state, button(0.25, 0.75, "mouse", 0, 1)).await;

        assert_eq!(
            h.mouse.frames(),
            [[
                (Position::X.into(), 8192),
                (Position::Y.into(), 24575),
                (Mouse::Left.into(), 1),
                (DigiKey::Touch.into(), 1),
            ]]
        );
    }

    #[tokio::test]
    async fn right_button_selects_the_right_uinput_button() {
        let h = harness(SCALED_MONITOR, &[SCALED_OUTPUT]);

        process_input_event(&h.state, button(0.5, 0.5, "mouse", 2, 0)).await;

        assert!(h.mouse.frames()[0].contains(&(Mouse::Right.into(), 0)));
    }

    #[tokio::test]
    async fn zoom_chord_is_position_ctrl_wheel_ctrl_in_order() {
        let h = harness(SCALED_MONITOR, &[SCALED_OUTPUT]);
        let zoom = InputEvent {
            event_type: "zoom".to_string(),
            x: 0.5,
            y: 0.5,
            pointer_type: Some("touch".to_string()),
            pressure: None,
            tilt_x: None,
            tilt_y: None,
            button: None,
            state: None,
            delta_x: None,
            delta_y: None,
            zoom_delta: Some(10.0),
        };

        process_input_event(&h.state, zoom).await;

        let frames = h.mouse.frames();
        assert_eq!(frames.len(), 3);
        assert!(frames[0].contains(&(Key::LeftControl.into(), 1)));
        assert!(frames[1].contains(&(Wheel::Vertical.into(), 1)));
        assert!(frames[2].contains(&(Key::LeftControl.into(), 0)));
    }

    #[tokio::test]
    async fn pen_motion_warms_up_then_writes_a_contact_frame() {
        let h = harness(SCALED_MONITOR, &[SCALED_OUTPUT]);
        let pen = InputEvent {
            pressure: Some(0.5),
            tilt_x: Some(10.4),
            tilt_y: Some(-20.6),
            ..motion(0.5, 0.5, "pen")
        };

        process_input_event(&h.state, pen).await;

        assert!(
            h.mouse.frames().is_empty(),
            "pen input never touches the mouse"
        );
        let frames = h.pen.frames();
        assert_eq!(frames.len(), 3, "two warm-up frames then the contact");
        assert_eq!(
            frames[2],
            [
                (Position::X.into(), 16384),
                (Position::Y.into(), 16384),
                (Digi::Pressure.into(), 2048),
                (Digi::TiltX.into(), 10),
                (Digi::TiltY.into(), -21),
                (DigiKey::Stylus.into(), 0),
                (DigiKey::Stylus2.into(), 0),
                (DigiKey::Pen.into(), 1),
                (DigiKey::Touch.into(), 1),
            ]
        );

        // Warm-up happens once; the next motion is a single frame.
        process_input_event(&h.state, motion(0.25, 0.25, "pen")).await;
        assert_eq!(h.pen.frames().len(), 4);
    }

    #[tokio::test]
    async fn pen_tip_release_zeroes_pressure_and_touch() {
        let h = harness(SCALED_MONITOR, &[SCALED_OUTPUT]);

        process_input_event(&h.state, button(0.5, 0.5, "pen", 0, 1)).await;
        process_input_event(&h.state, button(0.5, 0.5, "pen", 0, 0)).await;

        let release = h.pen.frames().pop().expect("release frame");
        assert!(release.contains(&(Digi::Pressure.into(), 0)));
        assert!(release.contains(&(DigiKey::Touch.into(), 0)));
        assert!(release.contains(&(DigiKey::Pen.into(), 0)));
        assert!(!h.state.pen_contact_state.lock().unwrap().in_contact);
    }

    #[tokio::test]
    async fn batch_of_motions_is_applied_in_order_and_keeps_the_last_position() {
        let h = harness(SCALED_MONITOR, &[SCALED_OUTPUT]);
        let batch = InputPayload::Batch(
            [0.1, 0.9, 0.3, 0.7]
                .into_iter()
                .map(|x| motion(x, 0.0, "mouse"))
                .collect(),
        );

        let response = input_handler(State(h.state.clone()), HeaderMap::new(), Json(batch))
            .await
            .into_response();

        assert_eq!(response.status(), axum::http::StatusCode::OK);

        assert_eq!(
            mouse_positions(&h),
            [(3277, 0), (29490, 0), (9830, 0), (22937, 0),]
        );
    }

    #[tokio::test]
    async fn disabled_pointer_drops_every_event() {
        let h = harness(SCALED_MONITOR, &[SCALED_OUTPUT]);
        h.state.pointer_enabled.store(false, Ordering::Relaxed);

        let response = input_handler(
            State(h.state.clone()),
            HeaderMap::new(),
            Json(InputPayload::Single(motion(0.5, 0.5, "mouse"))),
        )
        .await
        .into_response();

        // Input is dropped by design, so the viewer never retries it.
        assert_eq!(response.status(), axum::http::StatusCode::OK);

        assert!(h.mouse.frames().is_empty());
        assert!(h.pen.frames().is_empty());
    }

    #[tokio::test]
    async fn pinned_window_target_offsets_both_devices_into_the_window() {
        let outputs = [SCALED_OUTPUT, Rect::new(2752, 0, 1920, 1080)];
        let h = harness(SCALED_MONITOR, &outputs);
        {
            let mut windows = h.watcher.windows.lock().unwrap();
            windows.insert(
                "editor".to_string(),
                tracked("editor", Rect::new(100, 200, 1280, 720)),
            );
        }
        assert!(h.watcher.select_window("editor"));

        process_input_event(&h.state, motion(0.0, 0.0, "mouse")).await;
        process_input_event(&h.state, button(1.0, 1.0, "mouse", 0, 1)).await;
        process_input_event(&h.state, motion(0.5, 0.5, "pen")).await;

        assert_eq!(mouse_positions(&h), [(701, 5689), (9679, 26168)]);
        let pen_frame = h.pen.frames().pop().expect("pen frame");
        assert!(pen_frame.contains(&(Position::X.into(), 5190)));
        assert!(pen_frame.contains(&(Position::Y.into(), 15928)));
    }

    #[tokio::test]
    async fn shared_source_mode_maps_back_onto_the_monitor() {
        let h = harness(SCALED_MONITOR, &[SCALED_OUTPUT]);
        {
            let mut windows = h.watcher.windows.lock().unwrap();
            windows.insert("editor".to_string(), tracked("editor", SCALED_OUTPUT));
        }
        assert!(h.watcher.select_window("editor"));
        h.watcher.select_shared_source();

        process_input_event(&h.state, motion(0.5, 0.5, "mouse")).await;

        assert_eq!(mouse_positions(&h), [(16384, 16384)]);
    }

    #[tokio::test]
    async fn window_share_without_a_target_stretches_over_the_layout() {
        let window_share = StreamGeometry {
            size: (1280, 720),
            position: None,
            is_window: true,
        };
        let h = harness(window_share, &[SCALED_OUTPUT]);

        process_input_event(&h.state, motion(0.5, 0.5, "mouse")).await;

        assert_eq!(mouse_positions(&h), [(16384, 16384)]);
    }

    #[tokio::test]
    async fn layout_without_outputs_falls_back_to_the_advertised_size() {
        let h = harness(SCALED_MONITOR, &[]);

        process_input_event(&h.state, motion(1.0, 1.0, "mouse")).await;

        assert_eq!(mouse_positions(&h), [(32767, 32767)]);
    }

    #[tokio::test]
    async fn half_reported_outputs_are_ignored_until_their_size_arrives() {
        // The watcher publishes an output as its position and size arrive; a
        // sizeless entry at the same origin must not win over the real one.
        let h = harness(SCALED_MONITOR, &[Rect::new(0, 0, 0, 0), SCALED_OUTPUT]);

        process_input_event(&h.state, motion(0.5, 0.5, "mouse")).await;

        assert_eq!(mouse_positions(&h), [(16384, 16384)]);
    }

    #[tokio::test]
    async fn layout_changes_are_picked_up_without_a_restart() {
        let h = harness(SCALED_MONITOR, &[SCALED_OUTPUT]);
        process_input_event(&h.state, motion(0.5, 0.5, "mouse")).await;

        // A second output appears to the right; the monitor share now starts at
        // the same place but the device space is wider.
        *h.state.outputs.lock().unwrap() = vec![SCALED_OUTPUT, Rect::new(2752, 0, 1920, 1080)];
        process_input_event(&h.state, motion(0.5, 0.5, "mouse")).await;

        let positions = mouse_positions(&h);
        assert_eq!(positions[0], (16384, 16384));
        // (1376, 576) logical is the center of the first output in a 4672-wide layout.
        assert_eq!(positions[1], (9651, 16384));
    }

    #[tokio::test]
    async fn pen_discontinuity_emits_a_lift_before_resuming() {
        let h = harness(SCALED_MONITOR, &[SCALED_OUTPUT]);
        process_input_event(&h.state, button(0.1, 0.1, "pen", 0, 1)).await;
        {
            let mut contact = h.state.pen_contact_state.lock().unwrap();
            contact.last_event_at = Some(Instant::now() - Duration::from_millis(100));
        }
        let far = InputEvent {
            pressure: Some(0.8),
            ..motion(0.95, 0.95, "pen")
        };

        process_input_event(&h.state, far).await;

        let frames = h.pen.frames();
        let lift = frames[frames.len() - 2].clone();
        let resume = frames[frames.len() - 1].clone();
        assert!(lift.contains(&(DigiKey::Touch.into(), 0)));
        assert!(lift.contains(&(Digi::Pressure.into(), 0)));
        assert!(resume.contains(&(DigiKey::Touch.into(), 1)));
        assert!(resume.contains(&(Digi::Pressure.into(), 3276)));
        let _ = PenContactState::default();
    }

    #[test]
    fn detects_pen_event_only_for_pen_pointer_type() {
        let pen = InputEvent {
            pointer_type: Some("pen".to_string()),
            ..event_with_pressure_and_tilt(None, None, None)
        };
        let mouse = InputEvent {
            pointer_type: Some("mouse".to_string()),
            ..event_with_pressure_and_tilt(None, None, None)
        };
        let none = InputEvent {
            pointer_type: None,
            ..event_with_pressure_and_tilt(None, None, None)
        };

        assert!(is_pen_event(&pen));
        assert!(!is_pen_event(&mouse));
        assert!(!is_pen_event(&none));
    }

    #[test]
    fn pressure_value_is_clamped_and_scaled() {
        let low = event_with_pressure_and_tilt(Some(-1.0), None, None);
        let mid = event_with_pressure_and_tilt(Some(0.5), None, None);
        let high = event_with_pressure_and_tilt(Some(2.0), None, None);
        let missing = event_with_pressure_and_tilt(None, None, None);

        assert_eq!(pressure_value(&low), 0);
        assert_eq!(pressure_value(&missing), 0);
        assert_eq!(pressure_value(&mid), 2048);
        assert_eq!(pressure_value(&high), 4095);
    }

    #[test]
    fn tilt_value_is_rounded_and_clamped() {
        assert_eq!(tilt_value(None), 0);
        assert_eq!(tilt_value(Some(12.6)), 13);
        assert_eq!(tilt_value(Some(-12.6)), -13);
        assert_eq!(tilt_value(Some(999.0)), 90);
        assert_eq!(tilt_value(Some(-999.0)), -90);
    }

    #[test]
    fn pen_tip_button_down_without_pressure_does_not_create_contact() {
        let press_event = button(0.4, 0.6, "pen", 0, 1);
        let no_pressure = InputEvent {
            pressure: Some(0.0),
            ..press_event
        };

        let pressure = pressure_value(&no_pressure);
        let pressure_or_touch = if no_pressure.button == Some(0) {
            if no_pressure.state == Some(0) {
                0
            } else if pressure > 0 {
                1
            } else {
                0
            }
        } else if pressure > 0 {
            1
        } else {
            0
        };

        assert_eq!(pressure, 0);
        assert_eq!(pressure_or_touch, 0);
    }

    #[test]
    fn discontinuity_detector_requires_contact_gap_and_large_jump() {
        let now = Instant::now();

        assert!(!should_force_pen_lift(
            false,
            100,
            100,
            Some(now),
            2000,
            2000,
            1000,
            now
        ));
        assert!(!should_force_pen_lift(
            true, 100, 100, None, 2000, 2000, 1000, now
        ));
        assert!(!should_force_pen_lift(
            true,
            100,
            100,
            Some(now),
            2000,
            2000,
            1000,
            now
        ));
        assert!(!should_force_pen_lift(
            true,
            100,
            100,
            Some(now - Duration::from_millis(PEN_DISCONTINUITY_GAP_MS + 5)),
            150,
            150,
            1000,
            now
        ));

        assert!(should_force_pen_lift(
            true,
            100,
            100,
            Some(now - Duration::from_millis(PEN_DISCONTINUITY_GAP_MS + 5)),
            5000,
            5000,
            1000,
            now
        ));
    }
}
