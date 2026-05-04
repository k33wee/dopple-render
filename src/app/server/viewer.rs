use axum::extract::Path;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{Html, IntoResponse, Response};
use std::path::PathBuf;
use tokio::fs;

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
