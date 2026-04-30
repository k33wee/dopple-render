use axum::response::Html;
use tokio::fs;

pub async fn viewer_handler() -> Result<Html<String>, axum::http::StatusCode> {
    match fs::read_to_string("viewer.html").await {
        Ok(content) => Ok(Html(content)),
        Err(_) => Err(axum::http::StatusCode::NOT_FOUND),
    }
}
