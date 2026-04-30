#[derive(Clone)]
pub struct AppState {
    pub _gst_port: u16,
    pub device: std::sync::Arc<tokio::sync::Mutex<uinput::Device>>,
    pub width: f64,
    pub height: f64,
    pub is_window: bool,
    pub stream_position: Option<(i32, i32)>,
    pub active_geometry: std::sync::Arc<std::sync::Mutex<Option<crate::app::window_watcher::WindowGeometry>>>,
    pub screen_size: std::sync::Arc<std::sync::Mutex<(i32, i32)>>,
}

#[derive(serde::Deserialize)]
pub struct InputEvent {
    pub event_type: String,
    pub x: f64,
    pub y: f64,
    pub button: Option<u32>,
    pub state: Option<u32>,
}

pub async fn input_handler(
    axum::extract::State(state): axum::extract::State<AppState>,
    axum::extract::Json(event): axum::extract::Json<InputEvent>,
) -> impl axum::response::IntoResponse {
    let screen_sz = *state.screen_size.lock().unwrap();
    
    // We created uinput with max = 32767
    let max_val = 32767.0;
    
    let screen_w = if screen_sz.0 > 0 { screen_sz.0 as f64 } else { state.width };
    let screen_h = if screen_sz.1 > 0 { screen_sz.1 as f64 } else { state.height };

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
        "Received input: type={}, x={}, y={}, btn={:?}, st={:?} | mapped to abs_x={}, abs_y={}",
        event.event_type,
        event.x,
        event.y,
        event.button,
        event.state,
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
        _ => {}
    }
    axum::http::StatusCode::OK
}

use axum::response::Html;
use tokio::fs;

pub async fn viewer_handler() -> Result<Html<String>, axum::http::StatusCode> {
    match fs::read_to_string("viewer.html").await {
        Ok(content) => Ok(Html(content)),
        Err(_) => Err(axum::http::StatusCode::NOT_FOUND),
    }
}

pub fn start_raw_video_proxy(gst_port: u16) -> u16 {
    let listener = std::net::TcpListener::bind("0.0.0.0:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for client in listener.incoming() {
            if let Ok(mut client_stream) = client {
                std::thread::spawn(move || {
                    use std::io::{Read, Write};
                    let mut buf = [0; 1024];
                    let _ = client_stream.read(&mut buf);
                    let header = "HTTP/1.0 200 OK
Content-Type: multipart/x-mixed-replace; boundary=ThisRandomString
Cache-Control: no-cache, private
Pragma: no-cache
Access-Control-Allow-Origin: *

";
                    if client_stream.write_all(header.as_bytes()).is_err() {
                        return;
                    }
                    if let Ok(mut gst_stream) =
                        std::net::TcpStream::connect(("127.0.0.1", gst_port))
                    {
                        let _ = std::io::copy(&mut gst_stream, &mut client_stream);
                    }
                });
            }
        }
    });
    port
}

pub fn start_axum_server(
    state: AppState,
    shutdown_rx: std::sync::mpsc::Receiver<()>,
) -> (std::thread::JoinHandle<()>, u16) {
    let (port_tx, port_rx) = std::sync::mpsc::channel();
    let handle = std::thread::spawn(move || {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async move {
            let app = axum::Router::new()
                .route("/input", axum::routing::post(input_handler))
                .route("/viewer.html", axum::routing::get(viewer_handler))
                .route("/", axum::routing::get(viewer_handler))
                .layer(tower_http::cors::CorsLayer::permissive())
                .with_state(state);
            let axum_listener = tokio::net::TcpListener::bind("0.0.0.0:0").await.unwrap();
            let app_port = axum_listener.local_addr().unwrap().port();
            let _ = port_tx.send(app_port);
            axum::serve(axum_listener, app)
                .with_graceful_shutdown(async move {
                    let _ = shutdown_rx.recv();
                })
                .await
                .unwrap();
        });
    });
    let port = port_rx.recv().unwrap();
    (handle, port)
}
