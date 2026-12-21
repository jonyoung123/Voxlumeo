//! The processing thread: drains the capture queue, resamples to 16 kHz
//! mono, applies input gain, keeps the bounded history, runs VAD, publishes
//! throttled level updates and hands audio to the recognition sink.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use super::dsp::{self, Resampler, TARGET_RATE};
use super::vad::EnergyVad;
use super::{AudioEvent, AudioIssue, Emit, LevelUpdate, Shared, SharedSink};

/// Level events per second (AGENTS.md §6: 10–20 Hz).
const LEVEL_INTERVAL: Duration = Duration::from_millis(66);
/// Complete digital silence this long suggests the OS is blocking the mic.
const SILENCE_WARNING: Duration = Duration::from_secs(4);

pub struct Processor {
    stop: Arc<AtomicBool>,
    join: Option<JoinHandle<()>>,
}

pub struct Inputs {
    pub consumer: rtrb::Consumer<f32>,
    pub rate: u32,
    pub session_id: String,
    pub shared: Arc<Shared>,
    pub gain: Arc<AtomicU32>,
    pub dropped: Arc<AtomicU64>,
    pub emit: Emit,
    pub sink: SharedSink,
}

impl Processor {
    pub fn spawn(inputs: Inputs) -> std::io::Result<Self> {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let join = std::thread::Builder::new()
            .name("vx-audio-process".into())
            .spawn(move || run(inputs, &flag))?;
        Ok(Self {
            stop,
            join: Some(join),
        })
    }
}

impl Drop for Processor {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

fn run(mut io: Inputs, stop: &AtomicBool) {
    let mut resampler = Resampler::new(io.rate);
    let mut vad = EnergyVad::default();
    let mut raw: Vec<f32> = Vec::with_capacity(io.rate as usize / 10);
    let mut out: Vec<f32> = Vec::with_capacity(TARGET_RATE as usize / 5);
    let mut decisions: Vec<bool> = Vec::with_capacity(16);
    let mut window: Vec<f32> = Vec::with_capacity(TARGET_RATE as usize / 10);
    let mut active = false;
    let mut last_level = Instant::now();
    let mut silent_since: Option<Instant> = Some(Instant::now());
    let mut warned_silent = false;
    let mut last_dropped = 0u64;

    while !stop.load(Ordering::SeqCst) {
        raw.clear();
        let available = io.consumer.slots();
        if available == 0 {
            std::thread::sleep(Duration::from_millis(10));
        } else if let Ok(chunk) = io.consumer.read_chunk(available) {
            let (a, b) = chunk.as_slices();
            raw.extend_from_slice(a);
            raw.extend_from_slice(b);
            chunk.commit_all();
        }

        if !raw.is_empty() {
            let gain = f32::from_bits(io.gain.load(Ordering::Relaxed));
            out.clear();
            resampler.process(&raw, &mut out);
            if (gain - 1.0).abs() > f32::EPSILON {
                out.iter_mut()
                    .for_each(|s| *s = (*s * gain).clamp(-1.0, 1.0));
            }
            let start = {
                let mut ring = io.shared.ring.lock().unwrap_or_else(|e| e.into_inner());
                let start = ring.end();
                ring.push(&out);
                start
            };
            decisions.clear();
            vad.push(&out, &mut decisions);
            if let Some(&last) = decisions.last() {
                active = last;
            }
            if let Ok(mut sink) = io.sink.lock()
                && let Some(sink) = sink.as_mut()
            {
                sink.on_audio(start, &out, &decisions);
            }
            window.extend_from_slice(&out);

            let digital_silence = raw.iter().all(|s| s.abs() < 1e-7);
            match (digital_silence, silent_since) {
                (true, None) => silent_since = Some(Instant::now()),
                (false, Some(_)) => {
                    silent_since = None;
                    if warned_silent {
                        warned_silent = false;
                        set_issue(&io, None);
                    }
                }
                _ => {}
            }
        }

        if let Some(since) = silent_since
            && !warned_silent
            && since.elapsed() > SILENCE_WARNING
        {
            warned_silent = true;
            set_issue(
                &io,
                Some(AudioIssue::new(
                    "silent_input",
                    "Voxlumeo is receiving complete silence. Check the input is unmuted and that microphone access is allowed in System Settings › Privacy & Security › Microphone.",
                )),
            );
        }

        if last_level.elapsed() >= LEVEL_INTERVAL {
            last_level = Instant::now();
            let (rms_db, peak_db) = dsp::levels(&window);
            window.clear();
            let dropped = io.dropped.load(Ordering::Relaxed);
            if dropped > last_dropped {
                log::warn!(
                    "audio capture queue overflowed; {} samples dropped",
                    dropped - last_dropped
                );
                last_dropped = dropped;
            }
            (io.emit)(AudioEvent::Level(LevelUpdate {
                session_id: io.session_id.clone(),
                rms_db,
                peak_db,
                level: dsp::meter_value(rms_db.max(peak_db - 12.0)),
                active,
                clipping: peak_db > -0.5,
                elapsed_ms: io.shared.clock.elapsed_ms(),
            }));
        }
    }
}

fn set_issue(io: &Inputs, issue: Option<AudioIssue>) {
    let snapshot = {
        let mut snap = io.shared.snapshot.lock().unwrap_or_else(|e| e.into_inner());
        if snap.session_id.as_deref() != Some(io.session_id.as_str()) {
            return;
        }
        snap.issue = issue;
        snap.clone()
    };
    (io.emit)(AudioEvent::Status(io.shared.with_elapsed(snapshot)));
}

/// Shared handle used by the owner thread to keep one sink across device
/// switches within a session.
pub fn new_sink() -> SharedSink {
    Arc::new(Mutex::new(None))
}
