use super::model::{AppModel, InteractionTuningProfile};
use crate::app::server::ServerSecurityMode;

pub fn build_lan_url(
    api: u16,
    profile: InteractionTuningProfile,
    security_mode: ServerSecurityMode,
) -> String {
    build_lan_url_for_host(
        api,
        profile,
        security_mode,
        local_ipaddress::get().as_deref(),
    )
}

fn build_lan_url_for_host(
    api: u16,
    profile: InteractionTuningProfile,
    security_mode: ServerSecurityMode,
    host: Option<&str>,
) -> String {
    let host = host.unwrap_or("localhost");
    format!(
        "{}://{}:{}/?api={}&{}",
        security_mode.scheme(),
        host,
        api,
        api,
        profile.query_string()
    )
}

fn build_qr_data(url: &str) -> Option<cosmic::widget::qr_code::Data> {
    match cosmic::widget::qr_code::Data::new(url) {
        Ok(data) => Some(data),
        Err(err) => {
            log::warn!("Failed to generate QR code from URL: {}", err);
            None
        }
    }
}

impl AppModel {
    pub(super) fn refresh_share_artifacts(&mut self) {
        if let Some(api) = self.api_port {
            let lan_url = build_lan_url(api, self.tuning_profile, self.server_security_mode);
            self.qr_data = build_qr_data(&lan_url);
            self.share_url = Some(lan_url);
        } else {
            self.qr_data = None;
            self.share_url = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_lan_url_for_host_uses_http_scheme_and_profile_query() {
        let url = build_lan_url_for_host(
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
        let url = build_lan_url_for_host(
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
        let url = build_lan_url_for_host(
            8080,
            InteractionTuningProfile::Precision,
            ServerSecurityMode::InsecureHttp,
            None,
        );

        assert!(url.starts_with("http://localhost:8080/?api=8080&"));
    }
}
