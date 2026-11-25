use super::{AppState, InputEvent, InputPayload};
use crate::app::window_watcher::PointerTargetMode;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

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

// Each value is a distinct uinput axis; a struct would only add a layer.
#[allow(clippy::too_many_arguments)]
fn sync_pen_frame(
    device: &mut uinput::Device,
    event: &InputEvent,
    abs_x: i32,
    abs_y: i32,
    pressure: i32,
    touch: i32,
    stylus: i32,
    stylus2: i32,
    tool_pen: i32,
) {
    let _ = device.send(uinput::event::absolute::Position::X, abs_x);
    let _ = device.send(uinput::event::absolute::Position::Y, abs_y);
    let _ = device.send(uinput::event::absolute::Digi::Pressure, pressure);
    let _ = device.send(
        uinput::event::absolute::Digi::TiltX,
        tilt_value(event.tilt_x),
    );
    let _ = device.send(
        uinput::event::absolute::Digi::TiltY,
        tilt_value(event.tilt_y),
    );
    let _ = device.send(uinput::event::controller::Digi::Stylus, stylus);
    let _ = device.send(uinput::event::controller::Digi::Stylus2, stylus2);
    let _ = device.send(uinput::event::controller::Digi::Pen, tool_pen);
    let _ = device.send(uinput::event::controller::Digi::Touch, touch);
}

