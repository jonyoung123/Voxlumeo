//! Broadcast output service: lifecycle of the loopback overlay server,
//! its persisted settings (enabled, preferred port, access token) and the
//! status shown to the operator. Independent of audio and recognition.
//!
//! The token is stored locally so the OBS URL stays stable across launches;
//! rotating it immediately disconnects existing browser sources.

pub mod server;

use std::net::Ipv4Addr;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde::{Deserialize, Serialize};
use tokio::net::TcpListener;
use tokio::sync::{Mutex, watch};

use crate::presentation::program::RenderPayload;
use crate::presentation::random_hex;
use server::{ClientsChanged, Shared};

pub const DEFAULT_PORT: u16 = 17890;
pub const EVENT_BROADCAST_STATUS: &str = "broadcast:status";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BroadcastConfig {
    pub enabled: bool,
    pub port: u16,
    pub token: String,
}

fn valid_token(token: &str) -> bool {
    token.len() == 64 && token.chars().all(|c| c.is_ascii_hexdigit())
}

impl BroadcastConfig {
    fn fresh() -> Self {
        Self {
            enabled: false,
            port: DEFAULT_PORT,
            // Never fall back to a predictable token: an empty one is
            // invalid and start() generates a fresh token or refuses.
            token: random_hex(32).unwrap_or_default(),
        }
    }

