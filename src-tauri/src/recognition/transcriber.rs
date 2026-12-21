//! The long-lived local transcription worker (`vx-whisper` thread).
//!
//! - Loads the whisper.cpp model once and reuses its context and state.
//! - Work is bounded: at most `MAX_FINALS` final windows wait; when the
//!   backlog is full the oldest *low-priority* window (heard during
//!   instrumental music) is dropped, otherwise the oldest; drops are counted
//!   (degraded). Partial windows are "latest wins" below finals.
//! - Every job carries the session generation; a generation change aborts
//!   the running inference and late results are discarded by the caller.
//! - Audio never leaves memory and no transcript text is logged.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::Instant;

use whisper_rs::{
    FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters, WhisperState,
};

use super::windowing::{RATE, WindowKind};

const MAX_FINALS: usize = 3;
const MIN_SAMPLES: usize = RATE as usize + RATE as usize / 10;
const NO_SPEECH: f32 = 0.6;

pub struct Job {
    pub generation: u64,
    pub kind: WindowKind,
    /// Absolute sample index of the first sample.
    pub start: u64,
    pub samples: Vec<f32>,
    /// Heard during instrumental music: first to go when behind.
    pub low_priority: bool,
    /// When the window was cut (the end of its audio), for `Transcription::age_ms`.
    pub submitted: Instant,
}

#[derive(Debug, Clone)]
pub struct Transcription {
    pub generation: u64,
    pub kind: WindowKind,
    pub start_ms: u64,
    pub end_ms: u64,
    pub text: String,
    pub latency_ms: u32,
    /// Milliseconds from the end of the window's audio to this result
    /// (queue wait included).
    pub age_ms: u32,
    /// Processing time ÷ audio duration.
    pub realtime_factor: f32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineEvent {
    Loading(String),
    Ready(String),
    Failed(String),
    Unloaded,
}

pub trait TranscriberHost: Send + Sync {
    fn model(&self) -> Option<(String, PathBuf)>;
    fn engine(&self, event: EngineEvent);
    fn transcribed(&self, result: Transcription);
}

#[derive(Default)]
struct Queue {
    finals: VecDeque<Job>,
    partial: Option<Job>,
    preload: bool,
    unload: bool,
    shutdown: bool,
}

struct Shared {
    queue: Mutex<Queue>,
    wake: Condvar,
    dropped: AtomicU64,
}

pub struct Transcriber {
    shared: Arc<Shared>,
    generation: Arc<AtomicU64>,
    thread: Mutex<Option<JoinHandle<()>>>,
}

struct Loaded {
    path: PathBuf,
    // `state` borrows nothing but must drop before the context.
    state: WhisperState,
    _ctx: WhisperContext,
}

impl Transcriber {
    pub fn spawn(
        generation: Arc<AtomicU64>,
        host: Arc<dyn TranscriberHost>,
    ) -> std::io::Result<Self> {
        whisper_rs::install_logging_hooks();
        let shared = Arc::new(Shared {
            queue: Mutex::new(Queue::default()),
            wake: Condvar::new(),
            dropped: AtomicU64::new(0),
        });
        let worker_shared = shared.clone();
        let worker_generation = generation.clone();
        let thread = std::thread::Builder::new()
            .name("vx-whisper".into())
            .spawn(move || run(worker_shared, worker_generation, host))?;
        Ok(Self {
            shared,
            generation,
            thread: Mutex::new(Some(thread)),
        })
    }

    fn with_queue(&self, f: impl FnOnce(&mut Queue)) {
        let mut q = self.shared.queue.lock().unwrap_or_else(|e| e.into_inner());
        f(&mut q);
        self.shared.wake.notify_one();
    }

    /// Non-blocking; called from the audio processing thread.
    pub fn submit(&self, job: Job) {
        self.with_queue(|q| match job.kind {
            WindowKind::Final => {
                if q.finals.len() >= MAX_FINALS {
                    let victim = q.finals.iter().position(|j| j.low_priority).unwrap_or(0);
                    q.finals.remove(victim);
                    self.shared.dropped.fetch_add(1, Ordering::Relaxed);
                }
                // A final supersedes any partial of the same utterance.
                q.partial = None;
                q.finals.push_back(job);
            }
            WindowKind::Partial => q.partial = Some(job),
        });
    }

