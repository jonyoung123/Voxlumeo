//! Bounded 16 kHz mono PCM history with absolute sample positions, so later
//! stages can ask for "samples N..M" using monotonic timestamps. Older audio
//! is dropped as new audio arrives; it is never written to disk.

use std::collections::VecDeque;

pub struct PcmRing {
    capacity: usize,
    data: VecDeque<f32>,
    /// Absolute index (since session start) of `data[0]`.
    start: u64,
}

impl PcmRing {
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity,
            data: VecDeque::with_capacity(capacity),
            start: 0,
        }
    }

    pub fn push(&mut self, samples: &[f32]) {
        for &s in samples {
            if self.data.len() == self.capacity {
                self.data.pop_front();
                self.start += 1;
            }
            self.data.push_back(s);
        }
    }

    /// Absolute index one past the newest sample.
    pub fn end(&self) -> u64 {
        self.start + self.data.len() as u64
    }

    pub fn start(&self) -> u64 {
        self.start
    }

    /// Copy of `[from, to)`, clipped to what is still held; None if nothing is.
    pub fn slice(&self, from: u64, to: u64) -> Option<Vec<f32>> {
        let from = from.max(self.start);
        let to = to.min(self.end());
        if from >= to {
            return None;
        }
        let a = (from - self.start) as usize;
        let b = (to - self.start) as usize;
        Some(self.data.range(a..b).copied().collect())
    }

    /// Forget everything (Stop): the next session starts at index 0.
    pub fn clear(&mut self) {
        self.data.clear();
        self.start = 0;
    }

    pub fn len(&self) -> usize {
        self.data.len()
    }

    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_only_the_newest_samples_with_absolute_positions() {
        let mut ring = PcmRing::new(5);
        ring.push(&[1.0, 2.0, 3.0]);
        assert_eq!(ring.slice(0, 3), Some(vec![1.0, 2.0, 3.0]));
        ring.push(&[4.0, 5.0, 6.0, 7.0]);
        assert_eq!(ring.len(), 5);
        assert_eq!((ring.start(), ring.end()), (2, 7));
        assert_eq!(ring.slice(0, 4), Some(vec![3.0, 4.0]));
        assert_eq!(ring.slice(5, 100), Some(vec![6.0, 7.0]));
        assert_eq!(ring.slice(7, 9), None);
        ring.clear();
        assert_eq!((ring.start(), ring.end(), ring.len()), (0, 0, 0));
    }
}
