pub mod screencast;
pub mod server;
pub mod ui;
pub mod window_watcher;

pub use ui::AppModel;

#[derive(Debug, Clone)]
pub enum Message {
    StartMirror,
    StopMirror,
    OpenBrowser,
    MirrorReady(
        Result<
            (
                String,
                Option<u16>,
                Option<u16>,
                Option<u32>,
                Option<String>,
                Option<std::sync::mpsc::Sender<()>>,
            ),
            String,
        >,
    ),
    Surface(cosmic::surface::Action),
    CopyUrlRequested(String),
}
