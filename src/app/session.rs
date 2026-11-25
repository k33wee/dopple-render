//! Everything that exists only while a mirror is live.
//!
//! Dropping a session shuts down its API server, so the applet only has to
//! clear its `Option<Session>` to stop mirroring.

use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use crate::app::screencast::GstRuntime;
use crate::app::server::{ServerSecurityMode, TlsStatus};

#[derive(Clone, Debug)]
pub struct Session {
    /// Diagnostic details of the PipeWire stream and server, shown on demand.
    pub info: String,
    /// Port the viewer page and API are served on.
    pub port: u16,
    pub pid: Option<u32>,
    pub gst_runtime: Option<GstRuntime>,
    pub security_mode: ServerSecurityMode,
    pub tls: Option<TlsStatus>,
    /// Token that lets the portal restore this source without asking again.
    pub restore_token: Option<String>,
    pub is_window_share: bool,
    /// Whether the shared source has geometry a pointer can be mapped onto.
    pub shared_source_pointer_target_available: bool,
    /// Read by the input handler on every remote event.
    pub pointer_enabled: Arc<AtomicBool>,
    /// Sends the shutdown signal when the session is dropped.
    pub shutdown_tx: Option<std::sync::mpsc::Sender<()>>,
}

impl Session {
    #[must_use]
    pub fn pointer_enabled(&self) -> bool {
        self.pointer_enabled
            .load(std::sync::atomic::Ordering::Relaxed)
    }

    pub fn set_pointer_enabled(&self, enabled: bool) {
        self.pointer_enabled
            .store(enabled, std::sync::atomic::Ordering::Relaxed);
    }

    /// Where the certificate in use came from, for HTTPS sessions.
    #[must_use]
    pub fn tls_note(&self) -> Option<String> {
        let tls = self.tls.as_ref()?;
        let verb = if tls.reused_existing {
            "in use"
        } else {
            "generated"
        };
        Some(format!(
            "TLS certificate {verb}: {}",
            tls.cert_path.display()
        ))
    }

    /// Stops the pipeline now, rather than when the API server finishes shutting down.
    pub fn stop_pipeline(&self) {
        if let Some(runtime) = &self.gst_runtime {
            runtime.stop();
        }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        if let Some(tx) = self.shutdown_tx.take() {
            // The server may already be gone; nothing to signal then.
            let _ = tx.send(());
        }
    }
}
