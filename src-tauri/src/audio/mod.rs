//! The single application-wide audio session (AGENTS.md §6).
//!
//! Threading and ownership:
//! - **Owner thread** (`vx-audio`) owns the CPAL stream, which must not move
//!   between threads. All session changes go through its command channel,
//!   one at a time, so there is never more than one capture stream.
//! - **Capture callback** (CPAL's real-time thread) only converts, mixes to
//!   mono and pushes into a lock-free ring (`capture.rs`).
//! - **Processing thread** (`vx-audio-process`, one per open stream)
//!   resamples to 16 kHz, keeps the bounded history, runs VAD, emits levels
//!   and feeds the recognition sink (`processor.rs`).
//!
//! Lifecycle: idle → starting → listening ⇄ paused → stopping → idle.
//! A lost device or invalidated stream moves to `interrupted`: capture is
//! released, the session is kept, and Resume or Switch input reopens it.
//! Stop releases the hardware, clears the history and drops the sink
//! (which cancels recognition). Nothing here is ever written to disk.

mod capture;
pub mod devices;
pub mod dsp;
pub mod permission;
mod processor;
pub mod ring;
pub mod vad;

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

pub use devices::AudioDevice;
pub use permission::Permission;

use crate::errors::{AppError, AppResult};
use processor::{Inputs, Processor};
use ring::PcmRing;

