use super::model::{AppModel, InteractionTuningProfile};
use crate::app::server::ServerSecurityMode;

pub fn build_lan_url(
    api: u16,
    profile: InteractionTuningProfile,
    security_mode: ServerSecurityMode,
) -> String {
    if let Some(ip) = local_ipaddress::get() {
        format!(
            "{}://{}:{}/?api={}&{}",
            security_mode.scheme(),
            ip,
            api,
            api,
            profile.query_string()
        )
    } else {
        format!(
            "{}://localhost:{}/?api={}&{}",
            security_mode.scheme(),
            api,
            api,
            profile.query_string()
        )
    }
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
