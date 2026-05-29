use super::model::AppModel;
use crate::app::Message;
use crate::app::ui::PointerTargetId;
use crate::app::window_watcher::spawn_watcher;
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
        Message::RefreshPointerTargets => {
            model.refresh_pointer_target_options();
            Task::none()
        }
        Message::SelectPointerTarget(target) => select_pointer_target(model, target),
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
        Message::SharePortInputChanged(value) => {
            model.share_port_input = AppModel::sanitize_share_port_input(&value);
            model.error = None;
            Task::none()
        }
        Message::StreamFpsInputChanged(value) => {
            model.stream_fps_input = AppModel::sanitize_stream_fps_input(&value);
            model.error = None;
            Task::none()
        }
        Message::StreamQualityInputChanged(value) => {
            model.stream_quality_input = AppModel::sanitize_stream_quality_input(&value);
            model.error = None;
            Task::none()
        }
        Message::ApplyStreamSettings => apply_stream_settings(model),
        Message::StreamSettingsApplied(Ok((settings, pid))) => {
            model.stream_settings = settings;
            model.sharing_pid = Some(pid);
            model.applying_stream_settings = false;
            model.sync_stream_settings_inputs();
            model.error = None;
            model.status = Some(format!(
                "Updated stream settings to {}.",
                settings.summary()
            ));
            Task::none()
        }
        Message::StreamSettingsApplied(Err(err)) => {
            model.applying_stream_settings = false;
            model.error = Some(err);
            model.status = Some("Stream settings update failed.".to_string());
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
            gst_runtime,
            security_mode,
            tls_status,
            token,
            api_shutdown_tx,
            is_window_share,
            shared_source_pointer_target_available,
        ))) => {
            model.capturing = false;
            model.error = None;
            model.status = Some(
                if is_window_share && shared_source_pointer_target_available {
                    "Mirroring is active. Choose a pointer target window or shared source."
                        .to_string()
                } else if is_window_share {
                    "Mirroring is active. Select a pointer target window.".to_string()
                } else {
                    "Mirroring is active".to_string()
                },
            );
            model.sharing_port = port;
            model.api_port = api_port;
            model.sharing_pid = pid;
            model.gst_runtime = gst_runtime;
            model.session_details = Some(info);
            model.viewer_url_expanded = false;
            model.session_info_expanded = false;
            model.server_security_mode = security_mode;
            model.tls_status = tls_status;
            model.applying_stream_settings = false;
            model.sync_stream_settings_inputs();
            model.shared_source_pointer_target_available = shared_source_pointer_target_available;
            if let Some(shared) = &model.pointer_enabled_shared {
                shared.store(model.pointer_enabled, Ordering::Relaxed);
            }
            if token.is_some() {
                model.restore_token = token;
            }
            model.axum_shutdown_tx = api_shutdown_tx;
            model.refresh_share_artifacts();
            model.refresh_pointer_target_options();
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
            model.gst_runtime = None;
            model.viewer_url_expanded = false;
            model.session_info_expanded = false;
            model.applying_stream_settings = false;
            model.sync_stream_settings_inputs();
            model.pointer_target_options.clear();
            model.pointer_target_selection = None;
            model.shared_source_pointer_target_available = false;
            spawn_watcher().clear_selected_window();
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

    let requested_port = match model.requested_share_port() {
        Ok(port) => port,
        Err(err) => {
            model.error = Some(err.clone());
            model.status = Some("Set a valid share port before starting mirroring.".to_string());
            return Task::none();
        }
    };

    model.capturing = true;
    model.status = Some("Waiting for screen-share permission...".to_string());
    model.error = None;
    model.share_url = None;
    model.qr_data = None;
    model.session_details = None;
    model.tls_status = None;
    model.pointer_target_options.clear();
    model.pointer_target_selection = None;
    model.shared_source_pointer_target_available = false;
    model.pointer_enabled = true;
    spawn_watcher().clear_selected_window();
    let pointer_enabled = Arc::new(AtomicBool::new(true));
    model.pointer_enabled_shared = Some(pointer_enabled.clone());
    let token = model.restore_token.clone();
    let security_mode = model.server_security_mode;
    let stream_settings = model.stream_settings;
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
                requested_port,
                stream_settings,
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
    model.gst_runtime = None;
    model.viewer_url_expanded = false;
    model.session_info_expanded = false;
    model.applying_stream_settings = false;
    model.sync_stream_settings_inputs();
    model.pointer_target_options.clear();
    model.pointer_target_selection = None;
    model.shared_source_pointer_target_available = false;

    spawn_watcher().clear_selected_window();

    if let Some(tx) = model.axum_shutdown_tx.take() {
        let _ = tx.send(());
    }
    if let Some(handle) = model.axum_thread.take() {
        let _ = handle.join();
    }

    model.status = Some("Stopped sharing".to_string());
    Task::none()
}

fn select_pointer_target(
    model: &mut AppModel,
    target: PointerTargetId,
) -> Task<cosmic::Action<Message>> {
    let watcher = spawn_watcher();

    match &target {
        PointerTargetId::SharedSource => {
            watcher.select_shared_source();
            model.error = None;
            model.status = Some("Pointer target set to Fullscreen / source".to_string());
        }
        PointerTargetId::Window(ext_id) => {
            if watcher.select_window(ext_id) {
                model.error = None;
                model.status = model
                    .pointer_target_options
                    .iter()
                    .find(|option| option.id == target)
                    .map(|option| format!("Pointer target set to {}", option.label))
                    .or_else(|| Some("Pointer target window selected".to_string()));
            } else {
                model.refresh_pointer_target_options();
                model.error = Some("The selected window is no longer available.".to_string());
                model.status =
                    Some("Selected window disappeared; choose another active window.".to_string());
                return Task::none();
            }
        }
    }

    model.refresh_pointer_target_options();
    Task::none()
}

fn apply_stream_settings(model: &mut AppModel) -> Task<cosmic::Action<Message>> {
    if model.sharing_port.is_none() {
        model.error =
            Some("Mirroring is not active, so stream settings cannot be changed.".to_string());
        model.status = Some("Start mirroring before changing stream settings.".to_string());
        return Task::none();
    }

    let requested_settings = match model.requested_stream_settings_from_inputs() {
        Ok(settings) => settings,
        Err(err) => {
            model.error = Some(err.clone());
            model.status = Some("Set valid stream settings before applying them.".to_string());
            return Task::none();
        }
    };

    if requested_settings == model.stream_settings {
        model.error = None;
        model.status = Some(format!(
            "Stream settings are already set to {}.",
            requested_settings.summary()
        ));
        return Task::none();
    }

    let Some(runtime) = model.gst_runtime.clone() else {
        model.error = Some("Live stream runtime is unavailable for reconfiguration.".to_string());
        model.status = Some("Could not update stream settings right now.".to_string());
        return Task::none();
    };

    model.applying_stream_settings = true;
    model.error = None;
    model.status = Some(format!(
        "Applying stream settings: {}.",
        requested_settings.summary()
    ));

    cosmic::task::future(async move {
        cosmic::action::app(Message::StreamSettingsApplied(
            runtime
                .apply_settings(requested_settings)
                .map(|pid| (requested_settings, pid)),
        ))
    })
}
