//! Signal processing for the capture pipeline: resampling to the 16 kHz
//! mono format the recognisers use, and level measurement. Runs on the
//! processing thread, never in the real-time capture callback.

use std::collections::VecDeque;
use std::f64::consts::PI;

/// Sample rate of everything downstream of capture (Whisper's native rate).
pub const TARGET_RATE: u32 = 16_000;

const FIR_TAPS: usize = 63;

/// Streaming resampler: a windowed-sinc low-pass (when downsampling) followed
/// by linear interpolation. Good enough for speech recognition and cheap
/// (63 multiply-adds per input sample); keeps phase across calls.
pub struct Resampler {
    step: f64,
    pos: f64,
    fir: Vec<f32>,
    delay: VecDeque<f32>,
    filtered: Vec<f32>,
}

impl Resampler {
    pub fn new(input_rate: u32) -> Self {
        let step = f64::from(input_rate) / f64::from(TARGET_RATE);
        // Only low-pass when the input is meaningfully faster than 16 kHz.
        let fir = if step > 1.05 {
            lowpass(0.45 / step, FIR_TAPS)
        } else {
            Vec::new()
        };
        Self {
            step,
            pos: 0.0,
            delay: VecDeque::from(vec![0.0; fir.len().saturating_sub(1)]),
            fir,
            filtered: Vec::new(),
        }
    }

    /// Append resampled output for `input` to `out`.
    pub fn process(&mut self, input: &[f32], out: &mut Vec<f32>) {
        if (self.step - 1.0).abs() < 1e-9 {
            out.extend_from_slice(input);
            return;
        }
        if self.fir.is_empty() {
            self.filtered.extend_from_slice(input);
        } else {
            for &x in input {
                self.delay.push_back(x);
                let mut acc = 0.0f32;
                for (tap, sample) in self.fir.iter().zip(self.delay.iter()) {
                    acc += tap * sample;
                }
                self.filtered.push(acc);
                self.delay.pop_front();
            }
        }
        while self.pos + 1.0 < self.filtered.len() as f64 {
            let i = self.pos.floor() as usize;
            let frac = (self.pos - i as f64) as f32;
            let a = self.filtered[i];
            let b = self.filtered[i + 1];
            out.push(a + (b - a) * frac);
            self.pos += self.step;
        }
        let consumed = (self.pos.floor() as usize).min(self.filtered.len());
        self.filtered.drain(..consumed);
        self.pos -= consumed as f64;
    }
}

/// Blackman-windowed sinc low-pass; `cutoff` is a fraction of the input rate.
fn lowpass(cutoff: f64, taps: usize) -> Vec<f32> {
    let m = (taps - 1) as f64;
    let mut h: Vec<f64> = (0..taps)
        .map(|n| {
            let x = n as f64 - m / 2.0;
            let sinc = if x == 0.0 {
                2.0 * cutoff
            } else {
                (2.0 * PI * cutoff * x).sin() / (PI * x)
            };
            let w = 0.42 - 0.5 * (2.0 * PI * n as f64 / m).cos()
                + 0.08 * (4.0 * PI * n as f64 / m).cos();
            sinc * w
        })
        .collect();
    let sum: f64 = h.iter().sum();
    h.iter_mut().for_each(|v| *v /= sum);
    h.into_iter().map(|v| v as f32).collect()
}

/// RMS and peak of a block, in dBFS (floored at -100).
pub fn levels(samples: &[f32]) -> (f32, f32) {
    if samples.is_empty() {
        return (-100.0, -100.0);
    }
    let mut sum = 0.0f64;
    let mut peak = 0.0f32;
    for &s in samples {
        sum += f64::from(s) * f64::from(s);
        peak = peak.max(s.abs());
    }
    let rms = (sum / samples.len() as f64).sqrt() as f32;
    (to_db(rms), to_db(peak))
}

pub fn to_db(amplitude: f32) -> f32 {
    if amplitude <= 1e-5 {
        -100.0
    } else {
        (20.0 * amplitude.log10()).max(-100.0)
    }
}

/// Meter position 0–100 for a dBFS value (−60 dB → 0, 0 dB → 100).
pub fn meter_value(db: f32) -> u8 {
    (((db + 60.0) / 60.0).clamp(0.0, 1.0) * 100.0).round() as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(freq: f32, rate: u32, secs: f32) -> Vec<f32> {
        let n = (rate as f32 * secs) as usize;
        (0..n)
            .map(|i| (2.0 * std::f32::consts::PI * freq * i as f32 / rate as f32).sin() * 0.5)
            .collect()
    }

    fn resample_all(rate: u32, input: &[f32], chunk: usize) -> Vec<f32> {
        let mut r = Resampler::new(rate);
        let mut out = Vec::new();
        for c in input.chunks(chunk) {
            r.process(c, &mut out);
        }
        out
    }

    #[test]
    fn produces_the_right_number_of_samples_from_common_rates() {
        for rate in [48_000, 44_100, 32_000, 22_050, 16_000, 8_000] {
            let input = sine(440.0, rate, 2.0);
            let out = resample_all(rate, &input, 480);
            let expected = 2.0 * TARGET_RATE as f32;
            assert!(
                (out.len() as f32 - expected).abs() < 40.0,
                "{rate}: {}",
                out.len()
            );
        }
    }

    #[test]
    fn keeps_speech_band_and_removes_aliasing_tones() {
        // 1 kHz passes, 12 kHz (above the 8 kHz Nyquist of 16 kHz) is removed.
        let pass = resample_all(48_000, &sine(1_000.0, 48_000, 1.0), 512);
        let stop = resample_all(48_000, &sine(12_000.0, 48_000, 1.0), 512);
        let (pass_db, _) = levels(&pass[800..]);
        let (stop_db, _) = levels(&stop[800..]);
        assert!(pass_db > -10.0, "pass band {pass_db}");
        assert!(stop_db < pass_db - 40.0, "stop band {stop_db}");
    }

    #[test]
    fn chunking_does_not_change_the_output() {
        let input = sine(300.0, 44_100, 0.5);
        let a = resample_all(44_100, &input, 1);
        let b = resample_all(44_100, &input, 4096);
        assert_eq!(a.len(), b.len());
        assert!(a.iter().zip(&b).all(|(x, y)| (x - y).abs() < 1e-5));
    }

    #[test]
    fn measures_levels() {
        assert_eq!(levels(&[]), (-100.0, -100.0));
        assert_eq!(levels(&[0.0; 100]).0, -100.0);
        let (rms, peak) = levels(&sine(1_000.0, 16_000, 0.5));
        assert!((peak - -6.0).abs() < 0.2, "{peak}");
        assert!((rms - -9.0).abs() < 0.2, "{rms}");
        assert_eq!(meter_value(-60.0), 0);
        assert_eq!(meter_value(0.0), 100);
        assert_eq!(meter_value(-30.0), 50);
    }
}