/// Bounded history of 16 kHz audio kept in memory (AGENTS.md: 20–30 s).
pub const HISTORY_SECONDS: usize = 30;
const REPLY_TIMEOUT: Duration = Duration::from_secs(15);
pub const MIN_GAIN: f32 = 0.25;
pub const MAX_GAIN: f32 = 8.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SessionState {
    Idle,
    Starting,
    Listening,
    Paused,
    Interrupted,
    Stopping,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AudioIssue {
    pub code: String,
    pub message: String,
}

impl AudioIssue {
    pub fn new(code: &str, message: &str) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
        }
    }

    fn from_error(err: &AppError) -> Self {
        Self {
            code: err.code().into(),
            message: err.user_message(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioSnapshot {
    pub state: SessionState,
    pub session_id: Option<String>,
    pub device: Option<AudioDevice>,
    /// Active listening time (pauses excluded), milliseconds.
    pub elapsed_ms: u64,
    pub input_rate: Option<u32>,
    pub channels: Option<u16>,
    pub gain: f32,
    pub permission: Permission,
    pub issue: Option<AudioIssue>,
}

impl AudioSnapshot {
    fn idle(gain: f32) -> Self {
        Self {
            state: SessionState::Idle,
            session_id: None,
            device: None,
            elapsed_ms: 0,
            input_rate: None,
            channels: None,
            gain,
            permission: Permission::Unknown,
            issue: None,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LevelUpdate {
    pub session_id: String,
    pub rms_db: f32,
    pub peak_db: f32,
    /// 0–100 meter position.
    pub level: u8,
    /// Voice activity in the latest frame.
    pub active: bool,
    pub clipping: bool,
    pub elapsed_ms: u64,
}

pub enum AudioEvent {
    Status(AudioSnapshot),
    Level(LevelUpdate),
}

pub type Emit = Arc<dyn Fn(AudioEvent) + Send + Sync>;

/// Receives 16 kHz mono audio for one listening session (recognition).
/// Called on the processing thread; implementations must not block.
pub trait AudioSink: Send {
    /// `start` is the absolute index of `samples[0]` since the session began;
    /// `vad` holds one decision per completed 30 ms frame in this block.
    fn on_audio(&mut self, start: u64, samples: &[f32], vad: &[bool]);
}

pub type SharedSink = Arc<Mutex<Option<Box<dyn AudioSink>>>>;
/// Creates the recognition sink for a new session (None: capture only).
pub type SinkFactory = Arc<dyn Fn(&str) -> Option<Box<dyn AudioSink>> + Send + Sync>;

#[derive(Debug, Default, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListeningConfig {
    pub device_id: Option<String>,
    pub gain: Option<f32>,
}

/// Active-time clock: runs while listening, frozen while paused.
#[derive(Default)]
pub struct Clock {
    inner: Mutex<(Duration, Option<Instant>)>,
}

impl Clock {
    fn run(&self) {
        let mut c = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if c.1.is_none() {
            c.1 = Some(Instant::now());
        }
    }
    fn freeze(&self) {
        let mut c = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(since) = c.1.take() {
            c.0 += since.elapsed();
        }
    }
    fn reset(&self) {
        *self.inner.lock().unwrap_or_else(|e| e.into_inner()) = (Duration::ZERO, None);
    }
    pub fn elapsed_ms(&self) -> u64 {
        let c = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let total = c.0 + c.1.map(|s| s.elapsed()).unwrap_or_default();
        total.as_millis() as u64
    }
}

pub struct Shared {
    pub snapshot: Mutex<AudioSnapshot>,
    pub ring: Mutex<PcmRing>,
    pub clock: Clock,
}

impl Shared {
    pub fn with_elapsed(&self, mut snapshot: AudioSnapshot) -> AudioSnapshot {
        snapshot.elapsed_ms = self.clock.elapsed_ms();
        snapshot
    }

    /// Copy of recent 16 kHz audio `[from, to)` (absolute sample indexes).
    pub fn audio(&self, from: u64, to: u64) -> Option<Vec<f32>> {
        self.ring
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .slice(from, to)
    }
}

type Reply = mpsc::SyncSender<AppResult<AudioSnapshot>>;

enum Command {
    Start(ListeningConfig, Reply),
    Pause(String, Reply),
    Resume(String, Reply),
    Stop(String, Reply),
    Switch(String, Option<String>, Reply),
    SetGain(f32, Reply),
    StreamFailed(u64, cpal::ErrorKind),
    Shutdown(Reply),
}

pub struct AudioService {
    tx: Mutex<mpsc::Sender<Command>>,
    shared: Arc<Shared>,
    owner: Mutex<Option<JoinHandle<()>>>,
}

impl AudioService {
    pub fn new(emit: Emit, sinks: Option<SinkFactory>) -> AppResult<Self> {
        let shared = Arc::new(Shared {
            snapshot: Mutex::new(AudioSnapshot::idle(1.0)),
            ring: Mutex::new(PcmRing::new(dsp::TARGET_RATE as usize * HISTORY_SECONDS)),
            clock: Clock::default(),
        });
        let (tx, rx) = mpsc::channel();
        let owner = Owner {
            shared: shared.clone(),
            emit,
            sinks,
            tx: tx.clone(),
            gain: Arc::new(AtomicU32::new(1.0f32.to_bits())),
            session: None,
            generation: 0,
        };
        let join = std::thread::Builder::new()
            .name("vx-audio".into())
            .spawn(move || owner.run(rx))?;
        Ok(Self {
            tx: Mutex::new(tx),
            shared,
            owner: Mutex::new(Some(join)),
        })
    }

    pub fn shared(&self) -> Arc<Shared> {
        self.shared.clone()
    }

    pub fn snapshot(&self) -> AudioSnapshot {
        let mut snap = self
            .shared
            .snapshot
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        snap.permission = permission::microphone();
        self.shared.with_elapsed(snap)
    }

    fn request(&self, make: impl FnOnce(Reply) -> Command) -> AppResult<AudioSnapshot> {
        let (reply, answer) = mpsc::sync_channel(1);
        self.tx
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .send(make(reply))
            .map_err(|_| AppError::Internal("audio owner thread stopped".into()))?;
        answer
            .recv_timeout(REPLY_TIMEOUT)
            .map_err(|_| AppError::Internal("audio owner thread did not answer".into()))?
    }

    // Blocking calls: run them off the IPC thread (`commands::blocking`).
    pub fn start(&self, config: ListeningConfig) -> AppResult<AudioSnapshot> {
        self.request(|r| Command::Start(config, r))
    }
    pub fn pause(&self, session: String) -> AppResult<AudioSnapshot> {
        self.request(|r| Command::Pause(session, r))
    }
    pub fn resume(&self, session: String) -> AppResult<AudioSnapshot> {
        self.request(|r| Command::Resume(session, r))
    }
    pub fn stop(&self, session: String) -> AppResult<AudioSnapshot> {
        self.request(|r| Command::Stop(session, r))
    }
    pub fn switch_device(
        &self,
        session: String,
        device: Option<String>,
    ) -> AppResult<AudioSnapshot> {
        self.request(|r| Command::Switch(session, device, r))
    }
    pub fn set_gain(&self, gain: f32) -> AppResult<AudioSnapshot> {
        self.request(|r| Command::SetGain(gain, r))
    }

    /// Release the microphone and end the owner thread (app exit).
    pub fn shutdown(&self) {
        let _ = self.request(Command::Shutdown);
        if let Some(join) = self.owner.lock().unwrap_or_else(|e| e.into_inner()).take() {
            let _ = join.join();
        }
    }
}

struct Session {
    id: String,
    device_id: Option<String>,
    device: Option<AudioDevice>,
    input_rate: Option<u32>,
    channels: Option<u16>,
    paused: bool,
    capture: Option<Capture>,
    sink: SharedSink,
}

/// Field order matters: the processor stops before the stream is dropped.
struct Capture {
    /// Held for its Drop: stops and joins the processing thread.
    _processor: Processor,
    stream: cpal::Stream,
}

struct Owner {
    shared: Arc<Shared>,
    emit: Emit,
    sinks: Option<SinkFactory>,
    tx: mpsc::Sender<Command>,
    gain: Arc<AtomicU32>,
    session: Option<Session>,
    generation: u64,
}

impl Owner {
    fn run(mut self, rx: mpsc::Receiver<Command>) {
        while let Ok(command) = rx.recv() {
            match command {
                Command::Start(config, reply) => {
                    let result = self.start(config);
                    let _ = reply.send(result);
                }
                Command::Pause(id, reply) => {
                    let result = self.check(&id).and_then(|()| self.pause());
                    let _ = reply.send(result);
                }
                Command::Resume(id, reply) => {
                    let result = self.check(&id).and_then(|()| self.resume());
                    let _ = reply.send(result);
                }
                Command::Stop(id, reply) => {
                    let result = self.check(&id).map(|()| self.stop());
                    let _ = reply.send(result);
                }
                Command::Switch(id, device, reply) => {
                    let result = self.check(&id).and_then(|()| self.switch(device));
                    let _ = reply.send(result);
                }
                Command::SetGain(gain, reply) => {
                    let result = self.set_gain(gain);
                    let _ = reply.send(result);
                }
                Command::StreamFailed(generation, kind) => self.stream_failed(generation, kind),
                Command::Shutdown(reply) => {
                    let snapshot = self.stop();
                    let _ = reply.send(Ok(snapshot));
                    break;
                }
            }
        }
        // Channel closed or shutdown: make sure the hardware is released.
        self.session = None;
    }

    fn check(&self, id: &str) -> AppResult<()> {
        match &self.session {
            Some(s) if s.id == id => Ok(()),
            _ => Err(AppError::StaleSession),
        }
    }

    fn publish(&self) -> AudioSnapshot {
        let mut snap = AudioSnapshot::idle(f32::from_bits(self.gain.load(Ordering::Relaxed)));
        snap.permission = permission::microphone();
        if let Some(s) = &self.session {
            snap.session_id = Some(s.id.clone());
            snap.device = s.device.clone();
            snap.input_rate = s.input_rate;
            snap.channels = s.channels;
            snap.state = if s.capture.is_none() {
                SessionState::Interrupted
            } else if s.paused {
                SessionState::Paused
            } else {
                SessionState::Listening
            };
        }
        {
            let mut current = self
                .shared
                .snapshot
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            // Keep an issue raised by the processor (e.g. silent input) while
            // the same session continues; transitions below overwrite it.
            if current.session_id == snap.session_id && snap.issue.is_none() {
                snap.issue = current.issue.clone();
            }
            *current = snap.clone();
        }
        let snap = self.shared.with_elapsed(snap);
        (self.emit)(AudioEvent::Status(snap.clone()));
        snap
    }

    fn set_issue(&self, issue: Option<AudioIssue>) {
        self.shared
            .snapshot
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .issue = issue;
    }

    fn transitional(&self, state: SessionState) {
        let snap = {
            let mut current = self
                .shared
                .snapshot
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            current.state = state;
            current.clone()
        };
        (self.emit)(AudioEvent::Status(self.shared.with_elapsed(snap)));
    }

    fn open_capture(
        &mut self,
        session_id: &str,
        device_id: Option<&str>,
        sink: SharedSink,
    ) -> AppResult<(Capture, AudioDevice, u32, u16)> {
        if permission::microphone() == Permission::Denied {
            return Err(AppError::PermissionDenied);
        }
        self.generation += 1;
        let generation = self.generation;
        let tx = self.tx.clone();
        let opened = capture::open(device_id, move |kind| {
            let _ = tx.send(Command::StreamFailed(generation, kind));
        })?;
        let processor = Processor::spawn(Inputs {
            consumer: opened.consumer,
            rate: opened.rate,
            session_id: session_id.to_owned(),
            shared: self.shared.clone(),
            gain: self.gain.clone(),
            dropped: opened.dropped,
            emit: self.emit.clone(),
            sink,
        })?;
        Ok((
            Capture {
                _processor: processor,
                stream: opened.stream,
            },
            opened.device,
            opened.rate,
            opened.channels,
        ))
    }

    fn start(&mut self, config: ListeningConfig) -> AppResult<AudioSnapshot> {
        if self.session.is_some() {
            // One stream only: a second Start returns the current session.
            return Ok(self.publish());
        }
        if let Some(gain) = config.gain {
            self.store_gain(gain)?;
        }
        let id = crate::presentation::random_hex(8)?;
        self.shared
            .ring
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
        self.shared.clock.reset();
        {
            let mut snap = self
                .shared
                .snapshot
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            *snap = AudioSnapshot::idle(snap.gain);
            snap.state = SessionState::Starting;
        }
        self.transitional(SessionState::Starting);

        let sink = processor::new_sink();
        if let Some(factory) = &self.sinks {
            *sink.lock().unwrap_or_else(|e| e.into_inner()) = factory(&id);
        }
        match self.open_capture(&id, config.device_id.as_deref(), sink.clone()) {
            Ok((capture, device, rate, channels)) => {
                self.session = Some(Session {
                    id,
                    device_id: config.device_id,
                    device: Some(device),
                    input_rate: Some(rate),
                    channels: Some(channels),
                    paused: false,
                    capture: Some(capture),
                    sink,
                });
                self.shared.clock.run();
                self.set_issue(None);
                Ok(self.publish())
            }
            Err(err) => {
                let issue = AudioIssue::from_error(&err);
                let mut snap =
                    AudioSnapshot::idle(f32::from_bits(self.gain.load(Ordering::Relaxed)));
                snap.permission = permission::microphone();
                snap.issue = Some(issue);
                *self
                    .shared
                    .snapshot
                    .lock()
                    .unwrap_or_else(|e| e.into_inner()) = snap.clone();
                (self.emit)(AudioEvent::Status(snap));
                Err(err)
            }
        }
    }

    fn pause(&mut self) -> AppResult<AudioSnapshot> {
        use cpal::traits::StreamTrait;
        let Some(session) = self.session.as_mut() else {
            return Err(AppError::StaleSession);
        };
        if let Some(capture) = &session.capture
            && !session.paused
        {
            capture.stream.pause().map_err(capture::map_err)?;
        }
        session.paused = true;
        self.shared.clock.freeze();
        Ok(self.publish())
    }

    fn resume(&mut self) -> AppResult<AudioSnapshot> {
        use cpal::traits::StreamTrait;
        let (id, device_id, has_capture, sink) = match &self.session {
            Some(s) => (
                s.id.clone(),
                s.device_id.clone(),
                s.capture.is_some(),
                s.sink.clone(),
            ),
            None => return Err(AppError::StaleSession),
        };
        if has_capture {
            if let Some(capture) = self.session.as_ref().and_then(|s| s.capture.as_ref()) {
                capture.stream.play().map_err(capture::map_err)?;
            }
        } else {
            // Interrupted: reopen the same input (or the default if none was chosen).
            let (capture, device, rate, channels) =
                self.open_capture(&id, device_id.as_deref(), sink)?;
            if let Some(s) = self.session.as_mut() {
                s.capture = Some(capture);
                s.device = Some(device);
                s.input_rate = Some(rate);
                s.channels = Some(channels);
            }
        }
        if let Some(s) = self.session.as_mut() {
            s.paused = false;
        }
        self.shared.clock.run();
        self.set_issue(None);
        Ok(self.publish())
    }

    fn switch(&mut self, device_id: Option<String>) -> AppResult<AudioSnapshot> {
        let (id, sink, paused) = match &self.session {
            Some(s) => (s.id.clone(), s.sink.clone(), s.paused),
            None => return Err(AppError::StaleSession),
        };
        // Release the old stream first: never two capture streams at once.
        if let Some(s) = self.session.as_mut() {
            s.capture = None;
        }
        self.shared.clock.freeze();
        let (capture, device, rate, channels) =
            match self.open_capture(&id, device_id.as_deref(), sink) {
                Ok(opened) => opened,
                Err(err) => {
                    self.set_issue(Some(AudioIssue::from_error(&err)));
                    self.publish();
                    return Err(err);
                }
            };
        if paused {
            use cpal::traits::StreamTrait;
            let _ = capture.stream.pause();
        } else {
            self.shared.clock.run();
        }
        if let Some(s) = self.session.as_mut() {
            s.capture = Some(capture);
            s.device = Some(device);
            s.device_id = device_id;
            s.input_rate = Some(rate);
            s.channels = Some(channels);
        }
        self.set_issue(None);
        Ok(self.publish())
    }

    fn stop(&mut self) -> AudioSnapshot {
        if self.session.is_some() {
            self.transitional(SessionState::Stopping);
        }
        // Dropping the session stops the processor, releases the stream and
        // drops the recognition sink (cancelling its work).
        self.session = None;
        self.generation += 1;
        self.shared
            .ring
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
        self.shared.clock.reset();
        self.set_issue(None);
        self.publish()
    }

    fn store_gain(&self, gain: f32) -> AppResult<()> {
        if !gain.is_finite() || !(MIN_GAIN..=MAX_GAIN).contains(&gain) {
            return Err(AppError::InvalidInput("gain"));
        }
        self.gain.store(gain.to_bits(), Ordering::Relaxed);
        Ok(())
    }

    fn set_gain(&mut self, gain: f32) -> AppResult<AudioSnapshot> {
        self.store_gain(gain)?;
        Ok(self.publish())
    }

    fn stream_failed(&mut self, generation: u64, kind: cpal::ErrorKind) {
        use cpal::ErrorKind as K;
        if generation != self.generation {
            return; // A stream that was already replaced or stopped.
        }
        match kind {
            K::Xrun | K::RealtimeDenied | K::DeviceChanged => {
                log::info!("audio stream notice: {kind}");
            }
            _ => {
                log::warn!("audio stream failed: {kind}");
                let Some(session) = self.session.as_mut() else {
                    return;
                };
                session.capture = None;
                self.generation += 1;
                self.shared.clock.freeze();
                let issue = match kind {
                    K::PermissionDenied => AudioIssue::from_error(&AppError::PermissionDenied),
                    K::DeviceNotAvailable => AudioIssue::new(
                        "device_lost",
                        "The audio input was disconnected. Reconnect it and choose Resume, or switch to another input.",
                    ),
                    _ => AudioIssue::new(
                        "stream_interrupted",
                        "Audio capture was interrupted (for example by sleep or a system audio change). Choose Resume to continue.",
                    ),
                };
                self.set_issue(Some(issue));
                self.publish();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_counts_only_active_time() {
        let clock = Clock::default();
        assert_eq!(clock.elapsed_ms(), 0);
        clock.run();
        std::thread::sleep(Duration::from_millis(30));
        clock.freeze();
        let frozen = clock.elapsed_ms();
        assert!(frozen >= 30);
        std::thread::sleep(Duration::from_millis(30));
        assert_eq!(clock.elapsed_ms(), frozen, "paused time is not counted");
        clock.reset();
        assert_eq!(clock.elapsed_ms(), 0);
    }

    fn service() -> (AudioService, Arc<Mutex<Vec<String>>>) {
        let events = Arc::new(Mutex::new(Vec::new()));
        let log = events.clone();
        let emit: Emit = Arc::new(move |event| {
            if let AudioEvent::Status(s) = event {
                log.lock().unwrap().push(format!("{:?}", s.state));
            }
        });
        (AudioService::new(emit, None).unwrap(), events)
    }

    #[test]
    fn rejects_commands_for_sessions_that_do_not_exist() {
        let (audio, _) = service();
        assert!(matches!(
            audio.pause("nope".into()),
            Err(AppError::StaleSession)
        ));
        assert!(matches!(
            audio.stop("nope".into()),
            Err(AppError::StaleSession)
        ));
        assert!(matches!(
            audio.resume("nope".into()),
            Err(AppError::StaleSession)
        ));
        assert_eq!(audio.snapshot().state, SessionState::Idle);
        audio.shutdown();
    }

    #[test]
    fn validates_gain_and_starts_idle() {
        let (audio, _) = service();
        assert!(matches!(
            audio.set_gain(100.0),
            Err(AppError::InvalidInput(_))
        ));
        assert!(matches!(
            audio.set_gain(f32::NAN),
            Err(AppError::InvalidInput(_))
        ));
        assert_eq!(audio.set_gain(2.0).unwrap().gain, 2.0);
        let snap = audio.snapshot();
        assert_eq!(snap.state, SessionState::Idle);
        assert!(snap.session_id.is_none());
        audio.shutdown();
    }

    #[test]
    fn rejects_malformed_device_ids_before_touching_hardware() {
        let (audio, _) = service();
        let err = audio
            .start(ListeningConfig {
                device_id: Some("no-colon".into()),
                gain: None,
            })
            .unwrap_err();
        assert!(
            matches!(err, AppError::InvalidInput(_) | AppError::PermissionDenied),
            "{err:?}"
        );
        let snap = audio.snapshot();
        assert_eq!(snap.state, SessionState::Idle);
        assert!(snap.issue.is_some(), "failed start is explained");
        audio.shutdown();
    }

    /// Opens the real default microphone for two seconds. Run manually:
    /// `cargo test live_capture -- --ignored --nocapture` (macOS will ask
    /// for microphone permission for the terminal).
    #[test]
    #[ignore]
    fn live_capture() {
        let levels = Arc::new(Mutex::new(Vec::new()));
        let l = levels.clone();
        let emit: Emit = Arc::new(move |event| {
            if let AudioEvent::Level(level) = event {
                l.lock().unwrap().push(level.level);
            }
        });
        let audio = AudioService::new(emit, None).unwrap();
        let snap = audio.start(ListeningConfig::default()).unwrap();
        println!("listening on {:?} at {:?} Hz", snap.device, snap.input_rate);
        std::thread::sleep(Duration::from_secs(2));
        let held = audio.shared().ring.lock().unwrap().len();
        let stopped = audio.stop(snap.session_id.unwrap()).unwrap();
        assert_eq!(stopped.state, SessionState::Idle);
        assert_eq!(
            audio.shared().ring.lock().unwrap().len(),
            0,
            "stop clears audio"
        );
        println!("held {held} samples; levels {:?}", levels.lock().unwrap());
        assert!(held > 16_000, "about 2 s of 16 kHz audio");
        audio.shutdown();
    }
}
