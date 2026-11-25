//! Applet state, commands, and the mirror session.
//!
//! The parent module re-exports the public types. The view lives here so it
//! can read this module's private fields.

mod view;

use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use cosmic::app::ApplicationExt;
use cosmic::iced::window;
use cosmic::iced::{self, Subscription};
use cosmic::widget::{self, container};
use cosmic::{Application, Element};
use wl_clipboard_rs::copy::{MimeType, Options, Source};

use crate::app::pointer_target::{self, PointerTargetId, PointerTargetOption};
use crate::app::screencast::{
    MAX_JPEG_QUALITY, MAX_STREAM_FPS, MIN_JPEG_QUALITY, MIN_STREAM_FPS, MirrorRequest,
    StreamSettings, request_screencast,
};
use crate::app::server::ServerSecurityMode;
use crate::app::session::Session;
use crate::app::share;
use crate::app::tuning::InteractionTuningProfile;
use crate::app::window_watcher::{PointerTargetMode, spawn_watcher};

type Task = cosmic::app::Task<Message>;

pub const DEFAULT_SHARE_PORT: u16 = 4242;
const MAX_STREAM_SETTING_INPUT_CHARS: usize = 3;
/// How often the window list behind the pointer target picker is refreshed.
const POINTER_TARGET_REFRESH: Duration = Duration::from_millis(500);

const POPUP_SIZE: (u32, u32) = (440, 620);
pub(crate) const WINDOW_SIZE: iced::Size = iced::Size::new(480.0, 760.0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Idle,
    /// The portal dialog is open, waiting for the user to pick a source.
    Starting,
    Live,
}