    /// Load the model ahead of the first window (session start).
    pub fn preload(&self) {
        self.with_queue(|q| q.preload = true);
    }

    pub fn unload(&self) {
        self.with_queue(|q| q.unload = true);
    }

    /// Drop all queued work (session end). The running job is aborted by the
    /// generation change made by the caller.
    pub fn clear(&self) {
        self.with_queue(|q| {
            q.finals.clear();
            q.partial = None;
        });
    }

    pub fn backlog(&self) -> usize {
        let q = self.shared.queue.lock().unwrap_or_else(|e| e.into_inner());
        q.finals.len() + usize::from(q.partial.is_some())
    }

    pub fn dropped(&self) -> u64 {
        self.shared.dropped.load(Ordering::Relaxed)
    }

    pub fn reset_dropped(&self) {
        self.shared.dropped.store(0, Ordering::Relaxed);
    }

    pub fn shutdown(&self) {
        self.generation.fetch_add(1, Ordering::SeqCst);
        self.with_queue(|q| {
            q.shutdown = true;
            q.finals.clear();
            q.partial = None;
        });
        let handle = self.thread.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some(handle) = handle {
            let _ = handle.join();
        }
    }
}

enum Work {
    Job(Job),
    Preload,
    Unload,
    Stop,
}

fn next_work(shared: &Shared) -> Work {
    let mut q = shared.queue.lock().unwrap_or_else(|e| e.into_inner());
    loop {
        if q.shutdown {
            return Work::Stop;
        }
        if q.unload {
            q.unload = false;
            return Work::Unload;
        }
        if let Some(job) = q.finals.pop_front() {
            return Work::Job(job);
        }
        if let Some(job) = q.partial.take() {
            return Work::Job(job);
        }
        if q.preload {
            q.preload = false;
            return Work::Preload;
        }
        q = shared.wake.wait(q).unwrap_or_else(|e| e.into_inner());
    }
}

fn load(host: &dyn TranscriberHost, current: &mut Option<Loaded>) -> bool {
    let Some((name, path)) = host.model() else {
        if current.take().is_some() {
            host.engine(EngineEvent::Unloaded);
        }
        return false;
    };
    if current.as_ref().is_some_and(|l| l.path == path) {
        return true;
    }
    *current = None;
    host.engine(EngineEvent::Loading(name.clone()));
    let Some(path_str) = path.to_str() else {
        host.engine(EngineEvent::Failed("The model path is not valid.".into()));
        return false;
    };
    let loaded = WhisperContext::new_with_params(path_str, WhisperContextParameters::default())
        .and_then(|ctx| ctx.create_state().map(|state| (ctx, state)));
    match loaded {
        Ok((ctx, state)) => {
            *current = Some(Loaded {
                path,
                state,
                _ctx: ctx,
            });
            host.engine(EngineEvent::Ready(name));
            true
        }
        Err(_) => {
            host.engine(EngineEvent::Failed(
                "The speech model could not be loaded. Try removing and downloading it again."
                    .into(),
            ));
            false
        }
    }
}

/// Remove non-speech annotations whisper emits ("[BLANK_AUDIO]", "(music)").
pub fn clean_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut depth = 0u32;
    let mut starred = false;
    for ch in text.chars() {
        match ch {
            '[' | '(' => depth += 1,
            ']' | ')' if depth > 0 => depth -= 1,
            '*' => starred = !starred,
            _ if depth == 0 && !starred => out.push(ch),
            _ => {}
        }
    }
    let collapsed = out.split_whitespace().collect::<Vec<_>>().join(" ");
    let letters = collapsed.chars().filter(|c| c.is_alphanumeric()).count();
    if letters == 0 {
        String::new()
    } else {
        collapsed
    }
}

struct AbortCheck {
    current: Arc<AtomicU64>,
    expected: u64,
}

