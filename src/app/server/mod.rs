mod auth;
mod device;
mod input;
mod mapping;
mod security;
mod state;
mod transport;
mod viewer;

pub use auth::{auth_login_handler, auth_logout_handler, auth_status_handler};
pub use device::Devices;
pub use input::input_handler;
pub use mapping::StreamGeometry;
pub use security::{ServerSecurityMode, TlsStatus, ensure_lan_tls_certificate};
pub use state::{
    AppState, AuthState, InputEvent, InputPayload, auth_cookie_header, clear_auth_cookie_header,
};
pub use transport::start_axum_server;
pub use viewer::{stream_status_handler, viewer_asset_handler, viewer_handler};
