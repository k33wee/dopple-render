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
use std::time::{Duration, Instant, SystemTime};

const SESSION_COOKIE_NAME: &str = "dr_session";
const SESSION_TTL: Duration = Duration::from_secs(8 * 60 * 60);

#[derive(Clone)]
pub struct AppState {
    pub gst_port: u16,
    pub gst_runtime: crate::app::screencast::GstRuntime,
    pub mouse_device: std::sync::Arc<tokio::sync::Mutex<uinput::Device>>,
    pub pen_device: std::sync::Arc<tokio::sync::Mutex<uinput::Device>>,
    pub width: f64,
    pub height: f64,
    pub is_window: bool,
    pub stream_position: Option<(i32, i32)>,
    pub active_geometry:
        std::sync::Arc<std::sync::Mutex<Option<crate::app::window_watcher::WindowGeometry>>>,
    pub pointer_target_mode:
        std::sync::Arc<std::sync::Mutex<crate::app::window_watcher::PointerTargetMode>>,
    pub screen_size: std::sync::Arc<std::sync::Mutex<(i32, i32)>>,
    pub scroll_remainder: std::sync::Arc<std::sync::Mutex<(f64, f64)>>,
    pub zoom_remainder: std::sync::Arc<std::sync::Mutex<f64>>,
    pub pen_contact_state: std::sync::Arc<std::sync::Mutex<PenContactState>>,
    pub pen_warmup_done: std::sync::Arc<std::sync::Mutex<bool>>,
    pub auth: AuthState,
    pub security_mode: ServerSecurityMode,
    pub pointer_enabled: Arc<AtomicBool>,
}

#[derive(Debug, Clone)]
pub struct PenContactState {
    pub in_contact: bool,
    pub last_abs_x: i32,
    pub last_abs_y: i32,
    pub last_event_at: Option<Instant>,
}

impl Default for PenContactState {
    fn default() -> Self {
        Self {
            in_contact: false,
            last_abs_x: 0,
            last_abs_y: 0,
            last_event_at: None,
        }
    }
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

#[derive(Debug, Clone, serde::Deserialize)]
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

#[derive(serde::Deserialize)]
#[serde(untagged)]
pub enum InputPayload {
    Single(InputEvent),
    Batch(Vec<InputEvent>),
}

impl InputPayload {
    pub fn into_events(self) -> Vec<InputEvent> {
        match self {
            InputPayload::Single(event) => vec![event],
            InputPayload::Batch(events) => events,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cookie_headers(value: &str) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert(header::COOKIE, value.parse().unwrap());
        headers
    }

    #[test]
    fn auth_state_without_password_allows_access_and_no_session_creation() {
        let auth = AuthState::new(None).expect("auth state");
        assert!(!auth.password_required());
        assert!(auth.verify_password("anything"));
        assert!(auth.create_session().is_none());
        assert!(auth.is_authorized_headers(&HeaderMap::new()));
    }

    #[test]
    fn auth_state_with_password_requires_valid_credentials_and_session() {
        let auth = AuthState::new(Some("secret-pass".to_string())).expect("auth state");

        assert!(auth.password_required());
        assert!(auth.verify_password("secret-pass"));
        assert!(!auth.verify_password("wrong-pass"));
        assert!(!auth.is_authorized_headers(&HeaderMap::new()));

        let token = auth.create_session().expect("session token");
        let headers = cookie_headers(&format!("dr_session={token}"));
        assert!(auth.is_authorized_headers(&headers));

        auth.clear_session(&token);
        assert!(!auth.is_authorized_headers(&headers));
    }

    #[test]
    fn create_session_returns_hex_token_of_expected_size() {
        let auth = AuthState::new(Some("pw".to_string())).expect("auth state");
        let token = auth.create_session().expect("session token");
        assert_eq!(token.len(), 64);
        assert!(
            token
                .chars()
                .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
        );
    }

    #[test]
    fn authorization_rejects_wrong_cookie_name() {
        let auth = AuthState::new(Some("pw".to_string())).expect("auth state");
        let mut headers = HeaderMap::new();
        headers.insert(header::COOKIE, "other_cookie=abc".parse().unwrap());
        assert!(!auth.is_authorized_headers(&headers));
    }

    #[test]
    fn verify_password_fails_for_invalid_stored_hash() {
        let auth = AuthState {
            password_hash: Some("not-a-valid-argon2-hash".to_string()),
            sessions: Arc::new(Mutex::new(HashMap::new())),
        };
        assert!(!auth.verify_password("pw"));
    }

    #[test]
    fn session_token_parsing_works_with_multi_cookie_header() {
        let auth = AuthState::new(Some("pw".to_string())).expect("auth state");
        let headers = cookie_headers("theme=dark; dr_session=abc123; another=1");
        assert_eq!(
            auth.session_token_from_headers(&headers).as_deref(),
            Some("abc123")
        );
    }

    #[test]
    fn bytes_to_hex_produces_lowercase_hex() {
        assert_eq!(bytes_to_hex(&[0x00, 0x0f, 0xab, 0xff]), "000fabff");
    }

    #[test]
    fn auth_cookie_headers_include_expected_attributes() {
        let secure = auth_cookie_header("tok", true);
        assert!(secure.contains("dr_session=tok"));
        assert!(secure.contains("HttpOnly"));
        assert!(secure.contains("SameSite=Lax"));
        assert!(secure.contains("Max-Age="));
        assert!(secure.contains("Secure"));

        let insecure = auth_cookie_header("tok", false);
        assert!(!insecure.contains("; Secure"));

        let clear_secure = clear_auth_cookie_header(true);
        assert!(clear_secure.contains("dr_session="));
        assert!(clear_secure.contains("Max-Age=0"));
        assert!(clear_secure.contains("Secure"));
    }
}