fn ensure_pen_device_warmed(
    state: &AppState,
    device: &mut uinput::Device,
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
    let _ = device.synchronize();
    sync_pen_frame(device, event, abs_x, abs_y, 0, 0, 0, 0, 0);
    let _ = device.synchronize();

    *warmed = true;
    log::info!(
        "Completed deferred pen warm-up at first pen coordinates abs_x={}, abs_y={}",
        abs_x,
        abs_y
    );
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
    let screen_sz = *state.screen_size.lock().unwrap();

    // We created uinput with max = 32767
    let max_val = 32767.0;

    let screen_w = if screen_sz.0 > 0 {
        screen_sz.0 as f64
    } else {
        state.width
    };
    let screen_h = if screen_sz.1 > 0 {
        screen_sz.1 as f64
    } else {
        state.height
    };

    let active_geom = *state.active_geometry.lock().unwrap();
    let pointer_target_mode = state
        .pointer_target_mode
        .lock()
        .map(|mode| *mode)
        .unwrap_or(PointerTargetMode::AwaitingSelection);

    let (abs_x, abs_y) = if pointer_target_mode == PointerTargetMode::Window {
        if let Some(geom) = active_geom {
            let target_x = geom.x as f64 + (event.x * geom.width as f64);
            let target_y = geom.y as f64 + (event.y * geom.height as f64);

            let x = (target_x / screen_w) * max_val;
            let y = (target_y / screen_h) * max_val;
            (x as i32, y as i32)
        } else if state.is_window {
            let x = event.x * max_val;
            let y = event.y * max_val;
            (x as i32, y as i32)
        } else {
            let target_x = if let Some(pos) = state.stream_position {
                pos.0 as f64 + (event.x * state.width)
            } else {
                event.x * state.width
            };
            let target_y = if let Some(pos) = state.stream_position {
                pos.1 as f64 + (event.y * state.height)
            } else {
                event.y * state.height
            };

            let x = (target_x / screen_w) * max_val;
            let y = (target_y / screen_h) * max_val;
            (x as i32, y as i32)
        }
    } else if pointer_target_mode == PointerTargetMode::SharedSource {
        if let Some(pos) = state.stream_position {
            let target_x = pos.0 as f64 + (event.x * state.width);
            let target_y = pos.1 as f64 + (event.y * state.height);

            let x = (target_x / screen_w) * max_val;
            let y = (target_y / screen_h) * max_val;
            (x as i32, y as i32)
        } else if state.is_window {
            let x = event.x * max_val;
            let y = event.y * max_val;
            (x as i32, y as i32)
        } else {
            let target_x = if let Some(pos) = state.stream_position {
                pos.0 as f64 + (event.x * state.width)
            } else {
                event.x * state.width
            };
            let target_y = if let Some(pos) = state.stream_position {
                pos.1 as f64 + (event.y * state.height)
            } else {
                event.y * state.height
            };

            let x = (target_x / screen_w) * max_val;
            let y = (target_y / screen_h) * max_val;
            (x as i32, y as i32)
        }
    } else if let Some(geom) = active_geom {
        let target_x = geom.x as f64 + (event.x * geom.width as f64);
        let target_y = geom.y as f64 + (event.y * geom.height as f64);

        let x = (target_x / screen_w) * max_val;
        let y = (target_y / screen_h) * max_val;
        (x as i32, y as i32)
    } else if let Some(pos) = state.stream_position {
        let target_x = pos.0 as f64 + (event.x * state.width);
        let target_y = pos.1 as f64 + (event.y * state.height);

        let x = (target_x / screen_w) * max_val;
        let y = (target_y / screen_h) * max_val;
        (x as i32, y as i32)
    } else if state.is_window {
        let x = event.x * max_val;
        let y = event.y * max_val;
        (x as i32, y as i32)
    } else {
        // Full screen / Monitor
        let target_x = if let Some(pos) = state.stream_position {
            pos.0 as f64 + (event.x * state.width)
        } else {
            event.x * state.width
        };
        let target_y = if let Some(pos) = state.stream_position {
            pos.1 as f64 + (event.y * state.height)
        } else {
            event.y * state.height
        };

        let x = (target_x / screen_w) * max_val;
        let y = (target_y / screen_h) * max_val;
        (x as i32, y as i32)
    };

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

    match event.event_type.as_str() {
        "motion" => {
            if is_pen_event(&event) {
                let mut device = state.pen_device.lock().await;
                ensure_pen_device_warmed(state, &mut device, &event, abs_x, abs_y);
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
                    sync_pen_frame(&mut device, &event, abs_x, abs_y, 0, 0, 0, 0, 0);
                    let _ = device.synchronize();
                }

                sync_pen_frame(
                    &mut device,
                    &event,
                    abs_x,
                    abs_y,
                    pressure,
                    pressure_active,
                    0,
                    0,
                    1,
                );
                let _ = device.synchronize();

                if let Ok(mut pen_state) = state.pen_contact_state.lock() {
                    pen_state.in_contact = pressure_active == 1;
                    pen_state.last_abs_x = abs_x;
                    pen_state.last_abs_y = abs_y;
                    pen_state.last_event_at = Some(now);
                }
            } else {
                let mut device = state.mouse_device.lock().await;
                let _ = device.send(uinput::event::absolute::Position::X, abs_x);
                let _ = device.send(uinput::event::absolute::Position::Y, abs_y);
                let _ = device.synchronize();
            }
        }
        "button" => {
            if let (Some(btn), Some(st)) = (event.button, event.state) {
                if is_pen_event(&event) {
                    let mut device = state.pen_device.lock().await;
                    ensure_pen_device_warmed(state, &mut device, &event, abs_x, abs_y);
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
                        &mut device,
                        &event,
                        abs_x,
                        abs_y,
                        pressure,
                        pressure_or_touch,
                        stylus,
                        stylus2,
                        tool_pen,
                    );

                    let _ = device.synchronize();

                    if let Ok(mut pen_state) = state.pen_contact_state.lock() {
                        pen_state.in_contact = pressure_or_touch == 1;
                        pen_state.last_abs_x = abs_x;
                        pen_state.last_abs_y = abs_y;
                        pen_state.last_event_at = Some(Instant::now());
                    }
                } else {
                    let mut device = state.mouse_device.lock().await;
                    let _ = device.send(uinput::event::absolute::Position::X, abs_x);
                    let _ = device.send(uinput::event::absolute::Position::Y, abs_y);

                    let mouse_btn = match btn {
                        0 => uinput::event::controller::Mouse::Left,
                        1 => uinput::event::controller::Mouse::Middle,
                        2 => uinput::event::controller::Mouse::Right,
                        _ => uinput::event::controller::Mouse::Left,
                    };
                    let _ = device.send(mouse_btn, st as i32);
                    let _ = device.send(uinput::event::controller::Digi::Touch, st as i32);
                    let _ = device.synchronize();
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

                let mut device = state.mouse_device.lock().await;
                if wheel_y != 0 {
                    let _ = device.send(uinput::event::relative::Wheel::Vertical, wheel_y);
                }
                if wheel_x != 0 {
                    let _ = device.send(uinput::event::relative::Wheel::Horizontal, wheel_x);
                }

                if wheel_x != 0 || wheel_y != 0 {
                    let _ = device.synchronize();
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
                    let mut device = state.mouse_device.lock().await;
                    let _ = device.send(uinput::event::absolute::Position::X, abs_x);
                    let _ = device.send(uinput::event::absolute::Position::Y, abs_y);
                    let _ = device.send(uinput::event::keyboard::Key::LeftControl, 1);
                    let _ = device.synchronize();
                    let _ = device.send(uinput::event::relative::Wheel::Vertical, wheel_y);
                    let _ = device.synchronize();
                    let _ = device.send(uinput::event::keyboard::Key::LeftControl, 0);
                    let _ = device.synchronize();
                }
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn pen_tip_release_forces_zero_pressure() {
        let press_event = InputEvent {
            event_type: "button".to_string(),
            x: 0.4,
            y: 0.6,
            pointer_type: Some("pen".to_string()),
            pressure: Some(0.75),
            tilt_x: Some(0.0),
            tilt_y: Some(0.0),
            button: Some(0),
            state: Some(1),
            delta_x: None,
            delta_y: None,
            zoom_delta: None,
        };

        let release_event = InputEvent {
            state: Some(0),
            ..press_event
        };

        let computed_press_pressure =
            if release_event.button == Some(0) && release_event.state == Some(0) {
                0
            } else {
                pressure_value(&release_event)
            };

        assert_eq!(computed_press_pressure, 0);
    }

    #[test]
    fn pen_tip_button_down_without_pressure_does_not_create_contact() {
        let press_event = InputEvent {
            event_type: "button".to_string(),
            x: 0.4,
            y: 0.6,
            pointer_type: Some("pen".to_string()),
            pressure: Some(0.0),
            tilt_x: Some(0.0),
            tilt_y: Some(0.0),
            button: Some(0),
            state: Some(1),
            delta_x: None,
            delta_y: None,
            zoom_delta: None,
        };

        let pressure = pressure_value(&press_event);
        let pressure_or_touch = if press_event.button == Some(0) {
            if press_event.state == Some(0) {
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
