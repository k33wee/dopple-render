use super::model::AppModel;
use crate::app::Message;
use cosmic::prelude::*;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use wl_clipboard_rs::copy::{MimeType, Options, Source};

pub(super) fn handle_message(
    model: &mut AppModel,
    message: Message,
) -> Task<cosmic::Action<Message>> {
    log::debug!("Received message: {:?}", message);

    match message {
        Message::CopyUrlRequested(text) => copy_url(model, text),
        Message::StartMirror => start_mirror(model),
        Message::SelectInteractionProfile(profile) => {
            model.tuning_profile = profile;
            model.refresh_share_artifacts();
            model.status = Some(format!(
                "Interaction profile set to {}",
                model.tuning_profile.label()
            ));
            Task::none()
        }
        Message::SelectServerSecurityMode(mode) => {
            model.server_security_mode = mode;
            if mode == crate::app::server::ServerSecurityMode::InsecureHttp {
                model.require_password = false;
                model.password_input.clear();
            }
            model.refresh_share_artifacts();
            model.status = Some(format!("Connection mode set to {}", mode.label()));
            Task::none()
        }
        Message::TogglePointerControl => {
            model.pointer_enabled = !model.pointer_enabled;
            if let Some(shared) = &model.pointer_enabled_shared {
                shared.store(model.pointer_enabled, Ordering::Relaxed);
            }
            model.status = Some(if model.pointer_enabled {
                "Remote pointer/input enabled".to_string()
            } else {
                "Remote pointer/input disabled".to_string()
            });
            Task::none()
        }
        Message::ToggleViewerUrlExpanded => {
            model.viewer_url_expanded = !model.viewer_url_expanded;
            Task::none()
        }
        Message::ToggleSessionInfoExpanded => {
            model.session_info_expanded = !model.session_info_expanded;
            Task::none()
        }
        Message::ToggleRequirePassword(enabled) => {
            model.require_password = enabled;
            if !enabled {
                model.password_input.clear();
            }
            model.status = Some(if enabled {
                "Password protection enabled".to_string()
            } else {
                "Password protection disabled".to_string()
            });
            Task::none()
        }
        Message::PasswordInputChanged(value) => {
            model.password_input = value;
            Task::none()
        }
        Message::Surface(cosmic::surface::Action::DestroyPopup(id)) => destroy_popup(model, id),
        Message::Surface(a) => {
            cosmic::task::message(cosmic::Action::Cosmic(cosmic::app::Action::Surface(a)))
        }
        Message::MirrorReady(Ok((
            info,
            port,
            api_port,
            pid,
            security_mode,
            tls_status,
            token,
            api_shutdown_tx,
        ))) => {
            model.capturing = false;
            model.error = None;
            model.status = Some("Mirroring is active".to_string());
            model.sharing_port = port;
            model.api_port = api_port;
            model.sharing_pid = pid;
            model.session_details = Some(info);
            model.viewer_url_expanded = false;
            model.session_info_expanded = false;
            model.server_security_mode = security_mode;
            model.tls_status = tls_status;
            if let Some(shared) = &model.pointer_enabled_shared {
                shared.store(model.pointer_enabled, Ordering::Relaxed);
            }
            if token.is_some() {
                model.restore_token = token;
            }
            model.axum_shutdown_tx = api_shutdown_tx;
            model.refresh_share_artifacts();
            Task::none()
        }
        Message::MirrorReady(Err(e)) => {
            model.capturing = false;
            model.error = Some(e);
            model.status = None;
            model.sharing_port = None;
            model.api_port = None;
            model.sharing_pid = None;
            model.share_url = None;
            model.qr_data = None;
            model.session_details = None;
            model.tls_status = None;
            model.pointer_enabled = true;
            model.pointer_enabled_shared = None;
            model.viewer_url_expanded = false;
            model.session_info_expanded = false;
            Task::none()
        }
        Message::StopMirror => stop_mirror(model),
    }
}

fn copy_url(model: &mut AppModel, text: String) -> Task<cosmic::Action<Message>> {
    let _ = Options::new().copy(
        Source::Bytes(text.as_bytes().to_vec().into()),
        MimeType::Autodetect,
    );
    model.status = Some("Viewer URL copied to clipboard!".to_string());
    Task::none()
}

fn start_mirror(model: &mut AppModel) -> Task<cosmic::Action<Message>> {
    let password_supported =
        model.server_security_mode == crate::app::server::ServerSecurityMode::SecureLanTls;

    if password_supported && model.require_password && model.password_input.trim().is_empty() {
        model.error = Some("Password is required when access control is enabled.".to_string());
        model.status = Some("Set a password before starting mirroring.".to_string());
        return Task::none();
    }

    model.capturing = true;
    model.status = Some("Waiting for screen-share permission...".to_string());
    model.error = None;
    model.share_url = None;
    model.qr_data = None;
    model.session_details = None;
    model.tls_status = None;
    model.pointer_enabled = true;
    let pointer_enabled = Arc::new(AtomicBool::new(true));
    model.pointer_enabled_shared = Some(pointer_enabled.clone());
    let token = model.restore_token.clone();
    let security_mode = model.server_security_mode;
    let password = if password_supported && model.require_password {
        let trimmed = model.password_input.trim().to_string();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed)
        }
    } else {
        None
    };
    cosmic::task::future(async move {
        cosmic::action::app(Message::MirrorReady(
            crate::app::screencast::request_screencast(
                token,
                security_mode,
                password,
                pointer_enabled,
            )
            .await,
        ))
    })
}

fn destroy_popup(
    model: &mut AppModel,
    id: cosmic::iced::window::Id,
) -> Task<cosmic::Action<Message>> {
    if model.popup == Some(id) {
        log::debug!("Clearing popup state for id {:?}", id);
        model.popup = None;
    }
    cosmic::task::message(cosmic::Action::Cosmic(cosmic::app::Action::Surface(
        cosmic::surface::Action::DestroyPopup(id),
    )))
}

fn stop_mirror(model: &mut AppModel) -> Task<cosmic::Action<Message>> {
    if let Some(pid) = model.sharing_pid {
        unsafe {
            let r = libc::kill(pid as i32, libc::SIGTERM);
            if r != 0 {
                log::warn!(
                    "Failed to SIGTERM pid {}: {}",
                    pid,
                    std::io::Error::last_os_error()
                );
            } else {
                log::info!("Sent SIGTERM to pid {}", pid);
            }
        }
        model.sharing_pid = None;
    }

    model.sharing_port = None;
    model.api_port = None;
    model.restore_token = None;
    model.share_url = None;
    model.qr_data = None;
    model.session_details = None;
    model.tls_status = None;
    model.pointer_enabled = true;
    model.pointer_enabled_shared = None;
    model.viewer_url_expanded = false;
    model.session_info_expanded = false;

    if let Some(tx) = model.axum_shutdown_tx.take() {
        let _ = tx.send(());
    }
    if let Some(handle) = model.axum_thread.take() {
        let _ = handle.join();
    }

    model.status = Some("Stopped sharing".to_string());
    Task::none()
}