impl Phase {
    fn label(self) -> &'static str {
        match self {
            Self::Idle => "Ready to mirror",
            Self::Starting => "Starting mirroring...",
            Self::Live => "Mirror is live",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Page {
    #[default]
    Home,
    Security,
    Interaction,
    Stream,
    Pointer,
    About,
}

#[derive(Clone, Debug)]
pub enum Message {
    TogglePopup,
    Close(window::Id),
    Start,
    MirrorReady(Result<Session, String>),
    Stop,
    ShowSecurity,
    ShowInteraction,
    ShowStream,
    ShowPointer,
    ShowAbout,
    ShowHome,
    SecurityMode(ServerSecurityMode),
    RequirePassword(bool),
    PasswordInput(String),
    SharePortInput(String),
    Profile(InteractionTuningProfile),
    StreamFpsInput(String),
    StreamQualityInput(String),
    ApplyStream,
    StreamApplied(Result<StreamSettings, String>),
    /// Index into the pointer target list.
    PointerTarget(usize),
    TogglePointer,
    RefreshPointerTargets,
    CopyUrl,
    DismissError,
    OpenLink(&'static str),
    LinkOpened,
}

pub struct Applet {
    core: cosmic::Core,
    standalone: bool,
    popup: Option<window::Id>,
    page: Page,
    /// Set while the portal dialog is open.
    starting: bool,
    session: Option<Session>,
    /// QR code for the live viewer URL; rebuilt when the session or profile changes.
    qr: Option<widget::qr_code::Data>,
    error: Option<String>,
    /// The result of the last action, such as a copied link.
    notice: Option<String>,
    restore_token: Option<String>,
    security_mode: ServerSecurityMode,
    require_password: bool,
    password: String,
    share_port: String,
    profile: InteractionTuningProfile,
    stream_settings: StreamSettings,
    stream_fps: String,
    stream_quality: String,
    applying_stream: bool,
    pointer_targets: Vec<PointerTargetOption>,
    pointer_target: Option<PointerTargetId>,
}

impl Application for Applet {
    type Executor = cosmic::executor::Default;
    /// `standalone` is the application flag: a normal window, rather than a panel applet.
    type Flags = bool;
    type Message = Message;
    const APP_ID: &'static str = "io.github.k33wee.dopple_render";

    fn core(&self) -> &cosmic::Core {
        &self.core
    }
    fn core_mut(&mut self) -> &mut cosmic::Core {
        &mut self.core
    }

    fn init(mut core: cosmic::Core, standalone: bool) -> (Self, Task) {
        core.window.show_headerbar = standalone;
        core.window.sharp_corners = true;
        core.window.show_close = standalone;
        // COSMIC Panel drops a new layer surface when the applet pushes a
        // corner radius before the first configure.
        core.set_auto_corner_radius(cosmic::core::Auto::Window | cosmic::core::Auto::Popup);
        let mut app = Self {
            core,
            standalone,
            popup: None,
            page: Page::Home,
            starting: false,
            session: None,
            qr: None,
            error: None,
            notice: None,
            restore_token: None,
            security_mode: ServerSecurityMode::InsecureHttp,
            require_password: false,
            password: String::new(),
            share_port: DEFAULT_SHARE_PORT.to_string(),
            profile: InteractionTuningProfile::Balanced,
            stream_settings: StreamSettings::default(),
            stream_fps: String::new(),
            stream_quality: String::new(),
            applying_stream: false,
            pointer_targets: Vec::new(),
            pointer_target: None,
        };
        app.sync_stream_inputs();
        let main = app.core.main_window_id().unwrap_or(window::Id::RESERVED);
        let title = app.set_window_title("Dopple Render".into(), main);
        (app, title)
    }

    fn on_close_requested(&self, id: window::Id) -> Option<Message> {
        Some(Message::Close(id))
    }

    fn subscription(&self) -> Subscription<Message> {
        let foreground = self.standalone || self.popup.is_some();
        let mut subscriptions = Vec::new();
        if foreground && self.session.is_some() {
            subscriptions.push(
                iced::time::every(POINTER_TARGET_REFRESH).map(|_| Message::RefreshPointerTargets),
            );
        }
        if foreground {
            let on_escape = if self.page == Page::Home {
                // On the home page, Escape closes the popup rather than navigating.
                (!self.standalone).then_some(escape_closes_popup as EscapeHandler)
            } else {
                Some(escape_shows_home as EscapeHandler)
            };
            if let Some(handler) = on_escape {
                subscriptions.push(iced::event::listen_with(handler));
            }
        }
        Subscription::batch(subscriptions)
    }

    fn update(&mut self, message: Message) -> Task {
        match message {
            Message::TogglePopup if !self.standalone => {
                return if let Some(id) = self.popup.take() {
                    destroy_popup(id)
                } else {
                    self.page = Page::Home;
                    self.open_popup()
                };
            }
            Message::Close(id) if self.popup == Some(id) => {
                self.popup = None;
                return destroy_popup(id);
            }
            Message::Close(id) if self.core.main_window_id() == Some(id) => {
                if let Some(session) = self.session.take() {
                    session.stop_pipeline();
                }
                return iced::exit();
            }
            Message::MirrorReady(Ok(session)) => {
                self.starting = false;
                self.restore_token = session.restore_token.clone();
                self.security_mode = session.security_mode;
                self.notice = None;
                self.page = Page::Home;
                self.session = Some(session);
                self.refresh_qr();
                self.refresh_pointer_targets();
            }
            Message::MirrorReady(Err(error)) => {
                self.starting = false;
                self.error = Some(error);
                self.notice = None;
                self.clear_pointer_targets();
            }
            Message::Start if self.phase() == Phase::Idle => return self.start(),
            Message::Stop if self.session.is_some() => return self.stop(),
            Message::ShowSecurity => self.page = Page::Security,
            Message::ShowInteraction => self.page = Page::Interaction,
            Message::ShowStream => self.page = Page::Stream,
            Message::ShowPointer => self.page = Page::Pointer,
            Message::ShowAbout => self.page = Page::About,
            Message::ShowHome => self.page = Page::Home,
            Message::SecurityMode(mode) if self.phase() == Phase::Idle => {
                self.security_mode = mode;
                // Passwords are only honored over TLS.
                if mode == ServerSecurityMode::InsecureHttp {
                    self.require_password = false;
                    self.password.clear();
                }
                self.error = None;
            }
            Message::RequirePassword(enabled) if self.phase() == Phase::Idle => {
                self.require_password = enabled;
                if !enabled {
                    self.password.clear();
                }
            }
            Message::PasswordInput(value) if self.phase() == Phase::Idle => self.password = value,
            Message::SharePortInput(value) if self.phase() == Phase::Idle => {
                self.share_port = Self::sanitize_numeric_input(&value, 5);
                self.error = None;
            }
            Message::Profile(profile) => {
                self.profile = profile;
                self.refresh_qr();
            }
            Message::StreamFpsInput(value) if !self.applying_stream => {
                self.stream_fps =
                    Self::sanitize_numeric_input(&value, MAX_STREAM_SETTING_INPUT_CHARS);
                self.error = None;
            }
            Message::StreamQualityInput(value) if !self.applying_stream => {
                self.stream_quality =
                    Self::sanitize_numeric_input(&value, MAX_STREAM_SETTING_INPUT_CHARS);
                self.error = None;
            }
            Message::ApplyStream if self.session.is_some() && !self.applying_stream => {
                return self.apply_stream();
            }
            Message::StreamApplied(result) => {
                self.applying_stream = false;
                match result {
                    Ok(settings) => {
                        self.stream_settings = settings;
                        self.sync_stream_inputs();
                        self.error = None;
                        self.notice = Some(format!("Stream updated to {}.", settings.summary()));
                    }
                    Err(error) => self.error = Some(error),
                }
            }
            Message::PointerTarget(index) if self.session.is_some() => {
                let target = self
                    .pointer_targets
                    .get(index)
                    .map(|option| option.id.clone());
                if let Some(target) = target {
                    return self.select_pointer_target(target);
                }
            }
            Message::TogglePointer if let Some(session) = &self.session => {
                session.set_pointer_enabled(!session.pointer_enabled());
            }
            Message::RefreshPointerTargets => self.refresh_pointer_targets(),
            Message::CopyUrl => {
                if let Some(url) = self.share_url() {
                    // The clipboard is best-effort; there is nothing to show on failure.
                    let _ = Options::new()
                        .copy(Source::Bytes(url.into_bytes().into()), MimeType::Autodetect);
                    self.notice = Some("Viewer URL copied to clipboard.".to_string());
                }
            }
            Message::DismissError => self.error = None,
            Message::OpenLink(url) => {
                return cosmic::task::future(async move {
                    match tokio::process::Command::new("xdg-open")
                        .arg(url)
                        .status()
                        .await
                    {
                        Ok(status) if status.success() => {}
                        result => eprintln!("Could not open link: {result:?}"),
                    }
                    Message::LinkOpened
                });
            }
            Message::LinkOpened => (),
            Message::TogglePopup
            | Message::Close(_)
            | Message::Start
            | Message::Stop
            | Message::SecurityMode(_)
            | Message::RequirePassword(_)
            | Message::PasswordInput(_)
            | Message::SharePortInput(_)
            | Message::StreamFpsInput(_)
            | Message::StreamQualityInput(_)
            | Message::ApplyStream
            | Message::PointerTarget(_)
            | Message::TogglePointer => (),
        }
        Task::none()
    }

    fn view(&self) -> Element<'_, Message> {
        if self.standalone {
            return container(view::popup(self))
                .class(cosmic::theme::Container::WindowBackground)
                .into();
        }
        let bytes: &'static [u8] = match self.phase() {
            Phase::Idle => include_bytes!("../../resources/icon.svg"),
            Phase::Starting | Phase::Live => include_bytes!("../../resources/icon-live.svg"),
        };
        let handle = widget::icon::from_svg_bytes(bytes).symbolic(self.phase() == Phase::Idle);
        self.core
            .applet
            .icon_button_from_handle(handle)
            .on_press(Message::TogglePopup)
            .into()
    }

    fn view_window(&self, _id: window::Id) -> Element<'_, Message> {
        if self.standalone {
            container(view::popup(self))
                .class(cosmic::theme::Container::WindowBackground)
                .into()
        } else {
            self.core.applet.popup_container(view::popup(self)).into()
        }
    }

