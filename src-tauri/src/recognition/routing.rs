//! When to ask the (opt-in) recording identifier, from the stream of sound
//! classifications. Pure and clock-free (session milliseconds in, decisions
//! out) so the policy is testable.
//!
//! - Only after music-like sound has lasted [`MIN_MUSIC_MS`] (the clip is
//!   the last 10 s).
//! - One request at a time; at most [`HOURLY_CAP`] per rolling hour.
//! - After a match: checked again after [`MATCH_HOLD_MS`] while the music
//!   continues (worship sets run songs together), or as soon as the music
//!   stops for [`MUSIC_ENDED_MS`] and starts again (a new song may follow).
//! - When the operator marks the identified song as wrong ([`AutoIdentify::retry`]):
//!   try again as soon as there is [`MIN_MUSIC_MS`] of new music, so the
//!   clip is fresh audio rather than what produced the wrong answer.
//! - After no match or an error: exponential backoff from
//!   [`BASE_BACKOFF_MS`] up to [`MAX_BACKOFF_MS`]; reset by a match or by
//!   the music ending.

use std::collections::VecDeque;

use serde::Serialize;

use super::classifier::Classification;

pub const MIN_MUSIC_MS: u64 = 8_000;
pub const MUSIC_ENDED_MS: u64 = 6_000;
pub const MATCH_HOLD_MS: u64 = 60_000;
pub const BASE_BACKOFF_MS: u64 = 30_000;
pub const MAX_BACKOFF_MS: u64 = 120_000;
pub const HOURLY_CAP: usize = 40;
const HOUR_MS: u64 = 3_600_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Matched,
    NoMatch,
    Failed,
    /// Identified as a song the operator already marked as wrong.
    Rejected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "state")]
pub enum AutoState {
    /// Waiting for a stretch of music.
    Waiting,
    Identifying,
    /// Holding off (after a match, a miss, an error or the hourly cap).
    Resting {
        until_ms: u64,
    },
}

#[derive(Debug, Default)]
pub struct AutoIdentify {
    music_since: Option<u64>,
    quiet_since: Option<u64>,
    next_allowed_ms: u64,
    misses: u32,
    in_flight: bool,
    requests: VecDeque<u64>,
}

impl AutoIdentify {
    /// Feed one classification; `true` means "identify the last 10 s now".
    pub fn observe(&mut self, c: &Classification) -> bool {
        let now = c.at_ms;
        if c.label.is_music_like() {
            self.quiet_since = None;
            let since = *self.music_since.get_or_insert(now);
            if self.in_flight || now < self.next_allowed_ms || now - since < MIN_MUSIC_MS {
                return false;
            }
            while self.requests.front().is_some_and(|t| now - t >= HOUR_MS) {
                self.requests.pop_front();
            }
            if self.requests.len() >= HOURLY_CAP {
                self.next_allowed_ms = self.requests[0] + HOUR_MS;
                return false;
            }
            self.in_flight = true;
            self.requests.push_back(now);
            true
        } else {
            let quiet = *self.quiet_since.get_or_insert(now);
            if now - quiet >= MUSIC_ENDED_MS && self.music_since.is_some() {
                // The music ended: the next stretch may be a new song.
                self.music_since = None;
                self.misses = 0;
                self.next_allowed_ms = self.next_allowed_ms.min(now);
            }
            false
        }
    }

    pub fn finished(&mut self, outcome: Outcome, now_ms: u64) {
        self.in_flight = false;
        match outcome {
            Outcome::Matched => {
                self.misses = 0;
                self.next_allowed_ms = now_ms + MATCH_HOLD_MS;
            }
            Outcome::Rejected => self.fresh_start(now_ms),
            Outcome::NoMatch | Outcome::Failed => {
                let backoff = BASE_BACKOFF_MS.saturating_mul(1 << self.misses.min(8));
                self.misses += 1;
                self.next_allowed_ms = now_ms + backoff.min(MAX_BACKOFF_MS);
            }
        }
    }

    /// The operator said the identified song is wrong: no waiting, but the
    /// next clip must be music heard from now on. (A request already in
    /// flight still finishes; its answer is checked against the rejected songs.)
    pub fn retry(&mut self, now_ms: u64) {
        self.fresh_start(now_ms);
    }

    fn fresh_start(&mut self, now_ms: u64) {
        self.misses = 0;
        self.next_allowed_ms = now_ms;
        self.music_since = Some(now_ms);
        self.quiet_since = None;
    }

