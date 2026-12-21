//! NDI® output (Phase 9, ADR-0010): a transparent video source on the local
//! network showing exactly the approved program, like the OBS overlay.
//!
//! - **Off by default.** Turning it on makes a source visible to other
//!   devices on the network (NDI announces itself with mDNS).
//! - **Same content contract.** The worker subscribes to the overlay's
//!   approved `RenderPayload` stream and draws it with
//!   `presentation::frame`. Previews, transcripts, suggestions and errors
//!   never reach it.
//! - **Only on change.** A frame is rendered when the program revision or
//!   style changes. The last frame is re-sent once a second as a keep-alive
//!   (NDI also gives late receivers the last frame).
//! - **User-installed runtime** (`runtime.rs`); without it the status says
//!   so and links to the official download.
//! - Lifecycle is separate from listening and from the program: starting or
//!   stopping NDI changes neither.
//!
//! NDI® is a registered trademark of Vizrt NDI AB.

pub mod runtime;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tokio::sync::watch;

use crate::errors::{AppError, AppResult};
use crate::presentation::frame::{Frame, render};
use crate::presentation::program::RenderPayload;

pub const EVENT_NDI_STATUS: &str = "ndi:status";
pub const DEFAULT_SOURCE_NAME: &str = "Voxlumeo Program";
const KEEP_ALIVE: Duration = Duration::from_secs(1);
const POLL: Duration = Duration::from_millis(30);
const MAX_NAME: usize = 48;

/// Where frames go. The real one wraps an NDI sender; tests use a fake.
pub trait FrameSink: Send {
    fn send(&mut self, frame: &Frame);
    fn connections(&mut self) -> u32;
    /// The full name receivers list, e.g. "STUDIO-MAC.LOCAL (Voxlumeo Program)".
    fn network_name(&self) -> Option<String> {
        None
    }
}

/// This computer's address on the network it uses by default (for adding it
/// by hand in NDI Access Manager on another computer). Asks the OS which
/// interface would reach a documentation-only address; no packet is sent.
pub fn local_addresses() -> Vec<String> {
    let probe = std::net::UdpSocket::bind("0.0.0.0:0").and_then(|s| {
        s.connect("192.0.2.1:9")?;
        s.local_addr()
    });
    match probe {
        Ok(addr) if !addr.ip().is_loopback() && !addr.ip().is_unspecified() => {
            vec![addr.ip().to_string()]
        }
        _ => Vec::new(),
    }
}

pub struct RuntimeInfo {
    pub version: Option<String>,
}

