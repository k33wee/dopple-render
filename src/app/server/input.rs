use super::{AppState, InputEvent};

pub async fn input_handler(
    axum::extract::State(state): axum::extract::State<AppState>,
    axum::extract::Json(event): axum::extract::Json<InputEvent>,
) -> impl axum::response::IntoResponse {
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

    let (abs_x, abs_y) = if state.is_window {
        let active_geom = *state.active_geometry.lock().unwrap();
        if let Some(geom) = active_geom {
            let target_x = geom.x as f64 + (event.x * geom.width as f64);
            let target_y = geom.y as f64 + (event.y * geom.height as f64);

            let x = (target_x / screen_w) * max_val;
            let y = (target_y / screen_h) * max_val;
            (x as i32, y as i32)
        } else {
            let x = event.x * max_val;
            let y = event.y * max_val;
            (x as i32, y as i32)
        }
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
        "Received input: type={}, ptr={:?}, pressure={:?}, tilt_x={:?}, tilt_y={:?}, x={}, y={}, btn={:?}, st={:?}, dx={:?}, dy={:?} | mapped to abs_x={}, abs_y={}",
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
        abs_x,
        abs_y
    );

    let mut device = state.device.lock().await;

    match event.event_type.as_str() {
        "motion" => {
            let _ = device.send(uinput::event::absolute::Position::X, abs_x);
            let _ = device.send(uinput::event::absolute::Position::Y, abs_y);
            let _ = device.synchronize();
        }
        "button" => {
            let _ = device.send(uinput::event::absolute::Position::X, abs_x);
            let _ = device.send(uinput::event::absolute::Position::Y, abs_y);

            if let (Some(btn), Some(st)) = (event.button, event.state) {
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
                let mut rem = state.scroll_remainder.lock().unwrap();
                rem.0 += -dx * wheel_scale;
                rem.1 += -dy * wheel_scale;

                let wheel_x = rem.0.trunc() as i32;
                let wheel_y = rem.1.trunc() as i32;

                rem.0 -= wheel_x as f64;
                rem.1 -= wheel_y as f64;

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
        _ => {}
    }
    axum::http::StatusCode::OK
}
