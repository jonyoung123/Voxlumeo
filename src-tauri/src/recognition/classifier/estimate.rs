//! The built-in sound estimate: a few classic signal features, no model.
//!
//! Per 32 ms frame (512 samples, 16 ms hop): energy, spectral flatness and a
//! normalised autocorrelation pitch. Per 0.975 s window:
//!
//! - **modulation**: speech rises and falls with syllables and pauses
//!   (high frame-energy variation, frequent dips); music is steadier.
//! - **held pitch**: singing holds notes; speech pitch glides.
//! - **flatness**: noise is flat; voice and instruments are peaky.
//!
//! It can't tell a choir from an organ chord or a recording from a live
//! band, so its labels are shown as an estimate and only steer routing.

use super::{ClassifierKind, Scores, SoundModel, rms_db};

const FRAME: usize = 512;
const HOP: usize = 256;
const FFT: usize = 1024;
/// Autocorrelation lags for 80–1000 Hz at 16 kHz.
const MIN_LAG: usize = 16;
const MAX_LAG: usize = 200;
/// Frames quieter than this are treated as pauses for voicing.
const ACTIVE_DB: f32 = -50.0;
const FRAME_MS: f32 = HOP as f32 * 1000.0 / 16_000.0;

/// Energy-envelope history for rhythm (about 1.9 s of frames).
const ENVELOPE_FRAMES: usize = 120;
/// Beat-period lags: 0.24–0.64 s (94–250 BPM); each is confirmed at 2×.
const BEAT_LAGS: std::ops::RangeInclusive<usize> = 15..=40;

pub struct Estimator {
    fft: Fft,
    window: Vec<f32>,
    re: Vec<f32>,
    im: Vec<f32>,
    envelope: std::collections::VecDeque<f32>,
}

impl Default for Estimator {
    fn default() -> Self {
        let window = (0..FRAME)
            .map(|i| 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / FRAME as f32).cos())
            .collect();
        Self {
            fft: Fft::new(FFT),
            window,
            re: vec![0.0; FFT],
            im: vec![0.0; FFT],
            envelope: std::collections::VecDeque::with_capacity(ENVELOPE_FRAMES + 64),
        }
    }
}

/// Features of one window, exposed for tests and measurement.
#[derive(Debug, Clone, Copy, Default)]
pub struct Features {
    pub rms_db: f32,
    /// Coefficient of variation of frame RMS.
    pub variation: f32,
    /// Fraction of frames below 30% of the mean frame RMS.
    pub dips: f32,
    /// Fraction of active frames with a clear pitch.
    pub voiced: f32,
    /// Mean length (ms) of runs of steady pitch.
    pub held_ms: f32,
    /// Mean spectral flatness of active frames (0 tonal – 1 noise).
    pub flatness: f32,
    /// Regularity of the energy envelope at beat periods (0–1): drums and
    /// strummed accompaniment repeat; syllables don't.
    pub rhythm: f32,
}

fn ramp(x: f32, lo: f32, hi: f32) -> f32 {
    ((x - lo) / (hi - lo)).clamp(0.0, 1.0)
}

impl Features {
    pub fn scores(&self) -> Scores {
        let silence = 1.0 - ramp(self.rms_db, -60.0, -45.0);
        let sound = 1.0 - silence;
        let modulation = 0.5 * ramp(self.variation, 0.35, 0.9) + 0.5 * ramp(self.dips, 0.05, 0.3);
        let held = ramp(self.held_ms, 120.0, 350.0);
        let tonal = 1.0 - ramp(self.flatness, 0.25, 0.5);
        let beat = ramp(self.rhythm, 0.3, 0.6);
        Scores {
            silence,
            speech: sound
                * modulation
                * ramp(self.voiced, 0.15, 0.4)
                * (1.0 - 0.6 * held)
                * (1.0 - beat),
            music: sound * ((1.0 - modulation) * tonal).max(beat),
            singing: sound * held * ramp(self.voiced, 0.4, 0.75) * (1.0 - 0.5 * modulation),
        }
    }
}

