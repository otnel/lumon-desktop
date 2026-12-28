//! UI-facing update state. Network and disk work happens on worker threads;
//! `updater::poll` drains events into this state on the UI thread.

use std::sync::mpsc::{self, Receiver, Sender};

use super::install::PreparedUpdate;
use super::manifest::UpdateInfo;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpdaterStatus {
    Idle,
    Checking,
    Downloading,
    Ready,
    UpToDate,
    Error,
}

pub enum UpdaterEvent {
    UpdateFound(UpdateInfo),
    Progress {
        downloaded: u64,
        total: u64,
    },
    Ready(PreparedUpdate),
    UpToDate {
        checked_at: u64,
    },
    Failed(String),
}

pub struct UpdaterState {
    pub(super) rx: Receiver<UpdaterEvent>,
    pub(super) tx: Sender<UpdaterEvent>,
    pub status: UpdaterStatus,
    pub available: Option<UpdateInfo>,
    pub prepared: Option<PreparedUpdate>,
    pub error: Option<String>,
    pub downloaded: u64,
    pub total: u64,
    pub last_checked: Option<u64>,
    /// Version prepared by the persistent shell updater (shell-hosted mode);
    /// the legacy `prepared` handle stays `None` because the shell owns it.
    pub hosted_version: Option<String>,
    /// Persisted user preference: check and stage updates automatically.
    pub auto_check: bool,
}

impl Default for UpdaterState {
    fn default() -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            rx,
            tx,
            status: UpdaterStatus::Idle,
            available: None,
            prepared: None,
            error: None,
            downloaded: 0,
            total: 0,
            last_checked: None,
            hosted_version: None,
            auto_check: true,
        }
    }
}

impl UpdaterState {
    pub fn is_busy(&self) -> bool {
        matches!(
            self.status,
            UpdaterStatus::Checking | UpdaterStatus::Downloading
        )
    }

    pub fn pending_version(&self) -> Option<&str> {
        self.hosted_version
            .as_deref()
            .or_else(|| {
                self.prepared
                    .as_ref()
                    .map(|prepared| prepared.info.version.as_str())
            })
            .or_else(|| self.available.as_ref().map(|info| info.version.as_str()))
    }

    pub fn progress_fraction(&self) -> f32 {
        if self.total == 0 {
            return match self.status {
                UpdaterStatus::Ready => 1.0,
                _ => 0.0,
            };
        }
        (self.downloaded as f64 / self.total as f64).clamp(0.0, 1.0) as f32
    }

    pub fn status_text(&self) -> String {
        match self.status {
            UpdaterStatus::Idle => "Sin comprobar".to_string(),
            UpdaterStatus::Checking => "Buscando…".to_string(),
            UpdaterStatus::Downloading => match self.pending_version() {
                Some(version) => format!(
                    "Descargando v{}… {}%",
                    version,
                    (self.progress_fraction() * 100.0).round() as u32
                ),
                None => "Descargando actualización…".to_string(),
            },
            UpdaterStatus::Ready => match self.pending_version() {
                Some(version) => format!("v{version} lista para instalar"),
                None => "Actualización lista para instalar".to_string(),
            },
            UpdaterStatus::UpToDate => "Al día".to_string(),
            UpdaterStatus::Error => "No se pudo comprobar".to_string(),
        }
    }

}