    fn load(path: Option<&PathBuf>) -> Self {
        let loaded = path
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|bytes| serde_json::from_slice::<BroadcastConfig>(&bytes).ok())
            .filter(|c| valid_token(&c.token) && c.port >= 1024);
        loaded.unwrap_or_else(Self::fresh)
    }

    fn save(&self, path: Option<&PathBuf>) {
        let Some(path) = path else { return };
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(bytes) = serde_json::to_vec_pretty(self)
            && let Err(err) = std::fs::write(path, bytes)
        {
            log::warn!("could not save broadcast settings: {err}");
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum OverlayState {
    Stopped,
    Running,
    Error,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct OverlayIssue {
    pub code: String,
    pub message: String,
}

/// Operator-only status. Contains the tokenised URL: never send it to the
/// overlay or projector, and never log it.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct OverlayStatus {
    pub state: OverlayState,
    pub enabled: bool,
    pub url: Option<String>,
    pub preferred_port: u16,
    pub port: Option<u16>,
    pub clients: usize,
    pub max_clients: usize,
    pub issue: Option<OverlayIssue>,
}

struct Running {
    port: u16,
    stop: watch::Sender<bool>,
    task: tauri::async_runtime::JoinHandle<()>,
}

struct Inner {
    config: BroadcastConfig,
    running: Option<Running>,
    issue: Option<OverlayIssue>,
}

pub struct BroadcastService {
    inner: Mutex<Inner>,
    config_path: Option<PathBuf>,
    clients: Arc<AtomicUsize>,
}

impl BroadcastService {
    pub fn new(config_path: Option<PathBuf>) -> Self {
        let config = BroadcastConfig::load(config_path.as_ref());
        config.save(config_path.as_ref());
        Self {
            inner: Mutex::new(Inner {
                config,
                running: None,
                issue: None,
            }),
            config_path,
            clients: Arc::new(AtomicUsize::new(0)),
        }
    }

    pub async fn enabled(&self) -> bool {
        self.inner.lock().await.config.enabled
    }

    fn status_of(&self, inner: &Inner) -> OverlayStatus {
        let port = inner.running.as_ref().map(|r| r.port);
        OverlayStatus {
            state: match (&inner.running, &inner.issue) {
                (Some(_), _) => OverlayState::Running,
                (None, Some(_)) => OverlayState::Error,
                (None, None) => OverlayState::Stopped,
            },
            enabled: inner.config.enabled,
            url: port.map(|p| format!("http://127.0.0.1:{p}/overlay/{}/", inner.config.token)),
            preferred_port: inner.config.port,
            port,
            clients: if port.is_some() {
                self.clients.load(Ordering::SeqCst)
            } else {
                0
            },
            max_clients: server::MAX_CLIENTS,
            issue: inner.issue.clone(),
        }
    }

    pub async fn status(&self) -> OverlayStatus {
        let inner = self.inner.lock().await;
        self.status_of(&inner)
    }

    async fn stop_locked(&self, inner: &mut Inner) {
        if let Some(running) = inner.running.take() {
            let _ = running.stop.send(true);
            if tokio::time::timeout(std::time::Duration::from_secs(3), running.task)
                .await
                .is_err()
            {
                log::warn!("overlay server did not stop within 3 s");
            }
        }
        self.clients.store(0, Ordering::SeqCst);
    }

    async fn start_locked(
        &self,
        inner: &mut Inner,
        program: watch::Receiver<Arc<RenderPayload>>,
        any_port: bool,
        on_clients: ClientsChanged,
    ) {
        self.stop_locked(inner).await;
        if !valid_token(&inner.config.token) {
            match random_hex(32) {
                Ok(token) => inner.config.token = token,
                Err(_) => {
                    inner.issue = Some(OverlayIssue {
                        code: "no_randomness".into(),
                        message:
                            "The overlay could not create a private access key on this computer."
                                .into(),
                    });
                    return;
                }
            }
        }
        let wanted = if any_port { 0 } else { inner.config.port };
        let listener = match TcpListener::bind((Ipv4Addr::LOCALHOST, wanted)).await {
            Ok(listener) => listener,
            Err(err) => {
                inner.issue = Some(if err.kind() == std::io::ErrorKind::AddrInUse {
                    OverlayIssue {
                        code: "port_in_use".into(),
                        message: format!(
                            "Port {wanted} is already used by another application. Choose another port or let Voxlumeo pick a free one."
                        ),
                    }
                } else {
                    OverlayIssue {
                        code: "bind_failed".into(),
                        message: "The overlay could not start on this computer's local address."
                            .into(),
                    }
                });
                return;
            }
        };
        let Ok(port) = listener.local_addr().map(|a| a.port()) else {
            inner.issue = Some(OverlayIssue {
                code: "bind_failed".into(),
                message: "The overlay could not start on this computer's local address.".into(),
            });
            return;
        };
        if any_port {
            // Keep the chosen port so the OBS URL stays the same next time.
            inner.config.port = port;
        }
        inner.config.enabled = true;
        inner.config.save(self.config_path.as_ref());
        inner.issue = None;
        let (stop, stop_rx) = watch::channel(false);
        let shared = Shared {
            token: Arc::from(inner.config.token.as_str()),
            port,
            program,
            clients: self.clients.clone(),
            shutdown: stop_rx,
            on_clients,
        };
        let task = tauri::async_runtime::spawn(server::serve(listener, shared));
        inner.running = Some(Running { port, stop, task });
    }

    pub async fn start(
        &self,
        program: watch::Receiver<Arc<RenderPayload>>,
        any_port: bool,
        on_clients: ClientsChanged,
    ) -> OverlayStatus {
        let mut inner = self.inner.lock().await;
        self.start_locked(&mut inner, program, any_port, on_clients)
            .await;
        self.status_of(&inner)
    }

    pub async fn stop(&self) -> OverlayStatus {
        let mut inner = self.inner.lock().await;
        self.stop_locked(&mut inner).await;
        inner.issue = None;
        inner.config.enabled = false;
        inner.config.save(self.config_path.as_ref());
        self.status_of(&inner)
    }

    /// Stop without changing the persisted "enabled" flag (app exit).
    pub async fn shutdown(&self) {
        let mut inner = self.inner.lock().await;
        self.stop_locked(&mut inner).await;
    }

    pub async fn rotate_token(
        &self,
        program: watch::Receiver<Arc<RenderPayload>>,
        on_clients: ClientsChanged,
    ) -> crate::errors::AppResult<OverlayStatus> {
        let mut inner = self.inner.lock().await;
        inner.config.token = random_hex(32)?;
        inner.config.save(self.config_path.as_ref());
        if inner.running.is_some() {
            self.start_locked(&mut inner, program, false, on_clients)
                .await;
        }
        Ok(self.status_of(&inner))
    }

    pub async fn set_port(
        &self,
        port: u16,
        program: watch::Receiver<Arc<RenderPayload>>,
        on_clients: ClientsChanged,
    ) -> crate::errors::AppResult<OverlayStatus> {
        if port < 1024 {
            return Err(crate::errors::AppError::InvalidInput(
                "choose a port from 1024 to 65535",
            ));
        }
        let mut inner = self.inner.lock().await;
        inner.config.port = port;
        inner.config.save(self.config_path.as_ref());
        if inner.running.is_some() || inner.issue.is_some() {
            self.start_locked(&mut inner, program, false, on_clients)
                .await;
        }
        Ok(self.status_of(&inner))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presentation::program::{OutputTarget, ProgramState};

    fn program() -> watch::Receiver<Arc<RenderPayload>> {
        let (_tx, rx) = watch::channel(Arc::new(
            ProgramState::new("e".into()).render(OutputTarget::Overlay),
        ));
        rx
    }

    fn noop() -> ClientsChanged {
        Arc::new(|_| {})
    }

    #[tokio::test]
    async fn persists_token_and_reports_port_conflicts() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("broadcast.json");
        let service = BroadcastService::new(Some(path.clone()));
        let token = service.inner.lock().await.config.token.clone();
        assert!(valid_token(&token));
        assert_eq!(
            BroadcastService::new(Some(path.clone()))
                .inner
                .lock()
                .await
                .config
                .token,
            token
        );

        let blocker = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let taken = blocker.local_addr().unwrap().port();
        service.set_port(taken, program(), noop()).await.unwrap();
        let status = service.start(program(), false, noop()).await;
        assert_eq!(status.state, OverlayState::Error);
        assert_eq!(status.issue.unwrap().code, "port_in_use");
        assert!(status.url.is_none());

        let status = service.start(program(), true, noop()).await;
        assert_eq!(status.state, OverlayState::Running);
        let url = status.url.unwrap();
        assert!(url.starts_with("http://127.0.0.1:"), "loopback only");
        assert!(url.contains(&token));
        assert_ne!(
            status.preferred_port, taken,
            "the free port becomes the preferred one"
        );

        let rotated = service.rotate_token(program(), noop()).await.unwrap();
        assert!(!rotated.url.unwrap().contains(&token));
        let stopped = service.stop().await;
        assert_eq!(stopped.state, OverlayState::Stopped);
        assert!(!stopped.enabled);
    }
}
