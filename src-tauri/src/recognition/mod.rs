//! Shared recognition coordinator (Phase 5): one per app, fed by the single
//! audio session through an `AudioSink`.
//!
//! ```text
//! capture → Windower (VAD-gated, overlapping) → Transcriber (vx-whisper)
//!        → Matcher (Scripture / books / hymns, local text only)
//!        → SuggestionQueue (dedupe, suppress, expire, bounded) → operator
//! ```
//!
//! Everything is session-only. A session generation guards every result:
//! Stop bumps it, which aborts the running inference, drops queued work and
//! discards late results. Stop clears the transcript, suggestions and
//! buffers; nothing here is ever written to disk or logged.

pub mod candidates;
pub mod classifier;
pub mod matcher;
pub mod routing;
pub mod speech_models;
pub mod transcriber;
pub mod windowing;

use std::collections::VecDeque;
use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak};

use serde::Serialize;

use crate::audio::{AudioSink, SinkFactory};
use crate::content::ContentState;
use crate::errors::{AppError, AppResult};
use crate::presentation::content::{ContentKind, ContentRef};
use crate::providers::songrec::{CLIP_SECONDS, RecordingMatch};
use crate::text::index::MatchQuality;

use candidates::{Candidate, CandidateMethod, CandidateSource, CandidateStatus, SuggestionQueue};
use classifier::{Classification, Classifier, ClassifierKind, SoundLabel, SoundModel};
use matcher::{Focus, Matcher};
use routing::{AutoIdentify, AutoState, Outcome};
use speech_models::{ModelKind, ModelManager, YAMNET_ID};
use transcriber::{EngineEvent, Job, Transcriber, TranscriberHost, Transcription};
use windowing::{RATE, Window, WindowKind, Windower};

const MAX_SEGMENTS: usize = 12;
const MAX_TRANSCRIPT_MS: u64 = 3 * 60_000;
/// A final joined with the previous one for matching when they are this close.
const JOIN_GAP_MS: u64 = 3_000;
const MIN_PARTIAL_WORDS_TO_MATCH: usize = 8;
/// Songs the operator marked as wrongly identified, remembered for the
/// session only (cleared on Stop), so the same wrong answer is not offered again.
const MAX_REJECTED: usize = 8;

/// Follow mode's view of the transcript. Called without the service lock held.
pub trait HeardListener: Send + Sync {
    /// Every transcript window is wanted now, even during instrumental music.
    fn wants_partials(&self) -> bool;
    /// New transcript text, whose audio ended `age_ms` ago.
    fn heard(&self, text: &str, age_ms: u64);
}

fn recording_key(title: &str, artist: &str) -> String {
    format!(
        "{}\u{1f}{}",
        title.trim().to_lowercase(),
        artist.trim().to_lowercase()
    )
}

