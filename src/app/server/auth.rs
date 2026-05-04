use super::{AppState, ServerSecurityMode, auth_cookie_header, clear_auth_cookie_header};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::IntoResponse;

#[derive(serde::Serialize)]
pub struct AuthStatusResponse {
    pub password_required: bool,
    pub authorized: bool,
}

#[derive(serde::Deserialize)]
pub struct LoginRequest {
    pub password: String,
}

#[derive(serde::Serialize)]
pub struct LoginResponse {
    pub success: bool,
}

pub async fn auth_status_handler(
    axum::extract::State(state): axum::extract::State<AppState>,
    headers: HeaderMap,
) -> impl IntoResponse {
    let response = AuthStatusResponse {
        password_required: state.auth.password_required(),
        authorized: state.auth.is_authorized_headers(&headers),
    };
    (StatusCode::OK, axum::Json(response))
}

pub async fn auth_login_handler(
    axum::extract::State(state): axum::extract::State<AppState>,
    axum::extract::Json(payload): axum::extract::Json<LoginRequest>,
) -> impl IntoResponse {
    if !state.auth.password_required() {
        return (StatusCode::OK, axum::Json(LoginResponse { success: true })).into_response();
    }

    if !state.auth.verify_password(&payload.password) {
        return (
            StatusCode::UNAUTHORIZED,
            axum::Json(LoginResponse { success: false }),
        )
            .into_response();
    }

    let Some(token) = state.auth.create_session() else {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            axum::Json(LoginResponse { success: false }),
        )
            .into_response();
    };

    let secure_cookie = matches!(state.security_mode, ServerSecurityMode::SecureLanTls);
    let cookie = auth_cookie_header(&token, secure_cookie);

    let mut headers = HeaderMap::new();
    let cookie_value = match HeaderValue::from_str(&cookie) {
        Ok(value) => value,
        Err(err) => {
            log::error!("Failed to build Set-Cookie header: {}", err);
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                axum::Json(LoginResponse { success: false }),
            )
                .into_response();
        }
    };
    headers.insert(header::SET_COOKIE, cookie_value);

    (
        StatusCode::OK,
        headers,
        axum::Json(LoginResponse { success: true }),
    )
        .into_response()
}

pub async fn auth_logout_handler(
    axum::extract::State(state): axum::extract::State<AppState>,
    headers: HeaderMap,
) -> impl IntoResponse {
    if let Some(token) = state.auth.session_token_from_headers(&headers) {
        state.auth.clear_session(&token);
    }

    let secure_cookie = matches!(state.security_mode, ServerSecurityMode::SecureLanTls);
    let cookie = clear_auth_cookie_header(secure_cookie);

    let mut resp_headers = HeaderMap::new();
    if let Ok(value) = HeaderValue::from_str(&cookie) {
        resp_headers.insert(header::SET_COOKIE, value);
    }

    (StatusCode::NO_CONTENT, resp_headers).into_response()
}