    fn style(&self) -> Option<iced::theme::Style> {
        if self.standalone {
            None
        } else {
            Some(cosmic::applet::style())
        }
    }
}

impl Applet {
    #[must_use]
    fn phase(&self) -> Phase {
        if self.starting {
            Phase::Starting
        } else if self.session.is_some() {
            Phase::Live
        } else {
            Phase::Idle
        }
    }

    #[must_use]
    fn share_url(&self) -> Option<String> {
        self.session
            .as_ref()
            .map(|session| share::lan_url(session.port, self.profile, session.security_mode))
    }

    fn refresh_qr(&mut self) {
        self.qr = self.share_url().as_deref().and_then(share::qr_code_for);
    }

    fn open_popup(&mut self) -> Task {
        let id = window::Id::unique();
        self.popup = Some(id);
        cosmic::surface::surface_task(cosmic::surface::action::app_popup::<Self>(
            |_| Default::default(),
            move |app| {
                let parent = app.core.main_window_id().unwrap_or(window::Id::RESERVED);
                app.core
                    .applet
                    .get_popup_settings(parent, id, Some(POPUP_SIZE), None, None)
            },
            None,
        ))
    }

    fn start(&mut self) -> Task {
        if self.security_mode == ServerSecurityMode::SecureLanTls
            && self.require_password
            && self.password.trim().is_empty()
        {
            self.error = Some("Password is required when access control is enabled.".to_string());
            return Task::none();
        }
        let port = match Self::parse_share_port(&self.share_port) {
            Ok(port) => port,
            Err(error) => {
                self.error = Some(error);
                return Task::none();
            }
        };
        let password = (self.security_mode == ServerSecurityMode::SecureLanTls
            && self.require_password)
            .then(|| self.password.trim().to_string())
            .filter(|password| !password.is_empty());
        let pointer_enabled = Arc::new(AtomicBool::new(true));

        self.starting = true;
        self.error = None;
        self.notice = None;
        self.clear_pointer_targets();
        let request = MirrorRequest {
            restore_token: self.restore_token.clone(),
            security_mode: self.security_mode,
            access_password: password,
            pointer_enabled,
            port,
            stream_settings: self.stream_settings,
        };
        cosmic::task::future(async move { Message::MirrorReady(request_screencast(request).await) })
    }