pub trait NdiBackend: Send + Sync {
    fn probe(&self) -> Result<RuntimeInfo, String>;
    fn open(&self, source_name: &str) -> AppResult<Box<dyn FrameSink>>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NdiResolution {
    Hd720,
    Hd1080,
    Uhd2160,
    /// 1080 × 1920, for vertical (phone-first) productions.
    Vertical1080,
}

impl NdiResolution {
    pub fn size(self) -> (u32, u32) {
        match self {
            Self::Hd720 => (1280, 720),
            Self::Hd1080 => (1920, 1080),
            Self::Uhd2160 => (3840, 2160),
            Self::Vertical1080 => (1080, 1920),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct NdiConfig {
    /// Restart the source on launch (it starts blank, like every output).
    pub enabled: bool,
    pub source_name: String,
    pub resolution: NdiResolution,
}

impl Default for NdiConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            source_name: DEFAULT_SOURCE_NAME.into(),
            resolution: NdiResolution::Hd1080,
        }
    }
}

/// Letters, digits, spaces and `-_.`; NDI adds the computer name itself
/// ("MY-MAC (Voxlumeo Program)"), so brackets are not allowed.
pub fn valid_source_name(name: &str) -> bool {
    let trimmed = name.trim();
    !trimmed.is_empty()
        && trimmed.chars().count() <= MAX_NAME
        && trimmed
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.'))
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct NdiStatus {
    pub runtime_found: bool,
    pub runtime_version: Option<String>,
    /// Why the runtime is unavailable, in plain words.
    pub runtime_message: Option<String>,
    pub download_url: &'static str,
    pub running: bool,
    pub config: NdiConfig,
    pub receivers: u32,
    pub message: Option<String>,
    /// While sending: the name receivers list.
    pub network_name: Option<String>,
    /// This computer's network address(es), for adding it by hand on a receiver.
    pub addresses: Vec<String>,
}

struct Worker {
    stop: Arc<AtomicBool>,
    handle: JoinHandle<()>,
}

/// Called when the status changes in the background (receiver count);
/// the app then reads `status()` and tells the operator window.
pub type Notify = Arc<dyn Fn() + Send + Sync>;

pub struct NdiService {
    path: Option<PathBuf>,
    backend: Arc<dyn NdiBackend>,
    config: Mutex<NdiConfig>,
    worker: Mutex<Option<Worker>>,
    receivers: Arc<Mutex<u32>>,
    message: Mutex<Option<String>>,
    network_name: Mutex<Option<String>>,
}

impl NdiService {
    pub fn new(path: Option<PathBuf>, backend: Arc<dyn NdiBackend>) -> Self {
        let config = path
            .as_ref()
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|bytes| serde_json::from_slice::<NdiConfig>(&bytes).ok())
            .filter(|c| valid_source_name(&c.source_name))
            .unwrap_or_default();
        Self {
            path,
            backend,
            config: Mutex::new(config),
            worker: Mutex::new(None),
            receivers: Arc::new(Mutex::new(0)),
            message: Mutex::new(None),
            network_name: Mutex::new(None),
        }
    }

    fn save(&self, config: &NdiConfig) {
        if let Some(path) = &self.path {
            if let Some(dir) = path.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            if let Ok(bytes) = serde_json::to_vec_pretty(config)
                && let Err(err) = std::fs::write(path, bytes)
            {
                log::warn!("could not save NDI settings: {err}");
            }
        }
    }

    pub fn config(&self) -> NdiConfig {
        self.config
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub fn running(&self) -> bool {
        self.worker
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .is_some_and(|w| !w.handle.is_finished())
    }

    pub fn status(&self) -> NdiStatus {
        let probe = self.backend.probe();
        NdiStatus {
            runtime_found: probe.is_ok(),
            runtime_version: probe.as_ref().ok().and_then(|i| i.version.clone()),
            runtime_message: probe.err(),
            download_url: runtime::DOWNLOAD_URL,
            running: self.running(),
            config: self.config(),
            receivers: if self.running() {
                *self.receivers.lock().unwrap_or_else(|e| e.into_inner())
            } else {
                0
            },
            message: self
                .message
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone(),
            network_name: if self.running() {
                self.network_name
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .clone()
            } else {
                None
            },
            addresses: local_addresses(),
        }
    }

    /// Start (or restart) the source with the saved settings.
    pub fn start(
        &self,
        program: watch::Receiver<Arc<RenderPayload>>,
        notify: Notify,
    ) -> AppResult<NdiStatus> {
        self.stop_worker();
        let config = self.config();
        let sink = match self.backend.open(config.source_name.trim()) {
            Ok(sink) => sink,
            Err(err) => {
                *self.message.lock().unwrap_or_else(|e| e.into_inner()) = Some(err.user_message());
                return Err(err);
            }
        };
        *self.message.lock().unwrap_or_else(|e| e.into_inner()) = None;
        *self.receivers.lock().unwrap_or_else(|e| e.into_inner()) = 0;
        *self.network_name.lock().unwrap_or_else(|e| e.into_inner()) = sink.network_name();
        let stop = Arc::new(AtomicBool::new(false));
        let handle = spawn_worker(
            sink,
            program,
            config.resolution.size(),
            stop.clone(),
            self.receivers.clone(),
            notify,
        )?;
        *self.worker.lock().unwrap_or_else(|e| e.into_inner()) = Some(Worker { stop, handle });
        Ok(self.status())
    }

    fn stop_worker(&self) {
        let worker = self.worker.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some(worker) = worker {
            worker.stop.store(true, Ordering::SeqCst);
            let _ = worker.handle.join();
        }
        *self.receivers.lock().unwrap_or_else(|e| e.into_inner()) = 0;
    }

    /// Turn on: remember the choice, then start.
    pub fn enable(
        &self,
        program: watch::Receiver<Arc<RenderPayload>>,
        notify: Notify,
    ) -> AppResult<NdiStatus> {
        if let Err(message) = self.backend.probe() {
            *self.message.lock().unwrap_or_else(|e| e.into_inner()) = Some(message);
            return Err(AppError::Missing("the NDI runtime (install NDI Tools)"));
        }
        let mut config = self.config();
        config.enabled = true;
        self.save(&config);
        *self.config.lock().unwrap_or_else(|e| e.into_inner()) = config;
        self.start(program, notify)
    }

    /// Turn off: stop the source and remember the choice.
    pub fn disable(&self) -> NdiStatus {
        self.stop_worker();
        let mut config = self.config();
        config.enabled = false;
        self.save(&config);
        *self.config.lock().unwrap_or_else(|e| e.into_inner()) = config;
        *self.message.lock().unwrap_or_else(|e| e.into_inner()) = None;
        self.status()
    }

    /// Change name or resolution; a running source restarts to apply them.
    pub fn configure(
        &self,
        source_name: &str,
        resolution: NdiResolution,
        program: watch::Receiver<Arc<RenderPayload>>,
        notify: Notify,
    ) -> AppResult<NdiStatus> {
        if !valid_source_name(source_name) {
            return Err(AppError::InvalidInput(
                "NDI source name (1–48 letters, digits, spaces, - _ .)",
            ));
        }
        let mut config = self.config();
        config.source_name = source_name.trim().to_owned();
        config.resolution = resolution;
        self.save(&config);
        *self.config.lock().unwrap_or_else(|e| e.into_inner()) = config;
        if self.running() {
            self.start(program, notify)
        } else {
            Ok(self.status())
        }
    }

    /// App exit: stop sending but keep the "enabled" choice.
    pub fn shutdown(&self) {
        self.stop_worker();
    }
}

fn spawn_worker(
    mut sink: Box<dyn FrameSink>,
    mut program: watch::Receiver<Arc<RenderPayload>>,
    (width, height): (u32, u32),
    stop: Arc<AtomicBool>,
    receivers: Arc<Mutex<u32>>,
    notify: Notify,
) -> AppResult<JoinHandle<()>> {
    std::thread::Builder::new()
        .name("ndi-output".into())
        .spawn(move || {
            let mut current = program.borrow_and_update().clone();
            let mut frame = render(&current, width, height);
            sink.send(&frame);
            let mut last_sent = Instant::now();
            let mut last_poll = Instant::now();
            while !stop.load(Ordering::SeqCst) {
                match program.has_changed() {
                    Ok(true) => {
                        let next = program.borrow_and_update().clone();
                        // Re-render only for a new revision or style.
                        if next.revision != current.revision
                            || next.epoch != current.epoch
                            || next.style != current.style
                            || next.visible != current.visible
                        {
                            current = next;
                            frame = render(&current, width, height);
                            sink.send(&frame);
                            last_sent = Instant::now();
                        }
                    }
                    Ok(false) => {}
                    // The program state is gone (app exiting).
                    Err(_) => break,
                }
                if last_sent.elapsed() >= KEEP_ALIVE {
                    sink.send(&frame);
                    last_sent = Instant::now();
                }
                if last_poll.elapsed() >= KEEP_ALIVE {
                    last_poll = Instant::now();
                    let count = sink.connections();
                    let mut shared = receivers.lock().unwrap_or_else(|e| e.into_inner());
                    if *shared != count {
                        *shared = count;
                        drop(shared);
                        notify();
                    }
                }
                std::thread::sleep(POLL);
            }
        })
        .map_err(|e| AppError::Internal(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presentation::program::OutputStyle;
    use std::sync::atomic::AtomicU32;

    #[derive(Default)]
    struct Counts {
        sent: AtomicU32,
        opened: AtomicU32,
        last_visible_pixels: AtomicU32,
    }

    struct FakeSink(Arc<Counts>);
    impl FrameSink for FakeSink {
        fn send(&mut self, frame: &Frame) {
            self.0.sent.fetch_add(1, Ordering::SeqCst);
            let opaque = frame
                .bgra
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|p| p[3] > 0)
                .count() as u32;
            self.0.last_visible_pixels.store(opaque, Ordering::SeqCst);
        }
        fn connections(&mut self) -> u32 {
            2
        }
    }

    struct FakeBackend {
        installed: bool,
        counts: Arc<Counts>,
    }
    impl NdiBackend for FakeBackend {
        fn probe(&self) -> Result<RuntimeInfo, String> {
            if self.installed {
                Ok(RuntimeInfo {
                    version: Some("NDI SDK TEST 6.0".into()),
                })
            } else {
                Err("The NDI runtime is not installed.".into())
            }
        }
        fn open(&self, _: &str) -> AppResult<Box<dyn FrameSink>> {
            self.counts.opened.fetch_add(1, Ordering::SeqCst);
            Ok(Box::new(FakeSink(self.counts.clone())))
        }
    }

    fn payload(revision: u64, visible: bool) -> Arc<RenderPayload> {
        Arc::new(RenderPayload {
            epoch: "e".into(),
            revision,
            visible,
            kind: None,
            lines: vec!["Grace".into()],
            meta: None,
            style: OutputStyle::OVERLAY_DEFAULT,
        })
    }

    fn quiet() -> Notify {
        Arc::new(|| {})
    }

    #[test]
    fn without_the_runtime_it_explains_and_stays_off() {
        let dir = tempfile::tempdir().unwrap();
        let counts = Arc::new(Counts::default());
        let svc = NdiService::new(
            Some(dir.path().join("ndi.json")),
            Arc::new(FakeBackend {
                installed: false,
                counts: counts.clone(),
            }),
        );
        let status = svc.status();
        assert!(!status.runtime_found && !status.running);
        assert!(status.runtime_message.unwrap().contains("not installed"));
        let (_tx, rx) = watch::channel(payload(1, false));
        assert!(matches!(svc.enable(rx, quiet()), Err(AppError::Missing(_))));
        assert!(
            !svc.config().enabled,
            "a failed start is not remembered as on"
        );
        assert_eq!(counts.opened.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn sends_only_on_change_and_keeps_alive() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("ndi.json");
        let counts = Arc::new(Counts::default());
        let backend = Arc::new(FakeBackend {
            installed: true,
            counts: counts.clone(),
        });
        let svc = NdiService::new(Some(path.clone()), backend.clone());
        let (tx, rx) = watch::channel(payload(1, false));
        let notified = Arc::new(AtomicU32::new(0));
        let notified2 = notified.clone();
        let status = svc
            .configure("Main Hall", NdiResolution::Hd720, rx.clone(), quiet())
            .and_then(|_| {
                svc.enable(
                    rx,
                    Arc::new(move || {
                        notified2.fetch_add(1, Ordering::SeqCst);
                    }),
                )
            })
            .unwrap();
        assert!(status.running);
        std::thread::sleep(Duration::from_millis(150));
        assert_eq!(
            counts.sent.load(Ordering::SeqCst),
            1,
            "first (blank) frame only"
        );
        assert_eq!(
            counts.last_visible_pixels.load(Ordering::SeqCst),
            0,
            "blank is transparent"
        );

        // Same revision again: no new frame.
        tx.send(payload(1, false)).unwrap();
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(counts.sent.load(Ordering::SeqCst), 1);

        // Approved content goes live: one new frame with visible text.
        tx.send(payload(2, true)).unwrap();
        std::thread::sleep(Duration::from_millis(250));
        assert_eq!(counts.sent.load(Ordering::SeqCst), 2);
        assert!(counts.last_visible_pixels.load(Ordering::SeqCst) > 1000);

        // After a second: one keep-alive and the receiver count.
        std::thread::sleep(Duration::from_millis(1100));
        assert!(counts.sent.load(Ordering::SeqCst) >= 3);
        assert_eq!(
            notified.load(Ordering::SeqCst),
            1,
            "receiver change announced once"
        );
        assert_eq!(svc.status().receivers, 2);

        // Settings persist; "enabled" survives a restart of the app.
        let reloaded = NdiService::new(Some(path.clone()), backend.clone());
        assert_eq!(reloaded.config().source_name, "Main Hall");
        assert_eq!(reloaded.config().resolution, NdiResolution::Hd720);
        assert!(reloaded.config().enabled);

        let off = svc.disable();
        assert!(!off.running && !off.config.enabled && off.receivers == 0);
        let sent = counts.sent.load(Ordering::SeqCst);
        let _ = tx.send(payload(3, true)); // no receivers left once stopped
        std::thread::sleep(Duration::from_millis(150));
        assert_eq!(
            counts.sent.load(Ordering::SeqCst),
            sent,
            "nothing sent after stop"
        );
    }

    #[test]
    fn rejects_unsafe_names() {
        assert!(valid_source_name("Voxlumeo Program"));
        assert!(valid_source_name("Main-Hall_2.0"));
        assert!(!valid_source_name(""));
        assert!(!valid_source_name("Bad (name)"));
        assert!(!valid_source_name(&"x".repeat(49)));
        assert!(!valid_source_name("line\nbreak"));
    }
}