/// What a new transcript is matched against.
enum Query {
    /// Everything enabled: references, quotations, books and songs.
    Full(String),
    /// Only explicitly spoken Scripture references (short partials).
    References(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum EngineState {
    /// No session is running.
    Idle,
    /// No speech model is installed: listening works, recognition does not.
    NoModel,
    Loading,
    Ready,
    Failed,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecognitionStatus {
    pub engine: EngineState,
    pub model: Option<String>,
    pub message: Option<String>,
    pub focus: Focus,
    pub edition: String,
    pub suggestions_paused: bool,
    /// Windows waiting for the transcriber.
    pub backlog: usize,
    /// Final windows dropped because transcription fell behind (degraded).
    pub dropped: u64,
    pub last_latency_ms: Option<u32>,
    pub realtime_factor: Option<f32>,
    /// Which classifier labels the sound (an estimate unless YAMNet).
    pub classifier: ClassifierKind,
    pub classifier_message: Option<String>,
    /// The current sound label, while listening.
    pub sound: Option<SoundView>,
    pub auto_identify: AutoIdentifyView,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SoundView {
    pub label: SoundLabel,
    pub confidence: f32,
    pub kind: ClassifierKind,
}

/// A recording the opt-in identifier recognised this session.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordingHeard {
    pub title: String,
    pub artist: String,
    pub library_song_id: Option<String>,
    pub at_ms: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoIdentifyView {
    /// Consent given, SongRec installed and music in focus.
    pub enabled: bool,
    #[serde(flatten)]
    pub state: AutoState,
    pub heard: Option<RecordingHeard>,
    pub message: Option<String>,
}

pub type IdentifyFuture = Pin<Box<dyn Future<Output = AppResult<Option<RecordingMatch>>> + Send>>;

/// The opt-in online recording identifier (SongRec), injected so the
/// policy can be tested without the network.
pub trait RecordingIdentifier: Send + Sync {
    /// Automatic identification is allowed right now (consent + tool).
    fn auto_enabled(&self) -> bool;
    fn identify(&self, samples: Vec<f32>) -> IdentifyFuture;
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Segment {
    pub id: u64,
    pub text: String,
    pub start_ms: u64,
    pub end_ms: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TranscriptSnapshot {
    pub session_id: Option<String>,
    pub segments: Vec<Segment>,
    pub partial: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SuggestionsSnapshot {
    pub session_id: Option<String>,
    pub candidates: Vec<Candidate>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecognitionSnapshot {
    pub status: RecognitionStatus,
    pub transcript: TranscriptSnapshot,
    pub suggestions: SuggestionsSnapshot,
}

pub enum RecognitionEvent {
    Status(RecognitionStatus),
    Transcript(TranscriptSnapshot),
    Suggestions(SuggestionsSnapshot),
}

pub type Emit = Arc<dyn Fn(RecognitionEvent) + Send + Sync>;

struct Session {
    id: String,
    generation: u64,
    segments: VecDeque<Segment>,
    partial: Option<String>,
    next_segment: u64,
    queue: SuggestionQueue,
    now_ms: u64,
    auto: AutoIdentify,
    heard: Option<RecordingHeard>,
    auto_message: Option<String>,
    rejected: VecDeque<String>,
}

struct Inner {
    session: Option<Session>,
    focus: Focus,
    edition: String,
    suggestions_paused: bool,
    engine: EngineState,
    model: Option<String>,
    message: Option<String>,
    last_latency_ms: Option<u32>,
    realtime_factor: Option<f32>,
    classifier: ClassifierKind,
    classifier_message: Option<String>,
    sound: Option<SoundView>,
}

pub struct RecognitionService {
    content: Arc<ContentState>,
    models: Arc<ModelManager>,
    inner: Mutex<Inner>,
    generation: Arc<AtomicU64>,
    transcriber: Mutex<Option<Transcriber>>,
    identifier: Mutex<Option<Arc<dyn RecordingIdentifier>>>,
    heard_listener: Mutex<Option<Arc<dyn HeardListener>>>,
    emit: Emit,
}

impl RecognitionService {
    pub fn new(content: Arc<ContentState>, models: Arc<ModelManager>, emit: Emit) -> Arc<Self> {
        let service = Arc::new(Self {
            content,
            models: models.clone(),
            inner: Mutex::new(Inner {
                session: None,
                focus: Focus::default(),
                edition: "web".into(),
                suggestions_paused: false,
                engine: EngineState::Idle,
                model: None,
                message: None,
                last_latency_ms: None,
                realtime_factor: None,
                classifier: ClassifierKind::Estimate,
                classifier_message: None,
                sound: None,
            }),
            generation: Arc::new(AtomicU64::new(0)),
            transcriber: Mutex::new(None),
            identifier: Mutex::new(None),
            heard_listener: Mutex::new(None),
            emit,
        });
        let host: Arc<dyn TranscriberHost> = Arc::new(Host(Arc::downgrade(&service)));
        match Transcriber::spawn(service.generation.clone(), host) {
            Ok(t) => {
                *service
                    .transcriber
                    .lock()
                    .unwrap_or_else(|e| e.into_inner()) = Some(t)
            }
            Err(e) => log::error!("speech worker could not start: {e}"),
        }
        let weak = Arc::downgrade(&service);
        models.set_removed_hook(Arc::new(move |id| {
            let speech = speech_models::spec(id).is_some_and(|s| s.kind == ModelKind::Speech);
            if speech && let Some(s) = weak.upgrade() {
                s.with_transcriber(|t| t.unload());
            }
        }));
        service
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn with_transcriber<T>(&self, f: impl FnOnce(&Transcriber) -> T) -> Option<T> {
        self.transcriber
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .map(f)
    }

    pub fn set_heard_listener(&self, listener: Arc<dyn HeardListener>) {
        *self
            .heard_listener
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = Some(listener);
    }

    /// Follow mode is waiting on the words being sung: keep quick partial
    /// windows during instrumental music too.
    fn wants_partials(&self) -> bool {
        self.heard_listener
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
            .is_some_and(|l| l.wants_partials())
    }

    pub fn set_identifier(&self, identifier: Arc<dyn RecordingIdentifier>) {
        *self.identifier.lock().unwrap_or_else(|e| e.into_inner()) = Some(identifier);
    }

    fn identifier(&self) -> Option<Arc<dyn RecordingIdentifier>> {
        self.identifier
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// YAMNet when installed and loadable, otherwise the built-in estimate.
    fn sound_model(&self) -> (Box<dyn SoundModel>, Option<String>) {
        let estimate =
            || Box::new(classifier::estimate::Estimator::default()) as Box<dyn SoundModel>;
        match self.models.installed_path(YAMNET_ID) {
            None => (estimate(), None),
            Some(path) => match classifier::yamnet::Yamnet::load(&path) {
                Ok(model) => (Box::new(model), None),
                Err(e) => {
                    log::warn!("YAMNet could not be loaded: {e}");
                    (
                        estimate(),
                        Some("The YAMNet model could not be loaded, so the built-in estimate is used. Remove it and download it again in Settings › Recognition.".into()),
                    )
                }
            },
        }
    }

    /// The sink factory handed to the audio service.
    pub fn sink_factory(self: &Arc<Self>) -> SinkFactory {
        let weak = Arc::downgrade(self);
        Arc::new(move |session_id: &str| {
            let service = weak.upgrade()?;
            let (model, message) = service.sound_model();
            {
                let mut inner = service.lock();
                inner.classifier = model.kind();
                inner.classifier_message = message;
            }
            let generation = service.begin_session(session_id);
            Some(Box::new(RecognitionSink {
                service: Arc::downgrade(&service),
                generation,
                windower: Windower::new(),
                windows: Vec::new(),
                next_tick: RATE,
                classifier: Classifier::new(model),
                classes: Vec::new(),
                clip: VecDeque::with_capacity(CLIP_SAMPLES),
                instrumental: false,
            }) as Box<dyn AudioSink>)
        })
    }

    fn status_locked(&self, inner: &Inner) -> RecognitionStatus {
        let (backlog, dropped) = self
            .with_transcriber(|t| (t.backlog(), t.dropped()))
            .unwrap_or((0, 0));
        RecognitionStatus {
            engine: inner.engine,
            model: inner.model.clone(),
            message: inner.message.clone(),
            focus: inner.focus,
            edition: inner.edition.clone(),
            suggestions_paused: inner.suggestions_paused,
            backlog,
            dropped,
            last_latency_ms: inner.last_latency_ms,
            realtime_factor: inner.realtime_factor,
            classifier: inner.classifier,
            classifier_message: inner.classifier_message.clone(),
            sound: inner.sound,
            auto_identify: self.auto_view(inner),
        }
    }

    fn auto_view(&self, inner: &Inner) -> AutoIdentifyView {
        let enabled = inner.focus.music && self.identifier().is_some_and(|i| i.auto_enabled());
        match &inner.session {
            Some(s) => AutoIdentifyView {
                enabled,
                state: s.auto.state(s.now_ms),
                heard: s.heard.clone(),
                message: s.auto_message.clone(),
            },
            None => AutoIdentifyView {
                enabled,
                state: AutoState::Waiting,
                heard: None,
                message: None,
            },
        }
    }

    fn transcript_locked(inner: &Inner) -> TranscriptSnapshot {
        match &inner.session {
            Some(s) => TranscriptSnapshot {
                session_id: Some(s.id.clone()),
                segments: s.segments.iter().cloned().collect(),
                partial: s.partial.clone(),
            },
            None => TranscriptSnapshot {
                session_id: None,
                segments: Vec::new(),
                partial: None,
            },
        }
    }

    fn suggestions_locked(inner: &Inner) -> SuggestionsSnapshot {
        match &inner.session {
            Some(s) => SuggestionsSnapshot {
                session_id: Some(s.id.clone()),
                candidates: s.queue.snapshot(),
            },
            None => SuggestionsSnapshot {
                session_id: None,
                candidates: Vec::new(),
            },
        }
    }

    pub fn snapshot(&self) -> RecognitionSnapshot {
        let inner = self.lock();
        RecognitionSnapshot {
            status: self.status_locked(&inner),
            transcript: Self::transcript_locked(&inner),
            suggestions: Self::suggestions_locked(&inner),
        }
    }

    fn publish_status(&self) {
        let status = {
            let inner = self.lock();
            self.status_locked(&inner)
        };
        (self.emit)(RecognitionEvent::Status(status));
    }

    fn publish_transcript(&self, inner: &Inner) {
        (self.emit)(RecognitionEvent::Transcript(Self::transcript_locked(inner)));
    }

    fn publish_suggestions(&self, inner: &Inner) {
        (self.emit)(RecognitionEvent::Suggestions(Self::suggestions_locked(
            inner,
        )));
    }

    fn begin_session(self: &Arc<Self>, session_id: &str) -> u64 {
        let generation = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        let model = self.models.preferred();
        {
            let mut inner = self.lock();
            inner.session = Some(Session {
                id: session_id.to_owned(),
                generation,
                segments: VecDeque::new(),
                partial: None,
                next_segment: 1,
                queue: SuggestionQueue::new(session_id),
                now_ms: 0,
                auto: AutoIdentify::default(),
                heard: None,
                auto_message: None,
                rejected: VecDeque::new(),
            });
            inner.sound = None;
            inner.last_latency_ms = None;
            inner.realtime_factor = None;
            match &model {
                Some((spec, _)) => {
                    if inner.engine != EngineState::Ready
                        || inner.model.as_deref() != Some(spec.name)
                    {
                        inner.engine = EngineState::Loading;
                    }
                    inner.model = Some(spec.name.to_owned());
                    inner.message = None;
                }
                None => {
                    inner.engine = EngineState::NoModel;
                    inner.model = None;
                    inner.message = Some(
                        "No speech model is installed. Listening works, but nothing is recognised until you download one in Settings › Recognition."
                            .into(),
                    );
                }
            }
            self.publish_transcript(&inner);
            self.publish_suggestions(&inner);
        }
        self.with_transcriber(|t| {
            t.reset_dropped();
            if model.is_some() {
                t.preload();
            }
        });
        self.publish_status();
        // Warm the text indexes off the audio thread so the first match is quick.
        let service = Arc::downgrade(self);
        let _ = std::thread::Builder::new()
            .name("vx-index-warm".into())
            .spawn(move || {
                if let Some(s) = service.upgrade() {
                    let (edition, focus) = {
                        let inner = s.lock();
                        (inner.edition.clone(), inner.focus)
                    };
                    if focus.scripture {
                        let _ = s.content.edition(&edition);
                    }
                    if focus.music {
                        let _ = s.content.songs();
                    }
                    if focus.books {
                        let _ = s.content.books();
                    }
                }
            });
        generation
    }

    /// Session end (Stop, or capture torn down): clear everything.
    fn end_session(&self, generation: u64) {
        {
            let mut inner = self.lock();
            if inner.session.as_ref().map(|s| s.generation) != Some(generation) {
                return;
            }
            // Invalidate before clearing so in-flight work is aborted/ignored.
            self.generation.fetch_add(1, Ordering::SeqCst);
            inner.session = None;
            inner.sound = None;
            if inner.engine != EngineState::Ready {
                inner.engine = EngineState::Idle;
            }
            inner.message = None;
            inner.last_latency_ms = None;
            inner.realtime_factor = None;
            self.publish_transcript(&inner);
            self.publish_suggestions(&inner);
        }
        self.with_transcriber(|t| t.clear());
        self.publish_status();
    }

    fn submit(&self, generation: u64, window: Window, low_priority: bool) {
        if self.generation.load(Ordering::Relaxed) != generation {
            return;
        }
        self.with_transcriber(|t| {
            t.submit(Job {
                generation,
                kind: window.kind,
                start: window.start,
                samples: window.samples,
                low_priority,
                submitted: std::time::Instant::now(),
            })
        });
    }

    /// A new sound classification (about once a second). Returns `true`
    /// when the opt-in identifier should be asked about the last 10 s.
    fn on_classification(&self, generation: u64, c: Classification) -> bool {
        // Ask the identifier (settings + a file check) only when it matters.
        let allowed =
            c.label.is_music_like() && self.identifier().is_some_and(|i| i.auto_enabled());
        let changed;
        let want;
        {
            let mut inner = self.lock();
            let music_focus = inner.focus.music;
            let Some(session) = inner
                .session
                .as_mut()
                .filter(|s| s.generation == generation)
            else {
                return false;
            };
            want = if c.label.is_music_like() {
                allowed && music_focus && session.auto.observe(&c)
            } else {
                session.auto.observe(&c)
            };
            changed = inner.sound.map(|s| s.label) != Some(c.label);
            inner.sound = Some(SoundView {
                label: c.label,
                confidence: c.confidence,
                kind: c.kind,
            });
        }
        if changed || want {
            self.publish_status();
        }
        want
    }

    fn auto_identify(self: &Arc<Self>, generation: u64, clip: Vec<f32>) {
        let Some(identifier) = self.identifier() else {
            self.finish_identify(generation, Ok(None));
            return;
        };
        let service = Arc::downgrade(self);
        tauri::async_runtime::spawn(async move {
            let result = identifier.identify(clip).await;
            if let Some(s) = service.upgrade() {
                s.finish_identify(generation, result);
            }
        });
    }

    fn finish_identify(&self, generation: u64, result: AppResult<Option<RecordingMatch>>) {
        let current = |s: &Self| {
            s.lock()
                .session
                .as_ref()
                .is_some_and(|x| x.generation == generation)
        };
        // Late results from a stopped session are ignored.
        if !current(self) {
            return;
        }
        let rejected = |s: &Self, r: &RecordingMatch| {
            s.lock()
                .session
                .as_ref()
                .is_some_and(|x| x.rejected.contains(&recording_key(&r.title, &r.artist)))
        };
        let result = match result {
            Ok(Some(r)) if rejected(self, &r) => Err(()),
            other => Ok(other),
        };
        let library = match &result {
            Ok(Ok(Some(recording))) => self.propose_recording(recording),
            _ => None,
        };
        {
            let mut inner = self.lock();
            let Some(session) = inner
                .session
                .as_mut()
                .filter(|s| s.generation == generation)
            else {
                return;
            };
            let now = session.now_ms;
            let result = match result {
                Ok(r) => r,
                // Identified again as a song the operator marked wrong.
                Err(_) => {
                    session.auto.finished(Outcome::Rejected, now);
                    drop(inner);
                    self.publish_status();
                    return;
                }
            };
            match result {
                Ok(Some(recording)) => {
                    session.auto.finished(Outcome::Matched, now);
                    session.auto_message = None;
                    session.heard = Some(RecordingHeard {
                        title: recording.title,
                        artist: recording.artist,
                        library_song_id: library,
                        at_ms: now,
                    });
                }
                Ok(None) => {
                    session.auto.finished(Outcome::NoMatch, now);
                    session.auto_message = None;
                }
                Err(e) => {
                    log::warn!("automatic identification failed: {}", e.code());
                    session.auto.finished(Outcome::Failed, now);
                    session.auto_message = Some(
                        "Automatic identification failed; it will try again later. Manual search still works.".into(),
                    );
                }
            }
        }
        self.publish_status();
    }

    /// Offer an identified recording as a suggestion when the local library
    /// has a song with the same title. Returns that song's ID.
    pub fn propose_recording(&self, recording: &RecordingMatch) -> Option<String> {
        let library = self.content.songs().ok()?;
        let wanted = recording.title.trim().to_lowercase();
        let song = library
            .songs()
            .iter()
            .find(|s| s.title.trim().to_lowercase() == wanted)?;
        let excerpt = song
            .arrangement()
            .first()
            .map(|sec| sec.lines.join("\n"))
            .unwrap_or_default();
        self.propose_external(candidates::Proposal {
            kind: ContentKind::Song,
            source: CandidateSource::Fingerprint,
            title: song.title.clone(),
            subtitle: format!("Recording: {}", recording.artist),
            excerpt,
            highlights: Vec::new(),
            heard: format!(
                "Recording identified as “{}” by {}",
                recording.title, recording.artist
            ),
            method: CandidateMethod::Recording,
            // The recording was identified; that it uses these exact lyrics
            // is only a title match, so this is "good", not "strong".
            quality: MatchQuality::Good,
            content: ContentRef::Song {
                song_id: song.id.clone(),
                lines_per_block: None,
            },
            alternatives: Vec::new(),
        });
        Some(song.id.clone())
    }

    /// Advance session time and expire stale suggestions (about once a second).
    fn tick(&self, generation: u64, now_ms: u64) {
        let mut inner = self.lock();
        let Some(session) = inner
            .session
            .as_mut()
            .filter(|s| s.generation == generation)
        else {
            return;
        };
        session.now_ms = now_ms;
        let cutoff = now_ms.saturating_sub(MAX_TRANSCRIPT_MS);
        let before = session.segments.len();
        while session.segments.front().is_some_and(|s| s.end_ms < cutoff) {
            session.segments.pop_front();
        }
        let transcript_changed = before != session.segments.len();
        let expired = session.queue.expire(now_ms);
        if transcript_changed {
            self.publish_transcript(&inner);
        }
        if expired {
            self.publish_suggestions(&inner);
        }
    }

    fn on_engine(&self, event: EngineEvent) {
        {
            let mut inner = self.lock();
            match event {
                EngineEvent::Loading(name) => {
                    inner.engine = EngineState::Loading;
                    inner.model = Some(name);
                    inner.message = None;
                }
                EngineEvent::Ready(name) => {
                    inner.engine = EngineState::Ready;
                    inner.model = Some(name);
                    inner.message = None;
                }
                EngineEvent::Failed(message) => {
                    inner.engine = EngineState::Failed;
                    inner.message = Some(message);
                }
                EngineEvent::Unloaded => {
                    inner.engine = if inner.session.is_some() {
                        EngineState::NoModel
                    } else {
                        EngineState::Idle
                    };
                    inner.model = None;
                }
            }
        }
        self.publish_status();
    }

    fn on_transcription(&self, result: Transcription) {
        // Follow mode hears every window of the running session, even while
        // suggestions are paused (it only moves within what is already live).
        let listener = self
            .heard_listener
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        if let Some(listener) = listener
            && !result.text.is_empty()
            && self
                .lock()
                .session
                .as_ref()
                .is_some_and(|s| s.generation == result.generation)
        {
            listener.heard(&result.text, u64::from(result.age_ms));
        }
        // Record the text and decide what to match, under the lock.
        let (query, focus, edition) = {
            let mut inner = self.lock();
            inner.last_latency_ms = Some(result.latency_ms);
            inner.realtime_factor = Some(result.realtime_factor);
            let (focus, edition, paused) =
                (inner.focus, inner.edition.clone(), inner.suggestions_paused);
            let Some(session) = inner
                .session
                .as_mut()
                .filter(|s| s.generation == result.generation)
            else {
                return;
            };
            let query = match result.kind {
                WindowKind::Partial => {
                    session.partial = (!result.text.is_empty()).then(|| result.text.clone());
                    let words = result.text.split_whitespace().count();
                    if result.text.is_empty() {
                        None
                    } else if words >= MIN_PARTIAL_WORDS_TO_MATCH {
                        Some(Query::Full(result.text.clone()))
                    } else {
                        // Too short for text search, but a called reference
                        // ("John chapter three") is suggested at once. The
                        // previous sentence joins in when recent, so "Turn to
                        // John chapter three." + "Verse sixteen" still parse.
                        let previous = session
                            .segments
                            .back()
                            .filter(|p| result.start_ms.saturating_sub(p.end_ms) <= JOIN_GAP_MS)
                            .map(|p| p.text.clone());
                        Some(Query::References(match previous {
                            Some(p) => format!("{p} {}", result.text),
                            None => result.text.clone(),
                        }))
                    }
                }
                WindowKind::Final => {
                    session.partial = None;
                    if result.text.is_empty() {
                        None
                    } else {
                        let previous = session
                            .segments
                            .back()
                            .filter(|p| result.start_ms.saturating_sub(p.end_ms) <= JOIN_GAP_MS)
                            .map(|p| p.text.clone());
                        let id = session.next_segment;
                        session.next_segment += 1;
                        session.segments.push_back(Segment {
                            id,
                            text: result.text.clone(),
                            start_ms: result.start_ms,
                            end_ms: result.end_ms,
                        });
                        while session.segments.len() > MAX_SEGMENTS {
                            session.segments.pop_front();
                        }
                        Some(Query::Full(match previous {
                            Some(p) => format!("{p} {}", result.text),
                            None => result.text.clone(),
                        }))
                    }
                }
            };
            self.publish_transcript(&inner);
            if paused {
                drop(inner);
                self.publish_status();
                return;
            }
            (query, focus, edition)
        };
        self.publish_status();
        let Some(query) = query else { return };
        // Matching reads the in-memory indexes; it runs without the lock.
        let matcher = Matcher {
            content: &self.content,
            focus,
            edition: &edition,
        };
        let partial = result.kind == WindowKind::Partial;
        let proposals = match &query {
            Query::Full(text) if partial => matcher.propose_partial(text),
            Query::Full(text) => matcher.propose(text),
            Query::References(text) => matcher.references(text),
        };
        if proposals.is_empty() {
            return;
        }
        let mut inner = self.lock();
        let Some(session) = inner
            .session
            .as_mut()
            .filter(|s| s.generation == result.generation)
        else {
            return;
        };
        let now = session.now_ms.max(result.end_ms);
        let mut changed = false;
        for proposal in proposals {
            changed |= session.queue.propose(proposal, now);
        }
        if changed {
            self.publish_suggestions(&inner);
        }
    }

    pub fn set_focus(&self, focus: Focus) -> AppResult<RecognitionStatus> {
        if !focus.any() {
            return Err(AppError::InvalidInput(
                "at least one content type must stay on",
            ));
        }
        self.lock().focus = focus;
        self.publish_status();
        Ok(self.snapshot().status)
    }

    pub fn set_edition(&self, edition: &str) -> AppResult<RecognitionStatus> {
        let catalog = self.content.catalog()?;
        if catalog.edition(edition).is_none() {
            return Err(AppError::NotFound("Bible edition"));
        }
        self.lock().edition = edition.to_owned();
        self.publish_status();
        Ok(self.snapshot().status)
    }

    pub fn set_suggestions_paused(&self, paused: bool) -> RecognitionStatus {
        self.lock().suggestions_paused = paused;
        self.publish_status();
        self.snapshot().status
    }

    fn with_queue(
        &self,
        f: impl FnOnce(&mut SuggestionQueue, u64) -> bool,
    ) -> AppResult<SuggestionsSnapshot> {
        let mut inner = self.lock();
        let Some(session) = inner.session.as_mut() else {
            return Err(AppError::StaleSession);
        };
        let now = session.now_ms;
        if !f(&mut session.queue, now) {
            return Err(AppError::NotFound("suggestion"));
        }
        self.publish_suggestions(&inner);
        Ok(Self::suggestions_locked(&inner))
    }

    pub fn dismiss(&self, id: &str) -> AppResult<SuggestionsSnapshot> {
        // Dismissing the card of an identified recording means "wrong song".
        let from_recording = {
            let inner = self.lock();
            inner
                .session
                .as_ref()
                .and_then(|s| s.queue.get(id))
                .is_some_and(|c| c.source == CandidateSource::Fingerprint)
        };
        if from_recording {
            self.reject_identified()?;
        }
        match self.with_queue(|q, now| q.dismiss(id, now)) {
            // Already removed with the rejected recording.
            Err(AppError::NotFound(_)) if from_recording => Ok(self.snapshot().suggestions),
            other => other,
        }
    }

    /// The operator says the identified recording is wrong: forget it, dismiss
    /// its cards, remember it as wrong for this session, and identify again
    /// from the next stretch of music.
    pub fn reject_identified(&self) -> AppResult<RecognitionStatus> {
        {
            let mut inner = self.lock();
            let Some(session) = inner.session.as_mut() else {
                return Err(AppError::StaleSession);
            };
            let now = session.now_ms;
            let mut changed = false;
            if let Some(heard) = session.heard.take() {
                let key = recording_key(&heard.title, &heard.artist);
                if !session.rejected.contains(&key) {
                    session.rejected.push_back(key);
                    while session.rejected.len() > MAX_REJECTED {
                        session.rejected.pop_front();
                    }
                }
                if let Some(song_id) = heard.library_song_id {
                    changed = session.queue.dismiss_where(
                        |c| {
                            c.source == CandidateSource::Fingerprint
                                && matches!(&c.content, ContentRef::Song { song_id: s, .. } if *s == song_id)
                        },
                        now,
                    );
                }
            }
            session.auto.retry(now);
            session.auto_message = None;
            if changed {
                self.publish_suggestions(&inner);
            }
        }
        self.publish_status();
        Ok(self.snapshot().status)
    }

    pub fn snooze(&self, id: &str) -> AppResult<SuggestionsSnapshot> {
        self.with_queue(|q, now| q.snooze(id, now))
    }

    pub fn mark(&self, id: &str, status: CandidateStatus) -> AppResult<SuggestionsSnapshot> {
        self.with_queue(|q, now| q.mark(id, status, now))
    }

    /// Add a suggestion from outside the transcription path (an identified
    /// recording). Ignored when no session is running or suggestions are
    /// paused; it goes through the same dedupe and suppression rules.
    pub fn propose_external(&self, proposal: candidates::Proposal) -> bool {
        let mut inner = self.lock();
        if inner.suggestions_paused {
            return false;
        }
        let Some(session) = inner.session.as_mut() else {
            return false;
        };
        let now = session.now_ms;
        let changed = session.queue.propose(proposal, now);
        if changed {
            self.publish_suggestions(&inner);
        }
        changed
    }

    pub fn models(&self) -> &Arc<ModelManager> {
        &self.models
    }

    pub fn shutdown(&self) {
        self.generation.fetch_add(1, Ordering::SeqCst);
        // Take the worker out first: joining it while holding the lock could
        // deadlock with a final status callback.
        let worker = self
            .transcriber
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take();
        if let Some(t) = worker {
            t.shutdown();
        }
    }
}

struct Host(Weak<RecognitionService>);

impl TranscriberHost for Host {
    fn model(&self) -> Option<(String, PathBuf)> {
        let service = self.0.upgrade()?;
        service
            .models
            .preferred()
            .map(|(spec, path)| (spec.name.to_owned(), path))
    }

    fn engine(&self, event: EngineEvent) {
        if let Some(service) = self.0.upgrade() {
            service.on_engine(event);
        }
    }

    fn transcribed(&self, result: Transcription) {
        if let Some(service) = self.0.upgrade() {
            service.on_transcription(result);
        }
    }
}

/// Per-session sink on the audio processing thread. Dropping it (Stop)
/// ends the recognition session.
struct RecognitionSink {
    service: Weak<RecognitionService>,
    generation: u64,
    windower: Windower,
    windows: Vec<Window>,
    next_tick: u64,
    classifier: Classifier,
    classes: Vec<Classification>,
    /// The last 10 s, for the opt-in identifier only (bounded, in memory).
    clip: VecDeque<f32>,
    /// The latest classification was instrumental music.
    instrumental: bool,
}

const CLIP_SAMPLES: usize = (RATE * CLIP_SECONDS) as usize;

impl AudioSink for RecognitionSink {
    fn on_audio(&mut self, start: u64, samples: &[f32], vad: &[bool]) {
        let Some(service) = self.service.upgrade() else {
            return;
        };
        self.clip.extend(samples.iter().copied());
        let excess = self.clip.len().saturating_sub(CLIP_SAMPLES);
        self.clip.drain(..excess);

        self.classifier.push(start, samples, &mut self.classes);
        for c in self.classes.drain(..) {
            self.instrumental = c.is_instrumental();
            if service.on_classification(self.generation, c) {
                let clip: Vec<f32> = self.clip.iter().copied().collect();
                service.auto_identify(self.generation, clip);
            }
        }

        self.windower.push(start, samples, vad, &mut self.windows);
        for window in self.windows.drain(..) {
            // During instrumental music, skip partials and let finals be the
            // first dropped if transcription falls behind. Never skip finals:
            // music can carry words.
            if self.instrumental && window.kind == WindowKind::Partial && !service.wants_partials()
            {
                continue;
            }
            service.submit(self.generation, window, self.instrumental);
        }
        let end = start + samples.len() as u64;
        if end >= self.next_tick {
            self.next_tick = end + RATE;
            service.tick(self.generation, end * 1000 / RATE);
        }
    }
}

impl Drop for RecognitionSink {
    fn drop(&mut self) {
        if let Some(service) = self.service.upgrade() {
            service.end_session(self.generation);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::assets::FsAssets;
    use crate::presentation::content::ContentKind;

    fn service() -> (
        Arc<RecognitionService>,
        Arc<Mutex<Vec<String>>>,
        tempfile::TempDir,
    ) {
        let dir = tempfile::tempdir().unwrap();
        let events = Arc::new(Mutex::new(Vec::new()));
        let log = events.clone();
        let content = Arc::new(ContentState::new(Arc::new(FsAssets::source_tree()), None));
        let models = Arc::new(ModelManager::new(
            Some(dir.path().to_path_buf()),
            Arc::new(|_| {}),
        ));
        let svc = RecognitionService::new(
            content,
            models,
            Arc::new(move |e| {
                let name = match e {
                    RecognitionEvent::Status(_) => "status",
                    RecognitionEvent::Transcript(_) => "transcript",
                    RecognitionEvent::Suggestions(_) => "suggestions",
                };
                log.lock().unwrap().push(name.to_owned());
            }),
        );
        (svc, events, dir)
    }

    fn final_text(generation: u64, text: &str, start_ms: u64) -> Transcription {
        Transcription {
            generation,
            kind: WindowKind::Final,
            start_ms,
            end_ms: start_ms + 4_000,
            text: text.into(),
            latency_ms: 300,
            age_ms: 300,
            realtime_factor: 0.1,
        }
    }

    #[test]
    fn transcripts_become_ranked_suggestions_and_stop_clears_everything() {
        let (svc, _, _dir) = service();
        let factory = svc.sink_factory();
        let sink = factory("00112233aabbccdd").unwrap();
        let generation = svc.generation.load(Ordering::SeqCst);
        assert_eq!(svc.snapshot().status.engine, EngineState::NoModel);

        svc.on_transcription(final_text(
            generation,
            "church listen to this for God so loved the world that he gave his one and only son",
            1_000,
        ));
        let snap = svc.snapshot();
        assert_eq!(snap.transcript.segments.len(), 1);
        let scripture = snap
            .suggestions
            .candidates
            .iter()
            .find(|c| c.kind == ContentKind::Scripture)
            .expect("scripture suggestion");
        assert!(scripture.title.starts_with("John 3:16"));

        // The same quote again updates the card instead of adding one.
        let count = snap.suggestions.candidates.len();
        svc.on_transcription(final_text(
            generation,
            "for God so loved the world that he gave his one and only son",
            9_000,
        ));
        assert_eq!(svc.snapshot().suggestions.candidates.len(), count);

        // Stop: the sink is dropped; everything session-derived is gone and
        // late results from the old generation are ignored.
        drop(sink);
        let after = svc.snapshot();
        assert!(after.transcript.segments.is_empty());
        assert!(after.suggestions.candidates.is_empty());
        assert!(after.suggestions.session_id.is_none());
        svc.on_transcription(final_text(
            generation,
            "for God so loved the world that he gave",
            20_000,
        ));
        assert!(svc.snapshot().transcript.segments.is_empty());
        svc.shutdown();
    }

    #[test]
    fn a_called_reference_is_suggested_from_a_short_partial() {
        let (svc, _, _dir) = service();
        let factory = svc.sink_factory();
        let _sink = factory("00112233aabbccdd").unwrap();
        let generation = svc.generation.load(Ordering::SeqCst);
        let partial = |text: &str, start_ms: u64| Transcription {
            kind: WindowKind::Partial,
            end_ms: start_ms + 1_500,
            ..final_text(generation, text, start_ms)
        };
        let scripture = |svc: &RecognitionService| {
            svc.snapshot()
                .suggestions
                .candidates
                .into_iter()
                .filter(|c| c.kind == ContentKind::Scripture)
                .collect::<Vec<_>>()
        };

        // A number at the very end of a partial may still be being spoken
        // ("three…" of "thirty"): nothing yet.
        svc.on_transcription(partial("Turn to John chapter three", 1_000));
        assert!(scripture(&svc).is_empty());
        // Six words, well under the 8-word text-search threshold: the
        // chapter is suggested as soon as the next word confirms it.
        svc.on_transcription(partial("Turn to John chapter three verse", 1_000));
        let cards = scripture(&svc);
        assert_eq!(cards.len(), 1);
        assert_eq!(cards[0].title, "John 3 (WEB)");
        // Seen with real audio: "verse six…" cut off mid-"sixteen". The
        // unfinished verse is not trusted; the card stays on the chapter.
        svc.on_transcription(partial("Turn to John chapter three verse 6", 1_000));
        let cards = scripture(&svc);
        assert_eq!(cards.len(), 1);
        assert_eq!(cards[0].title, "John 3 (WEB)");

        // The pastor finishes the sentence; the verse arrives in the next
        // utterance and joins the previous one. Same card, now the verse.
        svc.on_transcription(final_text(generation, "Turn to John chapter three", 1_000));
        svc.on_transcription(partial("verse sixteen", 5_500));
        assert_eq!(scripture(&svc)[0].title, "John 3 (WEB)", "not settled yet");
        svc.on_transcription(partial("verse sixteen and", 5_500));
        let cards = scripture(&svc);
        assert_eq!(cards.len(), 1);
        assert!(
            cards[0].title.starts_with("John 3:16"),
            "{}",
            cards[0].title
        );

        // A finished sentence ending on the number is complete: trusted.
        svc.on_transcription(final_text(
            generation,
            "Now look at Romans chapter eight verse twenty eight",
            12_000,
        ));
        assert!(
            scripture(&svc)
                .iter()
                .any(|c| c.title.starts_with("Romans 8:28"))
        );

        // Ordinary short speech suggests nothing.
        svc.on_transcription(partial("good morning church", 30_000));
        assert_eq!(scripture(&svc).len(), 2);
        svc.shutdown();
    }

    struct FakeIdentifier {
        enabled: bool,
        calls: Arc<Mutex<Vec<usize>>>,
    }

    impl RecordingIdentifier for FakeIdentifier {
        fn auto_enabled(&self) -> bool {
            self.enabled
        }
        fn identify(&self, samples: Vec<f32>) -> IdentifyFuture {
            self.calls.lock().unwrap().push(samples.len());
            Box::pin(async {
                Ok(Some(RecordingMatch {
                    title: "Amazing Grace".into(),
                    artist: "Test Choir".into(),
                    album: None,
                    provider_offset_sec: None,
                    source: "test".into(),
                }))
            })
        }
    }

    fn feed(sink: &mut Box<dyn AudioSink>, start: &mut u64, audio: &[f32]) {
        for block in audio.chunks(1_600) {
            sink.on_audio(*start, block, &[]);
            *start += block.len() as u64;
        }
    }

    fn wait_for(
        svc: &RecognitionService,
        check: impl Fn(&RecognitionStatus) -> bool,
    ) -> RecognitionStatus {
        for _ in 0..200 {
            let status = svc.snapshot().status;
            if check(&status) {
                return status;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        svc.snapshot().status
    }

    #[test]
    fn sustained_music_is_classified_and_auto_identified_once_into_a_library_suggestion() {
        use classifier::estimate::tests::{music_like, speech_like};
        let (svc, _, _dir) = service();
        let calls = Arc::new(Mutex::new(Vec::new()));
        svc.set_identifier(Arc::new(FakeIdentifier {
            enabled: true,
            calls: calls.clone(),
        }));
        let mut sink = svc.sink_factory()("00112233aabbccdd").unwrap();
        let mut at = 0;
        assert_eq!(svc.snapshot().status.classifier, ClassifierKind::Estimate);

        feed(&mut sink, &mut at, &speech_like(5.0));
        let status = svc.snapshot().status;
        assert_eq!(status.sound.map(|s| s.label), Some(SoundLabel::Speech));
        assert!(
            calls.lock().unwrap().is_empty(),
            "speech never triggers identification"
        );

        feed(&mut sink, &mut at, &music_like(20.0));
        let status = wait_for(&svc, |s| s.auto_identify.heard.is_some());
        assert!(status.sound.is_some_and(|s| s.label.is_music_like()));
        let heard = status.auto_identify.heard.expect("identified");
        assert_eq!(heard.title, "Amazing Grace");
        assert_eq!(heard.library_song_id.as_deref(), Some("amazing-grace"));
        assert!(status.auto_identify.enabled);
        assert!(matches!(
            status.auto_identify.state,
            AutoState::Resting { .. }
        ));
        // Exactly one request, with exactly the last 10 s.
        assert_eq!(*calls.lock().unwrap(), vec![CLIP_SAMPLES]);
        let suggestions = svc.snapshot().suggestions.candidates;
        assert!(
            suggestions
                .iter()
                .any(|c| c.method == CandidateMethod::Recording)
        );

        // Stop clears the session's identification state.
        drop(sink);
        let status = svc.snapshot().status;
        assert!(status.sound.is_none() && status.auto_identify.heard.is_none());
    }

    #[test]
    fn a_wrong_song_is_dropped_and_identified_again_from_new_music() {
        use classifier::estimate::tests::music_like;
        let (svc, _, _dir) = service();
        let calls = Arc::new(Mutex::new(Vec::new()));
        svc.set_identifier(Arc::new(FakeIdentifier {
            enabled: true,
            calls: calls.clone(),
        }));
        let mut sink = svc.sink_factory()("00112233aabbccdd").unwrap();
        let mut at = 0;
        feed(&mut sink, &mut at, &music_like(12.0));
        wait_for(&svc, |s| s.auto_identify.heard.is_some());
        let card = svc
            .snapshot()
            .suggestions
            .candidates
            .into_iter()
            .find(|c| c.method == CandidateMethod::Recording)
            .expect("library card from the recording");

        // Dismissing the recording's card means "wrong song".
        let after = svc.dismiss(&card.id).expect("dismissed");
        assert!(
            after
                .candidates
                .iter()
                .all(|c| c.method != CandidateMethod::Recording)
        );
        let status = svc.snapshot().status;
        assert!(status.auto_identify.heard.is_none());
        assert_eq!(status.auto_identify.state, AutoState::Waiting);

        // It asks again after 8 s of new music (not after the 60 s hold), and
        // the same wrong answer is not offered again.
        feed(&mut sink, &mut at, &music_like(9.0));
        let status = wait_for(&svc, |s| {
            s.auto_identify.state != AutoState::Identifying && calls.lock().unwrap().len() == 2
        });
        assert_eq!(calls.lock().unwrap().len(), 2);
        assert!(status.auto_identify.heard.is_none());
        assert!(
            svc.snapshot()
                .suggestions
                .candidates
                .iter()
                .all(|c| c.method != CandidateMethod::Recording)
        );

        // Rejecting with nothing identified is harmless.
        assert!(svc.reject_identified().is_ok());
        drop(sink);
        assert!(matches!(
            svc.reject_identified(),
            Err(AppError::StaleSession)
        ));
    }

    #[test]
    fn without_consent_music_is_classified_but_nothing_is_sent() {
        use classifier::estimate::tests::music_like;
        let (svc, _, _dir) = service();
        let calls = Arc::new(Mutex::new(Vec::new()));
        svc.set_identifier(Arc::new(FakeIdentifier {
            enabled: false,
            calls: calls.clone(),
        }));
        let mut sink = svc.sink_factory()("00112233aabbccdd").unwrap();
        let mut at = 0;
        feed(&mut sink, &mut at, &music_like(30.0));
        std::thread::sleep(std::time::Duration::from_millis(50));
        let status = svc.snapshot().status;
        assert!(status.sound.is_some_and(|s| s.label.is_music_like()));
        assert!(!status.auto_identify.enabled);
        assert!(calls.lock().unwrap().is_empty());
    }

    /// Long-session reliability (AGENTS.md §15.8), fed in real time.
    ///
    /// `VOXLUMEO_TEST_MODEL_DIR=<dir with ggml-base.en.bin> VX_CLIPS=<clips>
    ///  VX_LONG_MINUTES=60 [VX_LONG_YAMNET=<yamnet.onnx>]
    ///  cargo test --release long_session -- --ignored --nocapture`
    ///
    /// The clips dir holds `service.wav` (speech with three quotes),
    /// `sermon.wav`, instrumental `m*.wav` and sung `sing*.wav` (16 kHz mono).
    #[test]
    #[ignore]
    #[cfg(unix)] // measures CPU with getrusage and memory with ps
    fn long_session() {
        use crate::audio::vad::EnergyVad;
        use classifier::estimate::tests::noise;
        use std::collections::{BTreeMap, HashMap, HashSet};
        use std::path::{Path, PathBuf};
        use std::time::{Duration, Instant};

        fn read(path: &Path) -> Vec<f32> {
            let mut r = hound::WavReader::open(path).expect("wav");
            r.samples::<i16>()
                .map(|s| s.unwrap() as f32 / 32_768.0)
                .collect()
        }
        fn group(dir: &Path, prefix: &str) -> Vec<f32> {
            let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
                .unwrap()
                .flatten()
                .map(|e| e.path())
                .filter(|p| {
                    let n = p.file_name().unwrap().to_string_lossy().to_string();
                    n.starts_with(prefix) && n.ends_with(".wav")
                })
                .collect();
            files.sort();
            files.iter().flat_map(|p| read(p)).collect()
        }
        fn rss_mb() -> f32 {
            let out = std::process::Command::new("ps")
                .args(["-o", "rss=", "-p", &std::process::id().to_string()])
                .output()
                .unwrap();
            String::from_utf8_lossy(&out.stdout)
                .trim()
                .parse::<f32>()
                .unwrap_or(0.0)
                / 1024.0
        }
        fn cpu_s() -> f64 {
            let mut u: libc::rusage = unsafe { std::mem::zeroed() };
            // SAFETY: valid out-pointer for the call.
            unsafe { libc::getrusage(libc::RUSAGE_SELF, &mut u) };
            let t = |v: libc::timeval| v.tv_sec as f64 + v.tv_usec as f64 / 1e6;
            t(u.ru_utime) + t(u.ru_stime)
        }
        fn pct(v: &mut [f32], p: f32) -> f32 {
            if v.is_empty() {
                return f32::NAN;
            }
            v.sort_by(|a, b| a.partial_cmp(b).unwrap());
            v[((v.len() - 1) as f32 * p).round() as usize]
        }

        let clips = PathBuf::from(std::env::var("VX_CLIPS").expect("VX_CLIPS"));
        let minutes: u64 = std::env::var("VX_LONG_MINUTES")
            .ok()
            .and_then(|m| m.parse().ok())
            .unwrap_or(60);
        let source_models =
            PathBuf::from(std::env::var("VOXLUMEO_TEST_MODEL_DIR").expect("model dir"));
        let model_dir = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(
            source_models.join("ggml-base.en.bin"),
            model_dir.path().join("ggml-base.en.bin"),
        )
        .unwrap();
        if let Ok(y) = std::env::var("VX_LONG_YAMNET") {
            std::os::unix::fs::symlink(y, model_dir.path().join("yamnet.onnx")).unwrap();
        }
        let listing = |d: &Path| {
            let mut v: Vec<String> = std::fs::read_dir(d)
                .unwrap()
                .flatten()
                .map(|e| e.file_name().to_string_lossy().to_string())
                .collect();
            v.sort();
            v
        };
        let files_before = listing(model_dir.path());

        // The programme, repeated: (kind, audio).
        let mut seed = 0x1234_5678;
        let room: Vec<f32> = (0..16_000 * 10)
            .map(|_| 0.0008 * noise(&mut seed))
            .collect();
        let speech = read(&clips.join("service.wav"));
        let music = group(&clips, "m");
        let sung = group(&clips, "sing");
        let sermon = read(&clips.join("sermon.wav"));
        let level = |a: &[f32]| (a.iter().map(|x| x * x).sum::<f32>() / a.len() as f32).sqrt();
        let bed = level(&sermon) / level(&music) * 10f32.powf(-10.0 / 20.0);
        let mixed: Vec<f32> = sermon
            .iter()
            .zip(music.iter().cycle())
            .map(|(s, m)| s + bed * m)
            .collect();
        let programme: Vec<(&str, &[f32])> = vec![
            ("speech", &speech),
            ("room", &room),
            ("music", &music),
            ("singing", &sung),
            ("mixed", &mixed),
            ("room", &room),
        ];
        let cycle: usize = programme.iter().map(|(_, a)| a.len()).sum();
        // Quotes in service.wav: (title, end seconds).
        let quotes = [
            ("John 3:16", 12.7f32),
            ("Amazing Grace", 26.0),
            ("Orthodoxy", 34.7),
        ];

        #[derive(Default)]
        struct Log {
            latencies: Vec<f32>,
            labels: Vec<(u64, SoundLabel)>,
            evidence: Vec<(String, u64, u64)>, // title, lastSeenMs, fed sample
            ids: HashMap<String, HashSet<String>>,
            max_candidates: usize,
            max_backlog: usize,
            dropped: u64,
            max_segments: usize,
        }
        let log = Arc::new(Mutex::new(Log::default()));
        let fed = Arc::new(AtomicU64::new(0));
        let (log2, fed2) = (log.clone(), fed.clone());
        let last_seen: Arc<Mutex<HashMap<String, u64>>> = Arc::default();
        let content = Arc::new(ContentState::new(Arc::new(FsAssets::source_tree()), None));
        let models = Arc::new(ModelManager::new(
            Some(model_dir.path().to_path_buf()),
            Arc::new(|_| {}),
        ));
        let svc = RecognitionService::new(
            content,
            models,
            Arc::new(move |e| {
                let now = fed2.load(Ordering::Relaxed);
                let mut l = log2.lock().unwrap();
                match e {
                    RecognitionEvent::Status(s) => {
                        if let Some(ms) = s.last_latency_ms {
                            l.latencies.push(ms as f32);
                        }
                        if let Some(sound) = s.sound
                            && l.labels.last().map(|x| x.1) != Some(sound.label)
                        {
                            l.labels.push((now, sound.label));
                        }
                        l.max_backlog = l.max_backlog.max(s.backlog);
                        l.dropped = l.dropped.max(s.dropped);
                    }
                    RecognitionEvent::Transcript(t) => {
                        l.max_segments = l.max_segments.max(t.segments.len())
                    }
                    RecognitionEvent::Suggestions(s) => {
                        l.max_candidates = l.max_candidates.max(s.candidates.len());
                        let mut seen = last_seen.lock().unwrap();
                        for c in s.candidates {
                            l.ids
                                .entry(c.title.clone())
                                .or_default()
                                .insert(c.id.clone());
                            if seen.get(&c.id) != Some(&c.last_seen_ms) {
                                seen.insert(c.id.clone(), c.last_seen_ms);
                                l.evidence.push((c.title.clone(), c.last_seen_ms, now));
                            }
                        }
                    }
                }
            }),
        );
        let calls = Arc::new(Mutex::new(Vec::new()));
        struct Miss(Arc<Mutex<Vec<usize>>>);
        impl RecordingIdentifier for Miss {
            fn auto_enabled(&self) -> bool {
                true
            }
            fn identify(&self, samples: Vec<f32>) -> IdentifyFuture {
                self.0.lock().unwrap().push(samples.len());
                Box::pin(async { Ok(None) })
            }
        }
        svc.set_identifier(Arc::new(Miss(calls.clone())));

        let mut sink = svc.sink_factory()("00112233aabbccdd").unwrap();
        println!("classifier: {:?}", svc.snapshot().status.classifier);
        let total = (minutes * 60 * 16_000) as usize;
        let mut vad = EnergyVad::default();
        let mut decisions = Vec::new();
        let started = Instant::now();
        let cpu0 = cpu_s();
        let mut rss = vec![rss_mb()];
        let mut position = 0usize;
        let mut seed = 0x2545_f491_u32;
        let mut kinds: Vec<(usize, &str)> = Vec::new(); // (start sample, kind)
        while position < total {
            let mut offset = position % cycle;
            let mut kind = "";
            for (k, a) in &programme {
                if offset < a.len() {
                    kind = k;
                    break;
                }
                offset -= a.len();
            }
            if kinds.last().map(|x| x.1) != Some(kind) {
                kinds.push((position, kind));
            }
            let audio = programme.iter().find(|(k, _)| *k == kind).unwrap().1;
            let block: Vec<f32> = audio[offset..(offset + 1_600).min(audio.len())]
                .iter()
                .map(|s| s + 0.002 * noise(&mut seed))
                .collect();
            decisions.clear();
            vad.push(&block, &mut decisions);
            sink.on_audio(position as u64, &block, &decisions);
            position += block.len();
            fed.store(position as u64, Ordering::Relaxed);
            // Real-time pacing.
            let due = Duration::from_secs_f64(position as f64 / 16_000.0);
            if let Some(wait) = due.checked_sub(started.elapsed()) {
                std::thread::sleep(wait);
            }
            if position % (16_000 * 60) < 1_600 {
                rss.push(rss_mb());
                println!(
                    "{:>3} min: RSS {:.0} MB",
                    position / (16_000 * 60),
                    rss.last().unwrap()
                );
            }
        }
        let wall = started.elapsed().as_secs_f64();
        let cpu = cpu_s() - cpu0;
        std::thread::sleep(Duration::from_secs(3));
        drop(sink);
        let after_stop = svc.snapshot();
        let l = log.lock().unwrap();

        // Classification: share of each programme part with a fitting label.
        let label_at = |sample: u64| {
            l.labels
                .iter()
                .rev()
                .find(|(t, _)| *t <= sample)
                .map(|x| x.1)
        };
        let mut fit: BTreeMap<&str, (u32, u32)> = BTreeMap::new();
        for s in (0..total as u64).step_by(16_000) {
            let kind = kinds.iter().rev().find(|(t, _)| *t as u64 <= s).unwrap().1;
            let Some(label) = label_at(s) else { continue };
            let ok = match kind {
                "speech" => matches!(label, SoundLabel::Speech | SoundLabel::Silence),
                "room" => label == SoundLabel::Silence,
                "music" | "singing" => label.is_music_like(),
                _ => matches!(label, SoundLabel::Speech | SoundLabel::Mixed),
            };
            let e = fit.entry(kind).or_default();
            e.0 += ok as u32;
            e.1 += 1;
        }

        // Candidate latency: first new evidence per quote per cycle, relative
        // to the end of the quote (negative = while it was still spoken).
        let mut cand = Vec::new();
        let mut found = 0;
        let mut expected = 0;
        let speech_starts: Vec<usize> = kinds
            .iter()
            .filter(|k| k.1 == "speech")
            .map(|k| k.0)
            .collect();
        for start in &speech_starts {
            for (title, end_s) in quotes {
                let quote_end = *start as f32 / 16_000.0 + end_s;
                if quote_end * 16_000.0 > total as f32 {
                    continue;
                }
                expected += 1;
                let window = (
                    *start as u64,
                    *start as u64 + speech.len() as u64 + 16_000 * 5,
                );
                if let Some((_, _, at)) = l.evidence.iter().find(|(t, seen, _)| {
                    t.starts_with(title) && *seen * 16 >= window.0 && *seen * 16 <= window.1
                }) {
                    found += 1;
                    cand.push(*at as f32 / 16_000.0 - quote_end);
                }
            }
        }
        let mut lat = l.latencies.clone();
        let requests = calls.lock().unwrap().clone();
        println!("--- long session: {minutes} min of audio in {wall:.0} s wall");
        println!("classifier: {:?}", after_stop.status.classifier);
        println!(
            "CPU: {cpu:.0} s total = {:.1}% of one core",
            cpu / wall * 100.0
        );
        println!(
            "RSS MB: start {:.0}, max {:.0}, end {:.0}",
            rss[0],
            rss.iter().cloned().fold(0.0, f32::max),
            rss.last().unwrap()
        );
        println!(
            "transcription latency ms: p50 {:.0}, p95 {:.0}, n {}",
            pct(&mut lat.clone(), 0.5),
            pct(&mut lat, 0.95),
            l.latencies.len()
        );
        println!(
            "candidate latency s (vs quote end): p50 {:.1}, p95 {:.1}; quotes found {found}/{expected}",
            pct(&mut cand.clone(), 0.5),
            pct(&mut cand, 0.95)
        );
        println!(
            "cards per title over the session: {:?}",
            l.ids
                .iter()
                .map(|(k, v)| (k.clone(), v.len()))
                .collect::<BTreeMap<_, _>>()
        );
        println!(
            "max queue {}, max transcript segments {}, max backlog {}, dropped {}",
            l.max_candidates, l.max_segments, l.max_backlog, l.dropped
        );
        println!("sound label fit by part: {fit:?}");
        println!(
            "auto-identify requests: {} (clip {} samples each)",
            requests.len(),
            requests.first().copied().unwrap_or(0)
        );

        assert!(l.max_candidates <= candidates::MAX_CANDIDATES);
        assert!(l.max_segments <= MAX_SEGMENTS);
        assert!(requests.len() as u64 <= routing::HOURLY_CAP as u64 * minutes.div_ceil(60));
        assert!(requests.iter().all(|n| *n == CLIP_SAMPLES));
        assert!(
            after_stop.suggestions.candidates.is_empty()
                && after_stop.transcript.segments.is_empty()
        );
        assert_eq!(listing(model_dir.path()), files_before, "no files written");
        drop(l);
        // As on app exit: release the model before the process ends.
        svc.shutdown();
    }

    #[test]
    fn paused_suggestions_keep_the_transcript_but_add_nothing() {
        let (svc, _, _dir) = service();
        let _sink = svc.sink_factory()("00112233aabbccdd").unwrap();
        let generation = svc.generation.load(Ordering::SeqCst);
        svc.set_suggestions_paused(true);
        svc.on_transcription(final_text(
            generation,
            "for God so loved the world that he gave his one and only son",
            0,
        ));
        let snap = svc.snapshot();
        assert_eq!(snap.transcript.segments.len(), 1);
        assert!(snap.suggestions.candidates.is_empty());
        svc.shutdown();
    }

    #[test]
    fn focus_cannot_be_empty_and_dismissal_works() {
        let (svc, _, _dir) = service();
        assert!(
            svc.set_focus(Focus {
                music: false,
                scripture: false,
                books: false
            })
            .is_err()
        );
        assert!(matches!(svc.dismiss("c1"), Err(AppError::StaleSession)));
        let _sink = svc.sink_factory()("00112233aabbccdd").unwrap();
        let generation = svc.generation.load(Ordering::SeqCst);
        svc.on_transcription(final_text(
            generation,
            "amazing grace how sweet the sound that saved a wretch like me",
            0,
        ));
        let id = svc.snapshot().suggestions.candidates[0].id.clone();
        svc.dismiss(&id).unwrap();
        assert!(
            svc.snapshot()
                .suggestions
                .candidates
                .iter()
                .all(|c| c.id != id)
        );
        svc.shutdown();
    }

    /// End to end with the real model: WAV → VAD → windows → whisper →
    /// matcher → queue, fed in real time with light room noise. Run with
    /// `VOXLUMEO_TEST_MODEL_DIR=<dir with ggml-base.en.bin> VOXLUMEO_TEST_WAV=<16 kHz mono wav>
    /// cargo test --release real_pipeline -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn real_pipeline() {
        use std::time::{Duration, Instant};

        use crate::audio::vad::EnergyVad;

        let model_dir = std::env::var("VOXLUMEO_TEST_MODEL_DIR").expect("model dir");
        let wav = std::env::var("VOXLUMEO_TEST_WAV").expect("wav");
        let mut reader = hound::WavReader::open(wav).unwrap();
        assert_eq!(reader.spec().sample_rate, 16_000);
        let mut seed = 0x2545_f491_u32;
        let samples: Vec<f32> = reader
            .samples::<i16>()
            .map(|s| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let noise = ((seed >> 9) as f32 / (1u32 << 23) as f32 - 0.5) * 0.004;
                s.unwrap() as f32 / 32768.0 + noise
            })
            .collect();

        let started = Instant::now();
        let log: Arc<Mutex<Vec<(f32, String)>>> = Arc::new(Mutex::new(Vec::new()));
        let fed = Arc::new(AtomicU64::new(0));
        let (log2, fed2) = (log.clone(), fed.clone());
        let content = Arc::new(ContentState::new(Arc::new(FsAssets::source_tree()), None));
        let models = Arc::new(ModelManager::new(Some(model_dir.into()), Arc::new(|_| {})));
        let svc = RecognitionService::new(
            content,
            models,
            Arc::new(move |e| {
                if let RecognitionEvent::Suggestions(s) = e {
                    let audio_s = fed2.load(Ordering::Relaxed) as f32 / 16_000.0;
                    let mut log = log2.lock().unwrap();
                    for c in s.candidates {
                        if !log.iter().any(|(_, t)| *t == c.title) {
                            eprintln!(
                                "[{:5.1}s audio, {:5.1}s wall] {:?} {:?}/{:?}: {}",
                                audio_s,
                                started.elapsed().as_secs_f32(),
                                c.kind,
                                c.method,
                                c.quality,
                                c.title
                            );
                            log.push((audio_s, c.title));
                        }
                    }
                }
            }),
        );
        let mut sink = svc.sink_factory()("00112233aabbccdd").unwrap();
        let mut vad = EnergyVad::default();
        let mut decisions = Vec::new();
        let block = 480;
        let mut at = 0u64;
        let tail = vec![0.0005f32; 16_000 * 3];
        for chunk in samples.chunks(block).chain(tail.chunks(block)) {
            decisions.clear();
            vad.push(chunk, &mut decisions);
            sink.on_audio(at, chunk, &decisions);
            at += chunk.len() as u64;
            fed.store(at, Ordering::Relaxed);
            std::thread::sleep(Duration::from_millis(30));
        }
        std::thread::sleep(Duration::from_secs(2));
        let snap = svc.snapshot();
        eprintln!(
            "--- transcript ({} segments)",
            snap.transcript.segments.len()
        );
        for s in &snap.transcript.segments {
            eprintln!(
                "[{:.1}-{:.1}] {}",
                s.start_ms as f32 / 1000.0,
                s.end_ms as f32 / 1000.0,
                s.text
            );
        }
        eprintln!(
            "status: engine {:?}, last latency {:?} ms, rtf {:?}, dropped {}",
            snap.status.engine,
            snap.status.last_latency_ms,
            snap.status.realtime_factor,
            snap.status.dropped
        );
        let titles: Vec<String> = snap
            .suggestions
            .candidates
            .iter()
            .map(|c| c.title.clone())
            .collect();
        assert!(
            titles.iter().any(|t| t.starts_with("John 3:16")),
            "{titles:?}"
        );
        assert!(titles.iter().any(|t| t == "Amazing Grace"), "{titles:?}");
        assert!(titles.iter().any(|t| t == "Orthodoxy"), "{titles:?}");
        drop(sink);
        assert!(svc.snapshot().suggestions.candidates.is_empty());
        svc.shutdown();
    }

    /// Measurement harness for follow mode: a recording of the first verses
    /// of Amazing Grace goes through the real pipeline, and each transcript
    /// window drives the follower over four two-line blocks. Prints every move
    /// with the audio time. Same environment variables as `real_pipeline`.
    #[test]
    #[ignore]
    fn real_follow() {
        use std::time::Duration;

        use crate::audio::vad::EnergyVad;
        use crate::presentation::content::{ContentBlock, PresentableContent};
        use crate::presentation::follow::{Follower, Step};
        use crate::presentation::program::LiveView;

        let model_dir = std::env::var("VOXLUMEO_TEST_MODEL_DIR").expect("model dir");
        let wav = std::env::var("VOXLUMEO_TEST_WAV").expect("wav");
        let mut reader = hound::WavReader::open(wav).unwrap();
        let samples: Vec<f32> = reader
            .samples::<i16>()
            .map(|s| s.unwrap() as f32 / 32768.0)
            .collect();
        let blocks = [
            [
                "Amazing grace! How sweet the sound",
                "That saved a wretch like me!",
            ],
            [
                "I once was lost, but now am found;",
                "Was blind, but now I see.",
            ],
            [
                "'Twas grace that taught my heart to fear,",
                "And grace my fears relieved;",
            ],
            [
                "How precious did that grace appear",
                "The hour I first believed.",
            ],
        ];
        let content = Arc::new(PresentableContent {
            content_ref: ContentRef::Song {
                song_id: "amazing-grace".into(),
                lines_per_block: None,
            },
            kind: ContentKind::Song,
            title: "Amazing Grace".into(),
            subtitle: String::new(),
            blocks: blocks
                .iter()
                .enumerate()
                .map(|(i, b)| ContentBlock {
                    label: format!("Block {}", i + 1),
                    lines: b.iter().map(|l| l.to_string()).collect(),
                    meta: String::new(),
                    start_ms: None,
                })
                .collect(),
            notice: None,
        });
        let fed = Arc::new(AtomicU64::new(0));
        let follower = Arc::new(Mutex::new((Follower::default(), 0usize)));
        follower.lock().unwrap().0.set_enabled(true);
        let content_state = Arc::new(ContentState::new(Arc::new(FsAssets::source_tree()), None));
        let models = Arc::new(ModelManager::new(Some(model_dir.into()), Arc::new(|_| {})));
        let svc = RecognitionService::new(content_state, models, Arc::new(|_| {}));
        let (f2, fed2, c2) = (follower.clone(), fed.clone(), content.clone());
        struct Harness(Box<dyn Fn(&str) + Send + Sync>);
        impl HeardListener for Harness {
            fn wants_partials(&self) -> bool {
                true
            }
            fn heard(&self, text: &str, _age_ms: u64) {
                (self.0)(text);
            }
        }
        svc.set_heard_listener(Arc::new(Harness(Box::new(move |text| {
            let audio_ms = fed2.load(Ordering::Relaxed) / 16;
            let mut guard = f2.lock().unwrap();
            let (f, block) = &mut *guard;
            let live = LiveView {
                revision: 1,
                visible: true,
                locked: false,
                content: Some(c2.clone()),
                block: *block,
            };
            if let Some(Step::To(next)) = f.decide(&live, text, None, audio_ms).map(|d| d.step) {
                eprintln!(
                    "[{:5.1}s audio] block {} -> {}   heard: {text}",
                    audio_ms as f32 / 1000.0,
                    *block + 1,
                    next + 1
                );
                f.moved(*block, false, audio_ms);
                *block = next;
            }
        }))));
        let mut sink = svc.sink_factory()("00112233aabbccdd").unwrap();
        let mut vad = EnergyVad::default();
        let mut decisions = Vec::new();
        let mut at = 0u64;
        let tail = vec![0.0005f32; 16_000 * 3];
        for chunk in samples.chunks(480).chain(tail.chunks(480)) {
            decisions.clear();
            vad.push(chunk, &mut decisions);
            sink.on_audio(at, chunk, &decisions);
            at += chunk.len() as u64;
            fed.store(at, Ordering::Relaxed);
            std::thread::sleep(Duration::from_millis(30));
        }
        std::thread::sleep(Duration::from_secs(2));
        let final_block = follower.lock().unwrap().1;
        eprintln!("final block: {} of {}", final_block + 1, blocks.len());
        drop(sink);
        svc.shutdown();
    }

    /// Acoustic end to end: plays a clip through the speakers and captures it
    /// with the default microphone through the real audio session. Run with
    /// `VOXLUMEO_TEST_MODEL_DIR=… VOXLUMEO_TEST_PLAY=<audio file>
    /// cargo test --release live_recognition -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn live_recognition() {
        use std::time::Duration;

        use crate::audio::{AudioService, ListeningConfig};

        let model_dir = std::env::var("VOXLUMEO_TEST_MODEL_DIR").expect("model dir");
        let clip = std::env::var("VOXLUMEO_TEST_PLAY").expect("clip");
        let content = Arc::new(ContentState::new(Arc::new(FsAssets::source_tree()), None));
        let models = Arc::new(ModelManager::new(Some(model_dir.into()), Arc::new(|_| {})));
        let svc = RecognitionService::new(content, models, Arc::new(|_| {}));
        let audio = AudioService::new(Arc::new(|_| {}), Some(svc.sink_factory())).unwrap();
        let snap = audio.start(ListeningConfig::default()).unwrap();
        eprintln!("listening on {:?}", snap.device.as_ref().map(|d| &d.name));
        std::thread::sleep(Duration::from_secs(1));
        let status = std::process::Command::new("afplay")
            .arg(&clip)
            .status()
            .unwrap();
        assert!(status.success());
        std::thread::sleep(Duration::from_secs(4));
        let result = svc.snapshot();
        for s in &result.transcript.segments {
            eprintln!("heard: {}", s.text);
        }
        for c in &result.suggestions.candidates {
            eprintln!(
                "suggestion: {:?} {:?}/{:?} {}",
                c.kind, c.method, c.quality, c.title
            );
        }
        eprintln!(
            "latency {:?} ms, dropped {}",
            result.status.last_latency_ms, result.status.dropped
        );
        audio.stop(snap.session_id.unwrap()).unwrap();
        let after = svc.snapshot();
        assert!(after.transcript.segments.is_empty() && after.suggestions.candidates.is_empty());
        audio.shutdown();
        svc.shutdown();
        assert!(
            !result.suggestions.candidates.is_empty(),
            "nothing recognised acoustically"
        );
    }
}
