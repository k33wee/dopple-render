use crate::app::server::ServerSecurityMode;
use crate::app::ui::{InteractionTuningProfile, PointerTargetId};

pub type MirrorResult = Result<
    (
        String,
        Option<u16>,
        Option<u16>,
        Option<u32>,
        Option<crate::app::screencast::GstRuntime>,
        ServerSecurityMode,
        Option<crate::app::server::TlsStatus>,
        Option<String>,
        Option<std::sync::mpsc::Sender<()>>,
        bool,
        bool,
    ),
    String,
>;

pub type StreamSettingsUpdateResult = Result<(crate::app::screencast::StreamSettings, u32), String>;

#[derive(Debug, Clone)]
pub enum Message {
    StartMirror,
    StopMirror,
    MirrorReady(MirrorResult),
    Surface(cosmic::surface::Action),
    CopyUrlRequested(String),
    SelectInteractionProfile(InteractionTuningProfile),
    SelectServerSecurityMode(ServerSecurityMode),
    RefreshPointerTargets,
    SelectPointerTarget(PointerTargetId),
    TogglePointerControl,
    ToggleViewerUrlExpanded,
    ToggleSessionInfoExpanded,
    ToggleRequirePassword(bool),
    PasswordInputChanged(String),
    SharePortInputChanged(String),
    StreamFpsInputChanged(String),
    StreamQualityInputChanged(String),
    ApplyStreamSettings,
    StreamSettingsApplied(StreamSettingsUpdateResult),
}
