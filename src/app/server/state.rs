use crate::app::server::ServerSecurityMode;
use argon2::Argon2;
use argon2::PasswordVerifier;
use argon2::password_hash::PasswordHash;
use argon2::password_hash::PasswordHasher;
use argon2::password_hash::SaltString;
use axum::http::HeaderMap;
use axum::http::header;
use rand::RngCore;
use rand::rngs::OsRng;
use std::collections::HashMap;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

const SESSION_COOKIE_NAME: &str = "dr_session";
const SESSION_TTL: Duration = Duration::from_secs(8 * 60 * 60);

#[derive(Clone)]
pub struct AppState {
    pub gst_port: u16,
    pub mouse_device: std::sync::Arc<tokio::sync::Mutex<uinput::Device>>,
    pub pen_device: std::sync::Arc<tokio::sync::Mutex<uinput::Device>>,
    pub width: f64,
    pub height: f64,
    pub is_window: bool,
    pub stream_position: Option<(i32, i32)>,
    pub active_geometry:
        std::sync::Arc<std::sync::Mutex<Option<crate::app::window_watcher::WindowGeometry>>>,
    pub screen_size: std::sync::Arc<std::sync::Mutex<(i32, i32)>>,
    pub scroll_remainder: std::sync::Arc<std::sync::Mutex<(f64, f64)>>,
    pub zoom_remainder: std::sync::Arc<std::sync::Mutex<f64>>,
    pub auth: AuthState,
    pub security_mode: ServerSecurityMode,
    pub pointer_enabled: Arc<AtomicBool>,
}

#[derive(Clone)]
pub struct AuthState {
    password_hash: Option<String>,
    sessions: Arc<Mutex<HashMap<String, SystemTime>>>,
}

impl AuthState {
    pub fn new(plaintext_password: Option<String>) -> Result<Self, String> {
        let password_hash = match plaintext_password {
            Some(password) if !password.trim().is_empty() => {
                let salt = SaltString::generate(&mut OsRng);
                let hash = Argon2::default()
                    .hash_password(password.as_bytes(), &salt)
                    .map_err(|e| format!("Failed to hash password: {}", e))?
                    .to_string();
                Some(hash)
            }
            _ => None,
        };

        Ok(Self {
            password_hash,
            sessions: Arc::new(Mutex::new(HashMap::new())),
        })
    }

    pub fn password_required(&self) -> bool {
        self.password_hash.is_some()
    }

    pub fn verify_password(&self, password: &str) -> bool {
        let Some(hash) = &self.password_hash else {
            return true;
        };

        let parsed = match PasswordHash::new(hash) {
            Ok(parsed) => parsed,
            Err(err) => {
                log::error!("Failed to parse stored password hash: {}", err);
                return false;
            }
        };

        Argon2::default()
            .verify_password(password.as_bytes(), &parsed)
            .is_ok()
    }

    pub fn create_session(&self) -> Option<String> {
        if !self.password_required() {
            return None;
        }

        let mut bytes = [0u8; 32];
        OsRng.fill_bytes(&mut bytes);
        let token = bytes_to_hex(&bytes);

        let expires_at = SystemTime::now().checked_add(SESSION_TTL)?;
        self.sessions.lock().ok()?.insert(token.clone(), expires_at);
        Some(token)
    }

    pub fn clear_session(&self, token: &str) {
        if let Ok(mut sessions) = self.sessions.lock() {
            sessions.remove(token);
        }
    }

    pub fn is_authorized_headers(&self, headers: &HeaderMap) -> bool {
        if !self.password_required() {
            return true;
        }

        let Some(token) = session_token_from_headers(headers) else {
            return false;
        };
        self.is_authorized_token(&token)
    }

    pub fn session_token_from_headers(&self, headers: &HeaderMap) -> Option<String> {
        session_token_from_headers(headers)
    }

    fn is_authorized_token(&self, token: &str) -> bool {
        let now = SystemTime::now();
        let Ok(mut sessions) = self.sessions.lock() else {
            return false;
        };

        sessions.retain(|_, expires_at| *expires_at > now);
        sessions.get(token).is_some_and(|expires| *expires > now)
    }
}

fn session_token_from_headers(headers: &HeaderMap) -> Option<String> {
    let cookie_header = headers.get(header::COOKIE)?.to_str().ok()?;
    cookie_header.split(';').find_map(|entry| {
        let mut parts = entry.trim().splitn(2, '=');
        let name = parts.next()?.trim();
        let value = parts.next()?.trim();
        if name == SESSION_COOKIE_NAME && !value.is_empty() {
            Some(value.to_string())
        } else {
            None
        }
    })
}

fn bytes_to_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write;
        let _ = write!(&mut out, "{:02x}", b);
    }
    out
}

pub fn auth_cookie_header(token: &str, secure: bool) -> String {
    let secure_attr = if secure { "; Secure" } else { "" };
    format!(
        "{}={}; Path=/; HttpOnly; SameSite=Lax; Max-Age={}{secure_attr}",
        SESSION_COOKIE_NAME,
        token,
        SESSION_TTL.as_secs()
    )
}

pub fn clear_auth_cookie_header(secure: bool) -> String {
    let secure_attr = if secure { "; Secure" } else { "" };
    format!(
        "{}=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0{secure_attr}",
        SESSION_COOKIE_NAME
    )
}

#[derive(serde::Deserialize)]
pub struct InputEvent {
    pub event_type: String,
    pub x: f64,
    pub y: f64,
    pub pointer_type: Option<String>,
    pub pressure: Option<f64>,
    pub tilt_x: Option<f64>,
    pub tilt_y: Option<f64>,
    pub button: Option<u32>,
    pub state: Option<u32>,
    pub delta_x: Option<f64>,
    pub delta_y: Option<f64>,
    pub zoom_delta: Option<f64>,
}