    pub fn state(&self, now_ms: u64) -> AutoState {
        if self.in_flight {
            AutoState::Identifying
        } else if now_ms < self.next_allowed_ms {
            AutoState::Resting {
                until_ms: self.next_allowed_ms,
            }
        } else {
            AutoState::Waiting
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::classifier::{ClassifierKind, Scores, SoundLabel};
    use super::*;

    fn at(label: SoundLabel, at_ms: u64) -> Classification {
        Classification {
            label,
            confidence: 0.9,
            scores: Scores::default(),
            kind: ClassifierKind::Estimate,
            at_ms,
        }
    }

    /// Feed one label per second over `[from, to)`; returns the request times.
    fn feed(
        a: &mut AutoIdentify,
        label: SoundLabel,
        from: u64,
        to: u64,
        outcome: Outcome,
    ) -> Vec<u64> {
        let mut asked = Vec::new();
        for t in (from..to).step_by(1_000) {
            if a.observe(&at(label, t)) {
                asked.push(t);
                a.finished(outcome, t + 3_000);
            }
        }
        asked
    }

    #[test]
    fn waits_for_sustained_music_and_never_fires_on_speech() {
        let mut a = AutoIdentify::default();
        assert!(feed(&mut a, SoundLabel::Speech, 0, 600_000, Outcome::Matched).is_empty());
        assert!(
            feed(
                &mut a,
                SoundLabel::Mixed,
                600_000,
                700_000,
                Outcome::Matched
            )
            .is_empty()
        );
        let asked = feed(
            &mut a,
            SoundLabel::Music,
            700_000,
            709_000,
            Outcome::Matched,
        );
        assert_eq!(asked, vec![708_000]);
    }

    #[test]
    fn holds_after_a_match_but_allows_a_new_song_after_a_break() {
        let mut a = AutoIdentify::default();
        let asked = feed(&mut a, SoundLabel::Music, 0, 100_000, Outcome::Matched);
        // Checked again after MATCH_HOLD_MS while the same music continues.
        assert_eq!(asked, vec![8_000, 71_000]); // answered at 11 s, + 60 s
        assert!(matches!(a.state(50_000), AutoState::Resting { .. }));
        feed(
            &mut a,
            SoundLabel::Speech,
            100_000,
            110_000,
            Outcome::Matched,
        );
        let asked = feed(
            &mut a,
            SoundLabel::Singing,
            110_000,
            130_000,
            Outcome::Matched,
        );
        assert_eq!(asked, vec![118_000]);
    }

    #[test]
    fn backs_off_exponentially_on_misses_and_caps_requests_per_hour() {
        let mut a = AutoIdentify::default();
        let asked = feed(&mut a, SoundLabel::Music, 0, 400_000, Outcome::NoMatch);
        let gaps: Vec<u64> = asked.windows(2).map(|w| w[1] - w[0]).collect();
        assert_eq!(&gaps[..3], &[33_000, 63_000, 123_000]);
        assert!(gaps.iter().all(|g| *g <= MAX_BACKOFF_MS + 3_000));

        // Even with immediate matches and constant song changes, the hourly
        // cap holds.
        let mut b = AutoIdentify::default();
        let mut asked = 0;
        for minute in 0..60u64 {
            let base = minute * 60_000;
            asked += feed(
                &mut b,
                SoundLabel::Music,
                base,
                base + 50_000,
                Outcome::NoMatch,
            )
            .len();
            feed(
                &mut b,
                SoundLabel::Silence,
                base + 50_000,
                base + 60_000,
                Outcome::NoMatch,
            );
        }
        assert!(asked <= HOURLY_CAP, "{asked}");
    }

    #[test]
    fn a_wrong_song_is_retried_from_fresh_music_without_waiting() {
        let mut a = AutoIdentify::default();
        let asked = feed(&mut a, SoundLabel::Music, 0, 20_000, Outcome::Matched);
        assert_eq!(asked, vec![8_000]);
        // The operator marks it wrong at 20 s: the next request uses 8 s of new music.
        a.retry(20_000);
        assert_eq!(a.state(20_000), AutoState::Waiting);
        let asked = feed(&mut a, SoundLabel::Music, 20_000, 40_000, Outcome::Rejected);
        // Identified as the rejected song again: retried after another 8 s of new music.
        assert_eq!(asked, vec![28_000, 39_000]); // answered at 31 s, + 8 s of new music
    }

    #[test]
    fn one_request_at_a_time() {
        let mut a = AutoIdentify::default();
        let mut n = 0;
        for t in (0..60_000).step_by(1_000) {
            if a.observe(&at(SoundLabel::Music, t)) {
                n += 1; // never finished
            }
        }
        assert_eq!(n, 1);
        assert_eq!(a.state(60_000), AutoState::Identifying);
    }
}
