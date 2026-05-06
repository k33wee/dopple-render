use super::AppState;
use crate::app::screencast::GstStreamState;
use axum::extract::Path;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{Html, IntoResponse, Response};
use rust_embed::RustEmbed;
use tokio::io::AsyncBufReadExt;
use tokio::time::{Duration, sleep, timeout};
use tokio_util::io::ReaderStream;

const VIEWER_HTML: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/viewer.html"));

#[derive(RustEmbed)]
#[folder = "viewer/"]
struct ViewerAssets;

const GST_CONNECT_RETRIES: usize = 8;
const GST_CONNECT_RETRY_DELAY_MS: u64 = 120;
const GST_INITIAL_BYTES_TIMEOUT_MS: u64 = 3000;
const DEFAULT_MULTIPART_CONTENT_TYPE: &str = "multipart/x-mixed-replace; boundary=ThisRandomString";

#[derive(serde::Serialize)]
pub struct StreamStatusResponse {
    pub state: &'static str,
}

pub async fn viewer_handler() -> Result<Html<String>, StatusCode> {
    Ok(Html(VIEWER_HTML.to_string()))
}

pub async fn viewer_asset_handler(Path(path): Path<String>) -> Result<Response, StatusCode> {
    if path.is_empty() || path.contains("..") || path.contains('\\') {
        return Err(StatusCode::NOT_FOUND);
    }

    let asset = ViewerAssets::get(&path).ok_or(StatusCode::NOT_FOUND)?;
    let content = asset.data;

    let content_type = match std::path::Path::new(&path)
        .extension()
        .and_then(|ext| ext.to_str())
    {
        Some("css") => "text/css; charset=utf-8",
        Some("js") => "text/javascript; charset=utf-8",
        Some("html") => "text/html; charset=utf-8",
        Some("json") => "application/json; charset=utf-8",
        Some("svg") => "image/svg+xml",
        _ => "application/octet-stream",
    };

    let mut headers = HeaderMap::new();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));

    Ok((headers, content.to_vec()).into_response())
}

pub async fn stream_status_handler(
    axum::extract::State(state): axum::extract::State<AppState>,
    headers: HeaderMap,
) -> Result<axum::Json<StreamStatusResponse>, StatusCode> {
    if !state.auth.is_authorized_headers(&headers) {
        return Err(StatusCode::UNAUTHORIZED);
    }

    let state_name = match state.gst_runtime.stream_state() {
        GstStreamState::Running => "running",
        GstStreamState::Unavailable => "unavailable",
        GstStreamState::Stopped => "stopped",
    };

    Ok(axum::Json(StreamStatusResponse { state: state_name }))
}

pub async fn stream_handler(
    axum::extract::State(state): axum::extract::State<AppState>,
    headers: HeaderMap,
) -> Result<Response, StatusCode> {
    log::info!(
        "Handling /stream request for gst_port={} runtime_state={:?}",
        state.gst_port,
        state.gst_runtime.stream_state()
    );

    if !state.auth.is_authorized_headers(&headers) {
        return Err(StatusCode::UNAUTHORIZED);
    }

    if state.gst_runtime.stream_state() == GstStreamState::Stopped {
        return Err(StatusCode::GONE);
    }

    let gst_stream = match connect_gst_stream_with_retry(state.gst_port).await {
        Ok(stream) => stream,
        Err(_) => {
            let restart_hint = state.gst_runtime.restart().err().unwrap_or_else(|| {
                "stream unavailable; restart mirroring to allocate a fresh PipeWire remote"
                    .to_string()
            });
            log::error!(
                "Local gst stream on port {} is unavailable. {}. gst stderr: {}",
                state.gst_port,
                restart_hint,
                state.gst_runtime.stderr_summary()
            );
            return Err(StatusCode::SERVICE_UNAVAILABLE);
        }
    };

    log::info!(
        "Connected /stream request to local gst port {}",
        state.gst_port
    );

    let mut stream_reader = tokio::io::BufReader::new(gst_stream);
    let mut proxied_content_type = DEFAULT_MULTIPART_CONTENT_TYPE.to_string();

    // Some pipelines may prepend an HTTP status header, while others emit
    // multipart bytes directly. Strip only when an HTTP preamble is present.
    let prefix = timeout(
        Duration::from_millis(GST_INITIAL_BYTES_TIMEOUT_MS),
        stream_reader.fill_buf(),
    )
    .await
    .map_err(|_| {
        log::error!(
            "Connected to gst port {} but no initial stream bytes arrived within {}ms. gst stderr: {}",
            state.gst_port,
            GST_INITIAL_BYTES_TIMEOUT_MS,
            state.gst_runtime.stderr_summary()
        );
        StatusCode::SERVICE_UNAVAILABLE
    })?
    .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;

    log::info!(
        "Received initial stream bytes from gst port {} ({} bytes buffered)",
        state.gst_port,
        prefix.len()
    );

    if prefix.starts_with(b"HTTP/") {
        let mut total_header_bytes = 0usize;
        loop {
            let mut line = Vec::new();
            let n = stream_reader
                .read_until(b'\n', &mut line)
                .await
                .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
            if n == 0 {
                return Err(StatusCode::SERVICE_UNAVAILABLE);
            }

            total_header_bytes += n;
            if total_header_bytes > 16 * 1024 {
                return Err(StatusCode::SERVICE_UNAVAILABLE);
            }

            let line_str = String::from_utf8_lossy(&line);
            let line_trim = line_str.trim();
            let lower = line_trim.to_ascii_lowercase();
            if lower.starts_with("content-type:") {
                let value = line_trim
                    .split_once(':')
                    .map(|(_, v)| v.trim())
                    .unwrap_or(DEFAULT_MULTIPART_CONTENT_TYPE);
                if !value.is_empty() {
                    proxied_content_type = value.to_string();
                }
            }

            if line == b"\n" || line == b"\r\n" {
                break;
            }
        }
    }

    let body = axum::body::Body::from_stream(ReaderStream::new(stream_reader));

    let mut headers = HeaderMap::new();
    let content_type = HeaderValue::from_str(&proxied_content_type)
        .unwrap_or_else(|_| HeaderValue::from_static(DEFAULT_MULTIPART_CONTENT_TYPE));
    headers.insert(header::CONTENT_TYPE, content_type);
    headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("no-store, no-cache, must-revalidate, private"),
    );
    headers.insert(header::PRAGMA, HeaderValue::from_static("no-cache"));

    Ok((StatusCode::OK, headers, body).into_response())
}

