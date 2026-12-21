//! Sound classification used as a *routing signal* (AGENTS.md §6), never as
//! a hard decision: silence, speech, music, singing, speech over music, or
//! uncertain.
//!
//! - Two interchangeable models behind [`SoundModel`]: the built-in
//!   [`estimate::Estimator`] (signal features, always available, labelled
//!   an estimate) and the optional [`yamnet::Yamnet`] (Google's AudioSet
//!   classifier, downloaded on request).
//! - Both see the same non-overlapping 0.975 s windows (YAMNet's patch
//!   length). [`Classifier`] smooths their scores and applies hysteresis so
//!   a label must win twice in a row before it changes.
//! - Runs on the audio processing thread: both models cost a few
//!   milliseconds per second of audio.

pub mod estimate;
pub mod yamnet;

use serde::Serialize;

use super::windowing::RATE;

/// 0.975 s at 16 kHz.
pub const WINDOW_SAMPLES: usize = 15_600;
/// Score smoothing (exponential moving average weight of the new window).
const ALPHA: f32 = 0.6;
/// Consecutive windows a new label must win before it is adopted.
const HOLD: u8 = 2;

/// Each score is 0–1 and independent (they need not sum to 1).
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Scores {
    pub silence: f32,
    pub speech: f32,
    pub music: f32,
    pub singing: f32,
}