    fn stop(&mut self) -> Task {
        if let Some(session) = self.session.take() {
            session.stop_pipeline();
        }
        self.restore_token = None;
        self.clear_pointer_targets();
        self.applying_stream = false;
        self.page = Page::Home;
        self.error = None;
        self.notice = Some("Mirroring stopped.".to_string());
        Task::none()
    }

    fn apply_stream(&mut self) -> Task {
        let requested = match Self::parse_stream_settings(&self.stream_fps, &self.stream_quality) {
            Ok(settings) => settings,
            Err(error) => {
                self.error = Some(error);
                return Task::none();
            }
        };
        if requested == self.stream_settings {
            self.notice = Some(format!("Stream is already set to {}.", requested.summary()));
            return Task::none();
        }
        let Some(runtime) = self
            .session
            .as_ref()
            .and_then(|session| session.gst_runtime.clone())
        else {
            self.error = Some("The live stream cannot be reconfigured right now.".to_string());
            return Task::none();
        };

        self.applying_stream = true;
        self.error = None;
        cosmic::task::future(async move {
            Message::StreamApplied(runtime.apply_settings(requested).map(|_pid| requested))
        })
    }

    fn select_pointer_target(&mut self, target: PointerTargetId) -> Task {
        let watcher = spawn_watcher();
        match &target {
            PointerTargetId::SharedSource => {
                watcher.select_shared_source();
                self.error = None;
            }
            PointerTargetId::Window(ext_id) => {
                if !watcher.select_window(ext_id) {
                    self.refresh_pointer_targets();
                    self.error = Some("The selected window is no longer available.".to_string());
                    return Task::none();
                }
            }
        }
        self.refresh_pointer_targets();
        Task::none()
    }

    fn refresh_pointer_targets(&mut self) {
        if self.session.is_none() {
            self.clear_pointer_targets();
            return;
        }
        let watcher = spawn_watcher();
        let shared_source_detail = if self
            .session
            .as_ref()
            .is_some_and(|session| session.shared_source_pointer_target_available)
        {
            "Maps onto the shared screen or window."
        } else {
            "Maps onto the whole desktop; the shared window has no known geometry."
        };
        let mut options = vec![PointerTargetOption::shared_source(
            shared_source_detail.to_string(),
        )];
        options.extend(
            watcher
                .current_windows()
                .into_iter()
                .map(|window| PointerTargetOption {
                    label: pointer_target::window_target_label(&window),
                    detail: pointer_target::window_target_detail(&window),
                    id: PointerTargetId::Window(window.ext_id.clone()),
                }),
        );

        self.pointer_target = match watcher.pointer_target_mode() {
            PointerTargetMode::SharedSource => Some(PointerTargetId::SharedSource),
            PointerTargetMode::Window => watcher.selected_window().map(PointerTargetId::Window),
            PointerTargetMode::AwaitingSelection => None,
        };
        if self
            .pointer_target
            .as_ref()
            .is_some_and(|selected| !options.iter().any(|option| option.id == *selected))
        {
            self.pointer_target = None;
        }
        self.pointer_targets = options;
    }

