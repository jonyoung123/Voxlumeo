//! Cuts the continuous 16 kHz stream into overlapping speech windows for the
//! transcription worker, using the capture VAD as a routing signal.
//!
//! - A *final* window is cut when speech pauses (or reaches the maximum
//!   length, overlapping the next window by one second).
//! - A *partial* window (the utterance so far) is offered every
//!   `PARTIAL_EVERY` while speech continues, for a responsive transcript.
//!
//! Memory is bounded: only the current utterance plus a short pre-roll is
//! kept, never more than `MAX_BUFFER` samples.

use std::collections::VecDeque;

pub const RATE: u64 = 16_000;
const PRE_ROLL: u64 = RATE * 3 / 10; // 0.3 s before speech onset
const END_SILENCE: u64 = RATE * 7 / 10; // pause that ends an utterance
const TAIL: u64 = RATE / 5; // keep 0.2 s after the last speech
pub const MAX_WINDOW: u64 = RATE * 8;
const OVERLAP: u64 = RATE;
const MIN_SPEECH: u64 = RATE / 2;
/// How often the growing utterance is re-transcribed while someone speaks.
/// Transcription takes about 0.1 s per window (base.en on Apple Silicon), so
/// a fresh partial every 0.8 s keeps called references quick.
const PARTIAL_EVERY: u64 = RATE * 4 / 5;
const MAX_BUFFER: usize = (RATE as usize) * 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowKind {
    Partial,
    Final,
}

#[derive(Debug, Clone)]
pub struct Window {
    pub kind: WindowKind,
    /// Absolute sample index of `samples[0]` since the session began.
    pub start: u64,
    pub samples: Vec<f32>,
}

impl Window {
    pub fn end(&self) -> u64 {
        self.start + self.samples.len() as u64
    }
}

pub struct Windower {
    buffer: VecDeque<f32>,
    buffer_start: u64,
    utterance: Option<u64>,
    last_speech_end: u64,
    last_partial: u64,
    speaking: bool,
}

impl Default for Windower {
    fn default() -> Self {
        Self::new()
    }
}

impl Windower {
    pub fn new() -> Self {
        Self {
            buffer: VecDeque::with_capacity(MAX_BUFFER),
            buffer_start: 0,
            utterance: None,
            last_speech_end: 0,
            last_partial: 0,
            speaking: false,
        }
    }

    fn end(&self) -> u64 {
        self.buffer_start + self.buffer.len() as u64
    }

    fn slice(&self, from: u64, to: u64) -> Vec<f32> {
        let from = from.max(self.buffer_start);
        let to = to.min(self.end());
        if to <= from {
            return Vec::new();
        }
        let a = (from - self.buffer_start) as usize;
        let b = (to - self.buffer_start) as usize;
        self.buffer.range(a..b).copied().collect()
    }

    fn trim(&mut self) {
        let keep_from = match self.utterance {
            Some(u) => u,
            None => self.end().saturating_sub(PRE_ROLL),
        };
        let max_drop = self.buffer.len().saturating_sub(MAX_BUFFER) as u64;
        let drop = keep_from.saturating_sub(self.buffer_start).max(max_drop);
        let drop = (drop as usize).min(self.buffer.len());
        self.buffer.drain(..drop);
        self.buffer_start += drop as u64;
        if let Some(u) = self.utterance
            && u < self.buffer_start
        {
            self.utterance = Some(self.buffer_start);
        }
    }

    /// Feed one processed block. `vad` decisions refer to frames completed in
    /// this block; an empty slice keeps the previous decision.
    pub fn push(&mut self, start: u64, samples: &[f32], vad: &[bool], out: &mut Vec<Window>) {
        if start != self.end() {
            // A gap (pause/resume or device switch): close what we had.
            self.flush(out);
            self.buffer.clear();
            self.buffer_start = start;
            self.utterance = None;
        }
        self.buffer.extend(samples.iter().copied());
        if !vad.is_empty() {
            self.speaking = vad.iter().any(|v| *v);
        }
        let end = self.end();
        if self.speaking {
            if self.utterance.is_none() {
                self.utterance = Some(start.saturating_sub(PRE_ROLL).max(self.buffer_start));
                self.last_partial = start;
            }
            self.last_speech_end = end;
        }
        if let Some(u) = self.utterance {
            if !self.speaking && end.saturating_sub(self.last_speech_end) >= END_SILENCE {
                let stop = (self.last_speech_end + TAIL).min(end);
                if self.last_speech_end.saturating_sub(u) >= MIN_SPEECH {
                    out.push(Window {
                        kind: WindowKind::Final,
                        start: u,
                        samples: self.slice(u, stop),
                    });
                }
                self.utterance = None;
            } else if end - u >= MAX_WINDOW {
                let stop = u + MAX_WINDOW;
                out.push(Window {
                    kind: WindowKind::Final,
                    start: u,
                    samples: self.slice(u, stop),
                });
                self.utterance = Some(stop - OVERLAP);
                self.last_partial = stop;
            } else if end - self.last_partial >= PARTIAL_EVERY && end - u >= PARTIAL_EVERY {
                out.push(Window {
                    kind: WindowKind::Partial,
                    start: u,
                    samples: self.slice(u, end),
                });
                self.last_partial = end;
            }
        }
        self.trim();
    }