impl Estimator {
    pub fn features(&mut self, window: &[f32]) -> Features {
        let mut rms = Vec::with_capacity(window.len() / HOP);
        let mut flat_sum = 0.0;
        let mut active = 0usize;
        let mut voiced = 0usize;
        let mut pitches: Vec<Option<f32>> = Vec::with_capacity(window.len() / HOP);
        let mut start = 0;
        while start + FRAME <= window.len() {
            let frame = &window[start..start + FRAME];
            let level = rms_db(frame);
            rms.push(10f32.powf(level / 20.0));
            if level < ACTIVE_DB {
                pitches.push(None);
                start += HOP;
                continue;
            }
            active += 1;
            let (flatness, pitch) = self.analyse(frame);
            flat_sum += flatness;
            if pitch.is_some() {
                voiced += 1;
            }
            pitches.push(pitch);
            start += HOP;
        }

        let rhythm = self.rhythm(&rms);
        let mean = rms.iter().sum::<f32>() / rms.len().max(1) as f32;
        let variance =
            rms.iter().map(|r| (r - mean).powi(2)).sum::<f32>() / rms.len().max(1) as f32;
        let variation = if mean > 0.0 {
            variance.sqrt() / mean
        } else {
            0.0
        };
        let dips = rms.iter().filter(|r| **r < 0.3 * mean).count() as f32 / rms.len().max(1) as f32;

        // Runs of consecutive voiced frames whose pitch moves less than about
        // half a semitone per hop.
        let mut runs = Vec::new();
        let mut run = 0usize;
        for pair in pitches.windows(2) {
            match (pair[0], pair[1]) {
                (Some(a), Some(b)) if (b / a).log2().abs() < 0.04 => run += 1,
                _ => {
                    if run > 0 {
                        runs.push(run);
                    }
                    run = 0;
                }
            }
        }
        if run > 0 {
            runs.push(run);
        }
        // Weight runs by their length, so one long held note counts more
        // than many short syllables.
        let total: usize = runs.iter().sum();
        let held_frames = if total > 0 {
            runs.iter().map(|r| r * r).sum::<usize>() as f32 / total as f32
        } else {
            0.0
        };

        Features {
            rms_db: rms_db(window),
            variation,
            dips,
            voiced: if active > 0 {
                voiced as f32 / active as f32
            } else {
                0.0
            },
            held_ms: held_frames * FRAME_MS,
            flatness: if active > 0 {
                flat_sum / active as f32
            } else {
                1.0
            },
            rhythm,
        }
    }

    /// Peak normalised autocorrelation of the recent energy envelope at
    /// beat-period lags.
    fn rhythm(&mut self, frames: &[f32]) -> f32 {
        self.envelope.extend(frames.iter().copied());
        while self.envelope.len() > ENVELOPE_FRAMES {
            self.envelope.pop_front();
        }
        let n = self.envelope.len();
        if n < 2 * BEAT_LAGS.end() + 20 {
            return 0.0;
        }
        let mean = self.envelope.iter().sum::<f32>() / n as f32;
        let x: Vec<f32> = self.envelope.iter().map(|v| v - mean).collect();
        let r0: f32 = x.iter().map(|v| v * v).sum();
        if r0 <= 1e-9 {
            return 0.0;
        }
        let r = |lag: usize| {
            let sum: f32 = x[lag..].iter().zip(&x).map(|(a, b)| a * b).sum();
            sum / r0 * n as f32 / (n - lag) as f32
        };
        // A beat repeats at its period and at twice it; uneven syllables
        // rarely line up both times.
        BEAT_LAGS
            .map(|lag| r(lag).min(r(2 * lag)))
            .fold(0.0, f32::max)
            .clamp(0.0, 1.0)
    }

    /// Spectral flatness and pitch (Hz) of one frame.
    fn analyse(&mut self, frame: &[f32]) -> (f32, Option<f32>) {
        for i in 0..FFT {
            self.re[i] = if i < FRAME {
                frame[i] * self.window[i]
            } else {
                0.0
            };
            self.im[i] = 0.0;
        }
        self.fft.run(&mut self.re, &mut self.im, false);
        // Power spectrum; flatness over ~60 Hz – 8 kHz.
        let mut log_sum = 0.0f32;
        let mut sum = 0.0f32;
        let bins = 4..FFT / 2;
        let count = bins.len() as f32;
        for k in 0..FFT {
            let p = self.re[k] * self.re[k] + self.im[k] * self.im[k];
            if bins.contains(&k) {
                log_sum += (p + 1e-12).ln();
                sum += p + 1e-12;
            }
            self.re[k] = p;
            self.im[k] = 0.0;
        }
        let flatness = ((log_sum / count).exp() / (sum / count)).clamp(0.0, 1.0);
        // Autocorrelation = inverse FFT of the power spectrum.
        self.fft.run(&mut self.re, &mut self.im, true);
        let r0 = self.re[0];
        if r0 <= 0.0 {
            return (flatness, None);
        }
        let mut best = (0usize, 0.0f32);
        for (lag, value) in self.re.iter().enumerate().take(MAX_LAG + 1).skip(MIN_LAG) {
            // Unbiased: compensate for the shrinking overlap.
            let r = value / r0 * FRAME as f32 / (FRAME - lag) as f32;
            if r > best.1 {
                best = (lag, r);
            }
        }
        let pitch = (best.1 > 0.55).then(|| 16_000.0 / best.0 as f32);
        (flatness, pitch)
    }
}

