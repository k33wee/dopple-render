use super::model::{AppModel, InteractionTuningProfile};

pub fn build_lan_url(api: u16, port: u16, profile: InteractionTuningProfile) -> String {
    if let Some(ip) = local_ipaddress::get() {
        format!(
            "http://{}:{}/?port={}&api={}&{}",
            ip,
            api,
            port,
            api,
            profile.query_string()
        )
    } else {
        format!(
            "http://localhost:{}/?port={}&api={}&{}",
            api,
            port,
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
        if let Some(video_port) = self.sharing_port {
            let api = self.api_port.unwrap_or(video_port);
            let lan_url = build_lan_url(api, video_port, self.tuning_profile);
            self.qr_data = build_qr_data(&lan_url);
            self.share_url = Some(lan_url);
        } else {
            self.qr_data = None;
            self.share_url = None;
        }
    }
}