    /// Emit the current utterance (if long enough) as a final window.
    pub fn flush(&mut self, out: &mut Vec<Window>) {
        if let Some(u) = self.utterance.take() {
            let stop = (self.last_speech_end + TAIL).min(self.end());
            if self.last_speech_end.saturating_sub(u) >= MIN_SPEECH && stop > u {
                out.push(Window {
                    kind: WindowKind::Final,
                    start: u,
                    samples: self.slice(u, stop),
                });
            }
        }
    }

    pub fn buffered(&self) -> usize {
        self.buffer.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BLOCK: usize = 480;

    /// Feed `seconds` of audio with a fixed VAD decision.
    fn feed(w: &mut Windower, at: &mut u64, seconds: f32, speech: bool, out: &mut Vec<Window>) {
        let blocks = (seconds * RATE as f32 / BLOCK as f32) as usize;
        let samples = vec![0.1f32; BLOCK];
        for _ in 0..blocks {
            w.push(*at, &samples, &[speech], out);
            *at += BLOCK as u64;
        }
    }

    #[test]
    fn cuts_a_final_window_when_speech_pauses() {
        let mut w = Windower::new();
        let mut at = 0;
        let mut out = Vec::new();
        feed(&mut w, &mut at, 1.0, false, &mut out);
        feed(&mut w, &mut at, 2.0, true, &mut out);
        feed(&mut w, &mut at, 1.0, false, &mut out);
        let finals: Vec<_> = out.iter().filter(|w| w.kind == WindowKind::Final).collect();
        assert_eq!(finals.len(), 1);
        let f = finals[0];
        // Includes pre-roll and a short tail, not the whole trailing silence.
        assert!(f.start < RATE && f.start >= RATE - PRE_ROLL - BLOCK as u64);
        let secs = f.samples.len() as f32 / RATE as f32;
        assert!((2.2..2.8).contains(&secs), "{secs}");
        // Partials were offered while speaking.
        assert!(out.iter().any(|w| w.kind == WindowKind::Partial));
    }

    #[test]
    fn long_speech_is_split_into_overlapping_windows() {
        let mut w = Windower::new();
        let mut at = 0;
        let mut out = Vec::new();
        feed(&mut w, &mut at, 20.0, true, &mut out);
        let finals: Vec<_> = out.iter().filter(|w| w.kind == WindowKind::Final).collect();
        assert!(finals.len() >= 2);
        assert!(finals.iter().all(|f| f.samples.len() as u64 <= MAX_WINDOW));
        // Consecutive windows overlap by about a second.
        assert!(finals[1].start < finals[0].end());
        assert!(finals[0].end() - finals[1].start >= OVERLAP - BLOCK as u64);
    }

    #[test]
    fn ignores_blips_and_keeps_memory_bounded() {
        let mut w = Windower::new();
        let mut at = 0;
        let mut out = Vec::new();
        feed(&mut w, &mut at, 0.1, true, &mut out);
        feed(&mut w, &mut at, 30.0, false, &mut out);
        assert!(out.iter().all(|w| w.kind != WindowKind::Final));
        assert!(w.buffered() <= PRE_ROLL as usize + BLOCK);
        feed(&mut w, &mut at, 60.0, true, &mut out);
        assert!(w.buffered() <= MAX_BUFFER);
    }

    #[test]
    fn a_gap_closes_the_current_utterance() {
        let mut w = Windower::new();
        let mut at = 0;
        let mut out = Vec::new();
        feed(&mut w, &mut at, 2.0, true, &mut out);
        at += RATE * 5; // pause/resume
        feed(&mut w, &mut at, 0.1, false, &mut out);
        assert_eq!(
            out.iter().filter(|w| w.kind == WindowKind::Final).count(),
            1
        );
    }
}