async fn connect_gst_stream_with_retry(gst_port: u16) -> Result<tokio::net::TcpStream, StatusCode> {
    for attempt in 0..GST_CONNECT_RETRIES {
        match tokio::net::TcpStream::connect(("127.0.0.1", gst_port)).await {
            Ok(stream) => return Ok(stream),
            Err(err) => {
                if attempt + 1 == GST_CONNECT_RETRIES {
                    log::error!(
                        "Failed to connect to local gst stream on port {} after {} attempts: {}",
                        gst_port,
                        GST_CONNECT_RETRIES,
                        err
                    );
                    return Err(StatusCode::SERVICE_UNAVAILABLE);
                }

                sleep(Duration::from_millis(GST_CONNECT_RETRY_DELAY_MS)).await;
            }
        }
    }

    Err(StatusCode::SERVICE_UNAVAILABLE)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::to_bytes;

    #[tokio::test]
    async fn viewer_handler_returns_embedded_html() {
        let html = viewer_handler().await.expect("viewer html").0;
        assert!(html.contains("<title>Dopple Render</title>"));
        assert!(html.contains("/viewer-assets/main.js"));
        assert!(html.contains("id=\"auth-overlay\""));
    }

    #[tokio::test]
    async fn viewer_asset_handler_serves_js_with_expected_content_type() {
        let response = viewer_asset_handler(Path("main.js".to_string()))
            .await
            .expect("asset response");

        assert_eq!(response.status(), StatusCode::OK);
        let headers = response.headers();
        assert_eq!(
            headers
                .get(header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok()),
            Some("text/javascript; charset=utf-8")
        );

        let body = to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("body bytes");
        assert!(!body.is_empty());
    }

    #[tokio::test]
    async fn viewer_asset_handler_serves_css_with_expected_content_type() {
        let response = viewer_asset_handler(Path("styles.css".to_string()))
            .await
            .expect("asset response");

        assert_eq!(response.status(), StatusCode::OK);
        let headers = response.headers();
        assert_eq!(
            headers
                .get(header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok()),
            Some("text/css; charset=utf-8")
        );
    }

    #[tokio::test]
    async fn viewer_asset_handler_blocks_invalid_paths() {
        let dotdot = viewer_asset_handler(Path("../secrets".to_string())).await;
        let backslash = viewer_asset_handler(Path("..\\secrets".to_string())).await;
        let missing = viewer_asset_handler(Path("does-not-exist.js".to_string())).await;

        assert!(matches!(dotdot, Err(StatusCode::NOT_FOUND)));
        assert!(matches!(backslash, Err(StatusCode::NOT_FOUND)));
        assert!(matches!(missing, Err(StatusCode::NOT_FOUND)));
    }
}
