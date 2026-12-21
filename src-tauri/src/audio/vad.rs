//! Conservative energy-based voice activity detection on 16 kHz mono audio.
//! It marks frames that are clearly louder than the tracked background; it
//! does not tell speech from music (that is the classifier's job, Phase 7).

use std::collections::VecDeque;

use super::dsp::levels;

/// 30 ms frames at 16 kHz.
pub const FRAME: usize = 480;
const MARGIN_DB: f32 = 9.0;
const ABSOLUTE_FLOOR_DB: f32 = -55.0;
/// Keep "active" this many frames after energy drops (≈300 ms).
const HANGOVER_FRAMES: u32 = 10;
/// Background = quietest frame in the last ≈4.5 s (minimum statistics):
/// speech has gaps between words, a steady hum does not.
const FLOOR_WINDOW: usize = 150;

pub struct EnergyVad {
    recent: VecDeque<f32>,
    hangover: u32,
    pending: Vec<f32>,
}

impl Default for EnergyVad {
    fn default() -> Self {
        Self {
            recent: VecDeque::with_capacity(FLOOR_WINDOW),
            hangover: 0,
            pending: Vec::with_capacity(FRAME),
        }
    }
}

impl EnergyVad {
    /// Feed samples; returns one decision per completed frame.
    pub fn push(&mut self, samples: &[f32], decisions: &mut Vec<bool>) {
        for &s in samples {
            self.pending.push(s);
            if self.pending.len() == FRAME {
                let (rms, _) = levels(&self.pending);
                decisions.push(self.decide(rms));
                self.pending.clear();
            }
        }
    }

    fn decide(&mut self, rms_db: f32) -> bool {
        if self.recent.len() == FLOOR_WINDOW {
            self.recent.pop_front();
        }
        self.recent.push_back(rms_db);
        let floor = self.noise_floor_db();
        let loud = rms_db > floor + MARGIN_DB && rms_db > ABSOLUTE_FLOOR_DB;
        if loud {
            self.hangover = HANGOVER_FRAMES;
            true
        } else if self.hangover > 0 {
            self.hangover -= 1;
            true
        } else {
            false
        }
    }

    /// Current background estimate (dBFS). Starts low so the first words count.
    pub fn noise_floor_db(&self) -> f32 {
        let min = self.recent.iter().copied().fold(f32::INFINITY, f32::min);
        if self.recent.len() < 10 {
            min.min(-60.0)
        } else {
            min
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(amp: f32, frames: usize) -> Vec<f32> {
        (0..frames * FRAME)
            .map(|i| (i as f32 * 0.3).sin() * amp)
            .collect()
    }

    fn noise(amp: f32, frames: usize) -> Vec<f32> {
        let mut x = 12345u32;
        (0..frames * FRAME)
            .map(|_| {
                x = x.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                ((x >> 16) as f32 / 32_768.0 - 1.0) * amp
            })
            .collect()
    }

    #[test]
    fn detects_speech_over_background_with_hangover() {
        let mut vad = EnergyVad::default();
        let mut d = Vec::new();
        vad.push(&noise(0.003, 40), &mut d);
        assert!(d.iter().skip(5).all(|v| !v), "quiet room is not speech");
        d.clear();
        vad.push(&tone(0.2, 20), &mut d);
        assert!(d.iter().all(|v| *v), "loud segment is active");
        d.clear();
        vad.push(&noise(0.003, 30), &mut d);
        assert!(d[..HANGOVER_FRAMES as usize].iter().all(|v| *v));
        assert!(d[HANGOVER_FRAMES as usize + 2..].iter().all(|v| !v));
    }

    #[test]
    fn adapts_to_a_steady_noisy_room() {
        let mut vad = EnergyVad::default();
        let mut d = Vec::new();
        vad.push(&noise(0.05, 400), &mut d);
        let tail = &d[d.len() - 50..];
        assert!(
            tail.iter().filter(|v| **v).count() < 5,
            "constant hum stops counting as speech"
        );
        assert!(vad.noise_floor_db() > -40.0);
    }

    #[test]
    fn never_triggers_on_digital_silence() {
        let mut vad = EnergyVad::default();
        let mut d = Vec::new();
        vad.push(&[0.0; FRAME * 20], &mut d);
        assert!(d.iter().all(|v| !v));
    }
}