unsafe extern "C" fn should_abort(data: *mut std::ffi::c_void) -> bool {
    if data.is_null() {
        return false;
    }
    // SAFETY: `data` points to the `AbortCheck` kept alive across `full`.
    let check = unsafe { &*(data as *const AbortCheck) };
    check.current.load(Ordering::Relaxed) != check.expected
}

fn transcribe(loaded: &mut Loaded, job: &Job, generation: &Arc<AtomicU64>) -> Option<String> {
    let threads = std::thread::available_parallelism()
        .map(|n| n.get().min(4))
        .unwrap_or(2) as i32;
    let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
    params.set_language(Some("en"));
    params.set_n_threads(threads);
    params.set_no_context(true);
    params.set_print_special(false);
    params.set_print_progress(false);
    params.set_print_realtime(false);
    params.set_print_timestamps(false);
    params.set_suppress_blank(true);
    params.set_suppress_nst(true);
    params.set_no_speech_thold(NO_SPEECH);
    params.set_temperature_inc(0.0);
    let mut audio = std::borrow::Cow::Borrowed(job.samples.as_slice());
    if audio.len() < MIN_SAMPLES {
        let mut padded = audio.into_owned();
        padded.resize(MIN_SAMPLES, 0.0);
        audio = std::borrow::Cow::Owned(padded);
    }
    // Abort a running inference as soon as the session generation changes.
    // (whisper-rs 0.16's `set_abort_callback_safe` reinterprets its boxed
    // closure as the wrong type, so the raw callback is used instead.)
    let check = AbortCheck {
        current: generation.clone(),
        expected: job.generation,
    };
    // SAFETY: `check` outlives `full`, which is the only caller of the
    // callback; the callback only reads an atomic through a shared reference.
    unsafe {
        params.set_abort_callback(Some(should_abort));
        params.set_abort_callback_user_data(&check as *const AbortCheck as *mut std::ffi::c_void);
    }
    let ran = loaded.state.full(params, &audio);
    drop(check);
    ran.ok()?;
    let mut text = String::new();
    for segment in loaded.state.as_iter() {
        if segment.no_speech_probability() > NO_SPEECH {
            continue;
        }
        if let Ok(s) = segment.to_str_lossy() {
            text.push_str(&s);
            text.push(' ');
        }
    }
    Some(clean_text(&text))
}