impl SoundModel for Estimator {
    fn kind(&self) -> ClassifierKind {
        ClassifierKind::Estimate
    }

    fn scores(&mut self, window: &[f32]) -> Scores {
        self.features(window).scores()
    }
}

/// A small in-place iterative radix-2 complex FFT (power-of-two sizes).
struct Fft {
    n: usize,
    cos: Vec<f32>,
    sin: Vec<f32>,
}

impl Fft {
    fn new(n: usize) -> Self {
        assert!(n.is_power_of_two());
        let (cos, sin) = (0..n / 2)
            .map(|k| {
                let a = -2.0 * std::f32::consts::PI * k as f32 / n as f32;
                (a.cos(), a.sin())
            })
            .unzip();
        Self { n, cos, sin }
    }

    fn run(&self, re: &mut [f32], im: &mut [f32], inverse: bool) {
        let n = self.n;
        let mut j = 0;
        for i in 1..n {
            let mut bit = n >> 1;
            while j & bit != 0 {
                j ^= bit;
                bit >>= 1;
            }
            j |= bit;
            if i < j {
                re.swap(i, j);
                im.swap(i, j);
            }
        }
        let sign = if inverse { -1.0 } else { 1.0 };
        let mut len = 2;
        while len <= n {
            let step = n / len;
            for start in (0..n).step_by(len) {
                for k in 0..len / 2 {
                    let (wr, wi) = (self.cos[k * step], sign * self.sin[k * step]);
                    let (a, b) = (start + k, start + k + len / 2);
                    let tr = re[b] * wr - im[b] * wi;
                    let ti = re[b] * wi + im[b] * wr;
                    re[b] = re[a] - tr;
                    im[b] = im[a] - ti;
                    re[a] += tr;
                    im[a] += ti;
                }
            }
            len <<= 1;
        }
        if inverse {
            let scale = 1.0 / n as f32;
            re.iter_mut().for_each(|x| *x *= scale);
            im.iter_mut().for_each(|x| *x *= scale);
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::super::{SoundLabel, WINDOW_SAMPLES, decide};
    use super::*;
    use std::f32::consts::TAU;

    /// Deterministic pseudo-random noise in [-1, 1].
    pub fn noise(seed: &mut u32) -> f32 {
        *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (*seed >> 8) as f32 / (1u32 << 23) as f32 - 1.0
    }

    /// Glottal-like pulse train: harmonics of `f0` with falling amplitude.
    fn voice(f0: f32, phase: &mut f32) -> f32 {
        *phase += TAU * f0 / 16_000.0;
        (1..=8)
            .map(|h| (h as f32 * *phase).sin() / h as f32)
            .sum::<f32>()
            * 0.15
    }

    /// Syllables of irregular length (120–320 ms) with gliding pitch,
    /// short gaps and an occasional breath pause.
    pub fn speech_like(seconds: f32) -> Vec<f32> {
        let n = (seconds * 16_000.0) as usize;
        let mut out = Vec::with_capacity(n);
        let mut phase = 0.0;
        let mut seed = 7;
        while out.len() < n {
            let r = (noise(&mut seed) + 1.0) / 2.0;
            let syllable = (1_920.0 + r * 3_200.0) as usize;
            let gap = (480.0 + (noise(&mut seed) + 1.0) * 1_200.0) as usize;
            let base = 100.0 + 50.0 * (noise(&mut seed) + 1.0) / 2.0;
            for i in 0..syllable {
                let x = i as f32 / syllable as f32;
                let f0 = base * (1.0 + 0.25 * x - 0.1 * x * x);
                out.push((x * std::f32::consts::PI).sin() * voice(f0, &mut phase));
            }
            let pause = if r > 0.85 { 6_000 } else { gap };
            out.extend((0..pause).map(|_| 0.002 * noise(&mut seed)));
        }
        out.truncate(n);
        out
    }

    /// A held sung vowel: steady notes with light vibrato.
    pub fn singing_like(seconds: f32) -> Vec<f32> {
        let notes = [220.0, 247.0, 262.0, 220.0];
        let n = (seconds * 16_000.0) as usize;
        let mut phase = 0.0;
        (0..n)
            .map(|i| {
                let t = i as f32 / 16_000.0;
                let note = notes[(t / 0.8) as usize % notes.len()];
                let f0 = note * (1.0 + 0.004 * (TAU * 5.5 * t).sin());
                let envelope = 0.8 + 0.2 * (TAU * 0.5 * t).sin();
                envelope * voice(f0, &mut phase)
            })
            .collect()
    }

    /// Instrumental: a sustained chord with a soft rhythm and a little noise.
    pub fn music_like(seconds: f32) -> Vec<f32> {
        let chords = [
            [261.6, 329.6, 392.0],
            [220.0, 261.6, 329.6],
            [174.6, 220.0, 261.6],
        ];
        let n = (seconds * 16_000.0) as usize;
        let mut seed = 3;
        (0..n)
            .map(|i| {
                let t = i as f32 / 16_000.0;
                let chord = chords[(t / 1.5) as usize % chords.len()];
                let tone: f32 = chord
                    .iter()
                    .map(|f| {
                        (TAU * f * t).sin()
                            + 0.4 * (TAU * 2.0 * f * t).sin()
                            + 0.2 * (TAU * 3.0 * f * t).sin()
                    })
                    .sum::<f32>()
                    * 0.08;
                let beat = (t / 0.5).fract();
                let drum = if beat < 0.04 {
                    0.3 * noise(&mut seed) * (1.0 - beat / 0.04)
                } else {
                    0.0
                };
                tone * (0.85 + 0.15 * (TAU * 2.0 * t).cos()) + drum
            })
            .collect()
    }

    fn labels(audio: &[f32]) -> Vec<SoundLabel> {
        let mut e = Estimator::default();
        audio
            .as_chunks::<WINDOW_SAMPLES>()
            .0
            .iter()
            .map(|w| decide(&e.scores(w)).0)
            .collect()
    }

    fn majority(labels: &[SoundLabel], want: impl Fn(SoundLabel) -> bool) -> bool {
        labels.iter().filter(|l| want(**l)).count() * 3 >= labels.len() * 2
    }

    #[test]
    fn fft_round_trips() {
        let fft = Fft::new(16);
        let mut re: Vec<f32> = (0..16).map(|i| (i as f32 * 0.7).sin()).collect();
        let original = re.clone();
        let mut im = vec![0.0; 16];
        fft.run(&mut re, &mut im, false);
        fft.run(&mut re, &mut im, true);
        for (a, b) in re.iter().zip(&original) {
            assert!((a - b).abs() < 1e-4);
        }
    }

    #[test]
    fn digital_silence_and_room_hiss_are_silence() {
        assert!(
            labels(&vec![0.0; WINDOW_SAMPLES * 3])
                .iter()
                .all(|l| *l == SoundLabel::Silence)
        );
        let mut seed = 1;
        let hiss: Vec<f32> = (0..WINDOW_SAMPLES * 3)
            .map(|_| 0.0005 * noise(&mut seed))
            .collect();
        assert!(labels(&hiss).iter().all(|l| *l == SoundLabel::Silence));
    }

    #[test]
    fn synthetic_speech_singing_and_music_are_told_apart() {
        let speech = labels(&speech_like(8.0));
        assert!(
            majority(&speech, |l| l == SoundLabel::Speech),
            "speech: {speech:?}"
        );
        let sung = labels(&singing_like(8.0));
        assert!(
            majority(&sung, |l| l == SoundLabel::Singing),
            "singing: {sung:?}"
        );
        let music = labels(&music_like(9.0));
        assert!(
            majority(&music, SoundLabel::is_music_like),
            "music: {music:?}"
        );
    }

    #[test]
    fn broadband_noise_is_not_music() {
        let mut seed = 9;
        let noise: Vec<f32> = (0..WINDOW_SAMPLES * 4)
            .map(|_| 0.2 * noise(&mut seed))
            .collect();
        assert!(
            labels(&noise).iter().all(|l| !l.is_music_like()),
            "{:?}",
            labels(&noise)
        );
    }
}