    fn clear_pointer_targets(&mut self) {
        self.pointer_targets.clear();
        self.pointer_target = None;
        spawn_watcher().clear_selected_window();
    }

    fn sync_stream_inputs(&mut self) {
        self.stream_fps = self.stream_settings.max_fps.to_string();
        self.stream_quality = self.stream_settings.jpeg_quality.to_string();
    }

    #[must_use]
    fn sanitize_numeric_input(value: &str, max_chars: usize) -> String {
        value
            .chars()
            .filter(|ch| ch.is_ascii_digit())
            .take(max_chars)
            .collect()
    }

    fn parse_share_port(value: &str) -> Result<u16, String> {
        let port = value
            .trim()
            .parse::<u16>()
            .ok()
            .filter(|port| *port != 0)
            .ok_or_else(|| "Share port must be a number between 1 and 65535.".to_string())?;
        Ok(port)
    }

    fn parse_stream_settings(fps: &str, quality: &str) -> Result<StreamSettings, String> {
        let fps = fps.trim().parse::<u16>().map_err(|_| {
            format!("FPS must be a number between {MIN_STREAM_FPS} and {MAX_STREAM_FPS}.")
        })?;
        let quality = quality.trim().parse::<u8>().map_err(|_| {
            format!("JPEG quality must be between {MIN_JPEG_QUALITY} and {MAX_JPEG_QUALITY}.")
        })?;
        StreamSettings::new(fps, quality)
    }
}

type EscapeHandler = fn(iced::Event, iced::event::Status, window::Id) -> Option<Message>;

fn is_escape(event: &iced::Event) -> bool {
    matches!(
        event,
        iced::Event::Keyboard(iced::keyboard::Event::KeyPressed {
            key: iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape),
            ..
        })
    )
}

fn escape_shows_home(
    event: iced::Event,
    _status: iced::event::Status,
    _id: window::Id,
) -> Option<Message> {
    is_escape(&event).then_some(Message::ShowHome)
}

fn escape_closes_popup(
    event: iced::Event,
    _status: iced::event::Status,
    _id: window::Id,
) -> Option<Message> {
    is_escape(&event).then_some(Message::TogglePopup)
}

fn destroy_popup(id: window::Id) -> Task {
    cosmic::task::message(cosmic::Action::Surface(
        cosmic::surface::Action::DestroyPopup(id),
    ))
}

#[cfg(test)]
mod tests {
    use super::{Applet, DEFAULT_SHARE_PORT};
    use crate::app::screencast::{MAX_JPEG_QUALITY, MAX_STREAM_FPS, StreamSettings};

    const DEFAULT_FPS: &str = "60";
    const DEFAULT_QUALITY: &str = "50";

    #[test]
    fn numeric_inputs_keep_digits_only() {
        assert_eq!(Applet::sanitize_numeric_input("42a80x", 5), "4280");
        assert_eq!(Applet::sanitize_numeric_input("1234567", 5), "12345");
        assert_eq!(Applet::sanitize_numeric_input("6o0fps", 3), "60");
        assert_eq!(Applet::sanitize_numeric_input("12345", 3), "123");
    }

    #[test]
    fn share_port_parses_within_range() {
        assert_eq!(Applet::parse_share_port("4242"), Ok(DEFAULT_SHARE_PORT));
        assert!(Applet::parse_share_port("0").is_err());
        assert!(Applet::parse_share_port("70000").is_err());
        assert!(Applet::parse_share_port("").is_err());
    }

    #[test]
    fn stream_settings_parse_within_range() {
        assert_eq!(
            Applet::parse_stream_settings(DEFAULT_FPS, DEFAULT_QUALITY),
            Ok(StreamSettings::default())
        );
        assert!(Applet::parse_stream_settings("0", DEFAULT_QUALITY).is_err());
        let too_many_frames = (MAX_STREAM_FPS + 1).to_string();
        assert!(Applet::parse_stream_settings(&too_many_frames, DEFAULT_QUALITY).is_err());
        assert!(Applet::parse_stream_settings(DEFAULT_FPS, "0").is_err());
        let too_much_quality = (MAX_JPEG_QUALITY + 1).to_string();
        assert!(Applet::parse_stream_settings(DEFAULT_FPS, &too_much_quality).is_err());
    }
}
