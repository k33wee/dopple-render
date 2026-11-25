//! The viewer URL a remote device opens, and the QR code that carries it.

use cosmic::widget::qr_code::Data;

use crate::app::server::ServerSecurityMode;
use crate::app::tuning::InteractionTuningProfile;

#[must_use]
pub fn lan_url(
    port: u16,
    profile: InteractionTuningProfile,
    security_mode: ServerSecurityMode,
) -> String {
    lan_url_for_host(
        port,
        profile,
        security_mode,
        local_ipaddress::get().as_deref(),
    )
}

fn lan_url_for_host(
    port: u16,
    profile: InteractionTuningProfile,
    security_mode: ServerSecurityMode,
    host: Option<&str>,
) -> String {
    let host = host.unwrap_or("localhost");
    format!(
        "{}://{}:{}/?api={}&{}",
        security_mode.scheme(),
        host,
        port,
        port,
        profile.query_string()
    )
}

/// QR data for `url`, or `None` if the URL does not fit a code.
#[must_use]
pub fn qr_code_for(url: &str) -> Option<Data> {
    match Data::new(url) {
        Ok(data) => Some(data),
        Err(err) => {
            log::warn!("Failed to generate QR code from URL: {}", err);
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_lan_url_for_host_uses_http_scheme_and_profile_query() {
        let url = lan_url_for_host(
            4242,
            InteractionTuningProfile::Balanced,
            ServerSecurityMode::InsecureHttp,
            Some("192.168.1.5"),
        );

        assert!(url.starts_with("http://192.168.1.5:4242/?api=4242&"));
        assert!(url.contains("touch_pan_mode=two_finger"));
    }

    #[test]
    fn build_lan_url_for_host_uses_https_when_secure_mode_selected() {
        let url = lan_url_for_host(
            9443,
            InteractionTuningProfile::Fast,
            ServerSecurityMode::SecureLanTls,
            Some("10.0.0.7"),
        );

        assert!(url.starts_with("https://10.0.0.7:9443/?api=9443&"));
        assert!(url.contains("pan_scale="));
    }

    #[test]
    fn build_lan_url_for_host_falls_back_to_localhost() {
        let url = lan_url_for_host(
            8080,
            InteractionTuningProfile::Precision,
            ServerSecurityMode::InsecureHttp,
            None,
        );

        assert!(url.starts_with("http://localhost:8080/?api=8080&"));
    }
}
