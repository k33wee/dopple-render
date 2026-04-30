use cosmic::iced::window::Id;

#[derive(Default)]
pub struct AppModel {
    pub(super) core: cosmic::Core,
    pub(super) popup: Option<Id>,
    pub(super) capturing: bool,
    pub(super) error: Option<String>,
    pub(super) status: Option<String>,
    pub(super) sharing_pid: Option<u32>,
    pub(super) sharing_port: Option<u16>,
    pub(super) api_port: Option<u16>,
    pub(super) restore_token: Option<String>,
    pub(super) share_url: Option<String>,
    pub(super) qr_data: Option<cosmic::widget::qr_code::Data>,
    pub(super) session_details: Option<String>,
    pub(super) axum_shutdown_tx: Option<std::sync::mpsc::Sender<()>>,
    pub(super) axum_thread: Option<std::thread::JoinHandle<()>>,
}