impl Scores {
    fn blend(self, next: Scores, alpha: f32) -> Scores {
        let mix = |a: f32, b: f32| a + alpha * (b - a);
        Scores {
            silence: mix(self.silence, next.silence),
            speech: mix(self.speech, next.speech),
            music: mix(self.music, next.music),
            singing: mix(self.singing, next.singing),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SoundLabel {
    Silence,
    Speech,
    Music,
    /// Sung or held melodic voice, with or without accompaniment.
    Singing,
    /// Speech over music.
    Mixed,
    Uncertain,
}

impl SoundLabel {
    /// Worth a recording fingerprint: music, possibly with vocals.
    pub fn is_music_like(self) -> bool {
        matches!(self, SoundLabel::Music | SoundLabel::Singing)
    }
}

impl Classification {
    /// Instrumental music with little sign of speech: transcription drops
    /// to lowest priority (it still runs; music can carry words).
    pub fn is_instrumental(&self) -> bool {
        self.label == SoundLabel::Music && self.scores.speech < 0.25
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ClassifierKind {
    /// Built-in signal estimate.
    Estimate,
    /// YAMNet (AudioSet) model.
    Yamnet,
}

pub trait SoundModel: Send {
    fn kind(&self) -> ClassifierKind;
    /// Scores for exactly [`WINDOW_SAMPLES`] samples of 16 kHz mono audio.
    fn scores(&mut self, window: &[f32]) -> Scores;
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Classification {
    pub label: SoundLabel,
    /// The deciding (smoothed) score, 0–1. Not a calibrated probability.
    pub confidence: f32,
    /// Smoothed scores, for routing that should not rely on the label alone.
    pub scores: Scores,
    pub kind: ClassifierKind,
    /// Session time at the end of the window.
    pub at_ms: u64,
}

/// Turn (smoothed) scores into a label. Order matters: singing and mixed
/// are checked before their parts.
pub fn decide(s: &Scores) -> (SoundLabel, f32) {
    if s.silence >= 0.6 {
        return (SoundLabel::Silence, s.silence);
    }
    if s.singing >= 0.4 {
        return (SoundLabel::Singing, s.singing);
    }
    if s.speech >= 0.4 && s.music >= 0.4 {
        return (SoundLabel::Mixed, s.speech.min(s.music));
    }
    if s.speech >= 0.5 && s.speech >= s.music {
        return (SoundLabel::Speech, s.speech);
    }
    if s.music >= 0.5 {
        return (SoundLabel::Music, s.music);
    }
    (SoundLabel::Uncertain, s.speech.max(s.music).max(s.singing))
}

pub struct Classifier {
    model: Box<dyn SoundModel>,
    buffer: Vec<f32>,
    /// Absolute sample index of `buffer[0]`.
    buffer_start: u64,
    smoothed: Option<Scores>,
    label: SoundLabel,
    challenger: Option<(SoundLabel, u8)>,
}

impl Classifier {
    pub fn new(model: Box<dyn SoundModel>) -> Self {
        Self {
            model,
            buffer: Vec::with_capacity(WINDOW_SAMPLES),
            buffer_start: 0,
            smoothed: None,
            label: SoundLabel::Uncertain,
            challenger: None,
        }
    }

    pub fn kind(&self) -> ClassifierKind {
        self.model.kind()
    }

    /// Feed audio; returns a classification for each completed window.
    pub fn push(&mut self, start: u64, mut samples: &[f32], out: &mut Vec<Classification>) {
        if self.buffer.is_empty() {
            self.buffer_start = start;
        }
        while !samples.is_empty() {
            let take = (WINDOW_SAMPLES - self.buffer.len()).min(samples.len());
            self.buffer.extend_from_slice(&samples[..take]);
            samples = &samples[take..];
            if self.buffer.len() == WINDOW_SAMPLES {
                let raw = self.model.scores(&self.buffer);
                let end = self.buffer_start + WINDOW_SAMPLES as u64;
                out.push(self.update(raw, end * 1000 / RATE));
                self.buffer.clear();
                self.buffer_start = end;
            }
        }
    }

    fn update(&mut self, raw: Scores, at_ms: u64) -> Classification {
        let first = self.smoothed.is_none();
        let smoothed = match self.smoothed {
            Some(previous) => previous.blend(raw, ALPHA),
            None => raw,
        };
        self.smoothed = Some(smoothed);
        let (candidate, score) = decide(&smoothed);
        if first || candidate == self.label {
            self.label = candidate;
            self.challenger = None;
        } else {
            let count = match self.challenger {
                Some((label, n)) if label == candidate => n + 1,
                _ => 1,
            };
            if count >= HOLD {
                self.label = candidate;
                self.challenger = None;
            } else {
                self.challenger = Some((candidate, count));
            }
        }
        let confidence = if self.label == candidate {
            score
        } else {
            decide_score(&smoothed, self.label)
        };
        Classification {
            label: self.label,
            confidence,
            scores: smoothed,
            kind: self.model.kind(),
            at_ms,
        }
    }
}

fn decide_score(s: &Scores, label: SoundLabel) -> f32 {
    match label {
        SoundLabel::Silence => s.silence,
        SoundLabel::Speech => s.speech,
        SoundLabel::Music => s.music,
        SoundLabel::Singing => s.singing,
        SoundLabel::Mixed => s.speech.min(s.music),
        SoundLabel::Uncertain => s.speech.max(s.music).max(s.singing),
    }
}

/// Root-mean-square level in dBFS (−120 for digital silence).
pub(crate) fn rms_db(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return -120.0;
    }
    let energy = samples.iter().map(|x| x * x).sum::<f32>() / samples.len() as f32;
    if energy <= 1e-12 {
        -120.0
    } else {
        10.0 * energy.log10()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fixed(Vec<Scores>);
    impl SoundModel for Fixed {
        fn kind(&self) -> ClassifierKind {
            ClassifierKind::Estimate
        }
        fn scores(&mut self, _: &[f32]) -> Scores {
            self.0.remove(0)
        }
    }

    const SPEECH: Scores = Scores {
        silence: 0.0,
        speech: 0.9,
        music: 0.1,
        singing: 0.0,
    };
    const MUSIC: Scores = Scores {
        silence: 0.0,
        speech: 0.0,
        music: 0.9,
        singing: 0.1,
    };

    #[test]
    fn decides_labels_in_priority_order() {
        assert_eq!(decide(&SPEECH).0, SoundLabel::Speech);
        assert_eq!(decide(&MUSIC).0, SoundLabel::Music);
        let mixed = Scores {
            speech: 0.6,
            music: 0.6,
            ..Scores::default()
        };
        assert_eq!(decide(&mixed).0, SoundLabel::Mixed);
        let sung = Scores {
            singing: 0.5,
            music: 0.7,
            ..Scores::default()
        };
        assert_eq!(decide(&sung).0, SoundLabel::Singing);
        assert_eq!(decide(&Scores::default()).0, SoundLabel::Uncertain);
        let quiet = Scores {
            silence: 0.9,
            speech: 0.9,
            ..Scores::default()
        };
        assert_eq!(decide(&quiet).0, SoundLabel::Silence);
    }

    #[test]
    fn hysteresis_ignores_a_single_contrary_window_and_reports_window_times() {
        let mut seq = vec![SPEECH; 3];
        seq.push(MUSIC); // one blip
        seq.extend([SPEECH; 2]);
        seq.extend([MUSIC; 4]);
        let mut c = Classifier::new(Box::new(Fixed(seq)));
        let mut out = Vec::new();
        // Feed in odd-sized blocks to exercise buffering.
        let audio = vec![0.0f32; WINDOW_SAMPLES * 10];
        for (i, block) in audio.chunks(7_001).enumerate() {
            c.push((i * 7_001) as u64, block, &mut out);
        }
        let labels: Vec<_> = out.iter().map(|c| c.label).collect();
        assert_eq!(labels.len(), 10);
        assert!(
            labels[..6].iter().all(|l| *l == SoundLabel::Speech),
            "{labels:?}"
        );
        assert_eq!(labels[9], SoundLabel::Music);
        assert_eq!(out[0].at_ms, 975);
        assert_eq!(out[9].at_ms, 9_750);
    }
}

/// Label distribution of both classifiers on real clips (measurement only):
/// `VX_CLIPS=<dir> VX_YAMNET=<onnx> cargo test measure_classifiers -- --ignored --nocapture`
/// The directory holds `sermon.wav`/`service.wav` (speech), `m*.wav`
/// (instrumental loops), `sing*.wav` (sung); speech over music is mixed here.
#[cfg(test)]
mod measure {
    use super::*;
    use std::collections::BTreeMap;
    use std::path::{Path, PathBuf};

    fn read(path: &Path) -> Vec<f32> {
        let mut r = hound::WavReader::open(path).expect("wav");
        assert_eq!(r.spec().sample_rate, 16_000, "{path:?} must be 16 kHz mono");
        r.samples::<i16>()
            .map(|s| s.unwrap() as f32 / 32_768.0)
            .collect()
    }

    fn files(dir: &Path, prefix: &str) -> Vec<PathBuf> {
        let mut v: Vec<_> = std::fs::read_dir(dir)
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                let name = p.file_name().unwrap().to_string_lossy().to_string();
                name.starts_with(prefix) && name.ends_with(".wav")
            })
            .collect();
        v.sort();
        v
    }

    fn concat(paths: &[PathBuf], repeat: usize) -> Vec<f32> {
        paths
            .iter()
            .flat_map(|p| {
                let a = read(p);
                std::iter::repeat_n(a, repeat).flatten()
            })
            .collect()
    }

    fn run(
        model: Box<dyn SoundModel>,
        audio: &[f32],
    ) -> (BTreeMap<String, usize>, std::time::Duration) {
        let mut c = Classifier::new(model);
        let mut out = Vec::new();
        let started = std::time::Instant::now();
        c.push(0, audio, &mut out);
        let elapsed = started.elapsed();
        let mut counts = BTreeMap::new();
        for x in &out {
            *counts.entry(format!("{:?}", x.label)).or_insert(0) += 1;
        }
        (counts, elapsed / out.len().max(1) as u32)
    }

    #[test]
    #[ignore]
    fn measure_classifiers() {
        let dir = PathBuf::from(std::env::var("VX_CLIPS").expect("VX_CLIPS"));
        let speech = concat(&[dir.join("sermon.wav"), dir.join("service.wav")], 1);
        let music = concat(&files(&dir, "m"), 2);
        let sung = concat(&files(&dir, "sing"), 1);
        // A music bed 10 dB under the speech, as under a sermon.
        let level = |a: &[f32]| (a.iter().map(|x| x * x).sum::<f32>() / a.len() as f32).sqrt();
        let bed = level(&speech) / level(&music) * 10f32.powf(-10.0 / 20.0);
        let mixed: Vec<f32> = speech
            .iter()
            .zip(music.iter().cycle())
            .map(|(s, m)| s + bed * m)
            .collect();
        let sets = [
            ("speech", &speech),
            ("music", &music),
            ("singing (TTS)", &sung),
            ("speech over music", &mixed),
        ];
        let yamnet = std::env::var("VX_YAMNET").ok();
        for (name, audio) in sets {
            // Mean raw scores and estimate features, for tuning.
            let mut e = estimate::Estimator::default();
            let windows: Vec<&[f32]> = audio
                .as_chunks::<WINDOW_SAMPLES>()
                .0
                .iter()
                .map(|w| w.as_slice())
                .collect();
            let feats: Vec<_> = windows.iter().map(|w| e.features(w)).collect();
            let n = feats.len() as f32;
            let avg = |f: &dyn Fn(&estimate::Features) -> f32| feats.iter().map(f).sum::<f32>() / n;
            println!(
                "features | {name:18} | var {:.2} dips {:.2} voiced {:.2} held {:.0} ms flat {:.2} rhythm {:.2}",
                avg(&|f| f.variation),
                avg(&|f| f.dips),
                avg(&|f| f.voiced),
                avg(&|f| f.held_ms),
                avg(&|f| f.flatness),
                avg(&|f| f.rhythm)
            );
            if let Some(path) = &yamnet {
                let mut model = yamnet::Yamnet::load(Path::new(path)).expect("yamnet");
                let s: Vec<Scores> = windows.iter().map(|w| model.scores(w)).collect();
                let avg = |f: &dyn Fn(&Scores) -> f32| s.iter().map(f).sum::<f32>() / n;
                println!(
                    "yamnet sc| {name:18} | speech {:.2} music {:.2} singing {:.2} silence {:.2}",
                    avg(&|x| x.speech),
                    avg(&|x| x.music),
                    avg(&|x| x.singing),
                    avg(&|x| x.silence)
                );
            }
            let (counts, per) = run(Box::new(estimate::Estimator::default()), audio);
            println!(
                "estimate | {name:18} | {:5.1} s | {counts:?} | {per:?}/window",
                audio.len() as f32 / 16_000.0
            );
            if let Some(path) = &yamnet {
                let model = yamnet::Yamnet::load(Path::new(path)).expect("yamnet");
                let (counts, per) = run(Box::new(model), audio);
                println!(
                    "yamnet   | {name:18} | {:5.1} s | {counts:?} | {per:?}/window",
                    audio.len() as f32 / 16_000.0
                );
            }
        }
    }
}
