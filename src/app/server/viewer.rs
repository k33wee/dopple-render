use super::AppState;
use axum::extract::Path;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{Html, IntoResponse, Response};
use std::path::PathBuf;
use tokio::io::AsyncReadExt;
use tokio::io::AsyncWriteExt;
use tokio::fs;
use tokio_util::io::ReaderStream;

pub async fn viewer_handler() -> Result<Html<String>, StatusCode> {
    match fs::read_to_string("viewer.html").await {
        Ok(content) => Ok(Html(content)),
        Err(_) => Err(StatusCode::NOT_FOUND),
    }
}

pub async fn viewer_asset_handler(Path(path): Path<String>) -> Result<Response, StatusCode> {
    if path.is_empty() || path.contains("..") || path.contains('\\') {
        return Err(StatusCode::NOT_FOUND);
    }

    let asset_path = PathBuf::from("viewer").join(&path);
    let content = fs::read(&asset_path)
        .await
        .map_err(|_| StatusCode::NOT_FOUND)?;

    let content_type = match asset_path.extension().and_then(|ext| ext.to_str()) {
        Some("css") => "text/css; charset=utf-8",
        Some("js") => "text/javascript; charset=utf-8",
        Some("html") => "text/html; charset=utf-8",
        Some("json") => "application/json; charset=utf-8",
        Some("svg") => "image/svg+xml",
        _ => "application/octet-stream",
    };

    let mut headers = HeaderMap::new();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));

    Ok((headers, content).into_response())
}

pub async fn stream_handler(
    axum::extract::State(state): axum::extract::State<AppState>,
    headers: HeaderMap,
) -> Result<Response, StatusCode> {
    if !state.auth.is_authorized_headers(&headers) {
        return Err(StatusCode::UNAUTHORIZED);
    }

    let mut gst_stream = tokio::net::TcpStream::connect(("127.0.0.1", state.gst_port))
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;

    // Trigger multipart stream from tcpserversink.
    gst_stream
        .write_all(b"GET / HTTP/1.0\r\n\r\n")
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;

    // tcpserversink returns an HTTP-ish header before multipart bytes; consume it
    // so we don't forward nested status lines into the browser response body.
    let mut header_buf = Vec::with_capacity(1024);
    let mut byte = [0u8; 1];
    loop {
        let n = gst_stream
            .read(&mut byte)
            .await
            .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
        if n == 0 {
            return Err(StatusCode::SERVICE_UNAVAILABLE);
        }
        header_buf.push(byte[0]);
        if header_buf.ends_with(b"\r\n\r\n") || header_buf.ends_with(b"\n\n") {
            break;
        }
        if header_buf.len() > 16 * 1024 {
            return Err(StatusCode::SERVICE_UNAVAILABLE);
        }
    }

    let body = axum::body::Body::from_stream(ReaderStream::new(gst_stream));

    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("multipart/x-mixed-replace; boundary=ThisRandomString"),
    );
    headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("no-cache, private"),
    );
    headers.insert(header::PRAGMA, HeaderValue::from_static("no-cache"));

    Ok((StatusCode::OK, headers, body).into_response())
}
