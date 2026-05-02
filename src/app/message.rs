use crate::app::ui::InteractionTuningProfile;

pub type MirrorResult = Result<
    (
        String,
        Option<u16>,
        Option<u16>,
        Option<u32>,
        Option<String>,
        Option<std::sync::mpsc::Sender<()>>,
    ),
    String,
>;

#[derive(Debug, Clone)]
pub enum Message {
    StartMirror,
    StopMirror,
    MirrorReady(MirrorResult),
    Surface(cosmic::surface::Action),
    CopyUrlRequested(String),
    SelectInteractionProfile(InteractionTuningProfile),
}