fn run(shared: Arc<Shared>, generation: Arc<AtomicU64>, host: Arc<dyn TranscriberHost>) {
    let mut loaded: Option<Loaded> = None;
    loop {
        match next_work(&shared) {
            Work::Stop => break,
            Work::Unload => {
                if loaded.take().is_some() {
                    host.engine(EngineEvent::Unloaded);
                }
            }
            Work::Preload => {
                load(host.as_ref(), &mut loaded);
            }
            Work::Job(job) => {
                if job.generation != generation.load(Ordering::Relaxed) {
                    continue;
                }
                if !load(host.as_ref(), &mut loaded) {
                    continue;
                }
                let Some(model) = loaded.as_mut() else {
                    continue;
                };
                let started = Instant::now();
                let text = transcribe(model, &job, &generation);
                let elapsed = started.elapsed();
                let Some(text) = text else { continue };
                if job.generation != generation.load(Ordering::Relaxed) {
                    continue;
                }
                let audio_ms = (job.samples.len() as u64 * 1000) / RATE;
                host.transcribed(Transcription {
                    generation: job.generation,
                    kind: job.kind,
                    start_ms: job.start * 1000 / RATE,
                    end_ms: job.start * 1000 / RATE + audio_ms,
                    text,
                    latency_ms: elapsed.as_millis().min(u32::MAX as u128) as u32,
                    age_ms: job.submitted.elapsed().as_millis().min(u32::MAX as u128) as u32,
                    realtime_factor: elapsed.as_secs_f32() / (audio_ms.max(1) as f32 / 1000.0),
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_non_speech_annotations() {
        assert_eq!(clean_text(" [BLANK_AUDIO] "), "");
        assert_eq!(
            clean_text("(music) For God so loved the world."),
            "For God so loved the world."
        );
        assert_eq!(clean_text("*applause* Amen"), "Amen");
        assert_eq!(clean_text(" ... "), "");
        assert_eq!(clean_text("John 3:16"), "John 3:16");
    }

    struct NoModel;
    impl TranscriberHost for NoModel {
        fn model(&self) -> Option<(String, PathBuf)> {
            None
        }
        fn engine(&self, _: EngineEvent) {}
        fn transcribed(&self, _: Transcription) {
            panic!("no model, no transcription")
        }
    }

    #[test]
    fn backlog_is_bounded_and_drops_oldest_finals() {
        let generation = Arc::new(AtomicU64::new(1));
        let t = Transcriber::spawn(generation.clone(), Arc::new(NoModel)).unwrap();
        // Stop the worker from draining so the queue can be inspected.
        generation.store(99, Ordering::SeqCst);
        for i in 0..10 {
            t.submit(Job {
                generation: 1,
                kind: WindowKind::Final,
                start: i,
                samples: vec![0.0; 10],
                low_priority: false,
                submitted: Instant::now(),
            });
        }
        t.submit(Job {
            generation: 1,
            kind: WindowKind::Partial,
            start: 0,
            samples: vec![],
            low_priority: false,
            submitted: Instant::now(),
        });
        assert!(t.backlog() <= MAX_FINALS + 1);
        t.clear();
        // Music-time windows are dropped before speech windows.
        for (i, low) in [false, true, false, false].into_iter().enumerate() {
            t.submit(Job {
                generation: 1,
                kind: WindowKind::Final,
                start: i as u64,
                samples: vec![],
                low_priority: low,
                submitted: Instant::now(),
            });
        }
        let mut starts = Vec::new();
        t.with_queue(|q| starts = q.finals.iter().map(|j| j.start).collect());
        assert_eq!(starts, vec![0, 2, 3]);
        t.clear();
        assert_eq!(t.backlog(), 0);
        t.shutdown();
    }

    /// Real inference with the downloaded model; run with
    /// `VOXLUMEO_TEST_MODEL=/path/ggml-base.en.bin VOXLUMEO_TEST_WAV=/path/clip.wav
    /// cargo test real_transcription -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn real_transcription() {
        use std::sync::mpsc;
        struct Host(PathBuf, Mutex<mpsc::Sender<Transcription>>);
        impl TranscriberHost for Host {
            fn model(&self) -> Option<(String, PathBuf)> {
                Some(("test".into(), self.0.clone()))
            }
            fn engine(&self, e: EngineEvent) {
                eprintln!("engine: {e:?}");
            }
            fn transcribed(&self, r: Transcription) {
                let _ = self.1.lock().unwrap().send(r);
            }
        }
        let model = PathBuf::from(std::env::var("VOXLUMEO_TEST_MODEL").expect("model path"));
        let wav = std::env::var("VOXLUMEO_TEST_WAV").expect("wav path");
        let mut reader = hound::WavReader::open(wav).unwrap();
        let spec = reader.spec();
        assert_eq!(spec.sample_rate, 16_000, "use a 16 kHz mono clip");
        let samples: Vec<f32> = reader
            .samples::<i16>()
            .map(|s| s.unwrap() as f32 / 32768.0)
            .collect();
        let (tx, rx) = mpsc::channel();
        let generation = Arc::new(AtomicU64::new(1));
        let t = Transcriber::spawn(generation, Arc::new(Host(model, Mutex::new(tx)))).unwrap();
        for _ in 0..2 {
            t.submit(Job {
                generation: 1,
                kind: WindowKind::Final,
                start: 0,
                samples: samples.clone(),
                low_priority: false,
                submitted: Instant::now(),
            });
            let r = rx
                .recv_timeout(std::time::Duration::from_secs(120))
                .unwrap();
            eprintln!(
                "latency {} ms, rtf {:.2}, text: {}",
                r.latency_ms, r.realtime_factor, r.text
            );
            assert!(!r.text.is_empty());
        }
        t.shutdown();
    }
}
