//! Optional YAMNet sound classifier (Google, AudioSet ontology, 521 classes;
//! Apache-2.0), as an unmodified tf2onnx export. The mel front end is in the
//! graph, so the input is the raw 16 kHz waveform. Run with tract, a pure
//! Rust ONNX runtime: no native library to bundle.

use std::path::Path;

use tract_onnx::prelude::*;

use super::{ClassifierKind, Scores, SoundModel, WINDOW_SAMPLES, rms_db};

/// Class indices from `yamnet_class_map.csv` (AudioSet ontology).
const SPEECH: &[usize] = &[0, 1, 2, 3]; // Speech, Child speech, Conversation, Narration
const SINGING: std::ops::RangeInclusive<usize> = 24..=32; // Singing … Humming
const MUSIC: usize = 132;
const SILENCE: usize = 494;
const CLASSES: usize = 521;

type Plan = Arc<TypedRunnableModel>;

pub struct Yamnet {
    plan: Plan,
}

impl Yamnet {
    pub fn load(path: &Path) -> TractResult<Self> {
        let plan = tract_onnx::onnx()
            .model_for_path(path)?
            .with_input_fact(0, f32::fact([WINDOW_SAMPLES]).into())?
            .into_optimized()?
            .into_runnable()?;
        Ok(Self { plan })
    }

    /// Raw per-class scores (sigmoid outputs, 0–1) for one window.
    pub fn class_scores(&self, window: &[f32]) -> TractResult<Vec<f32>> {
        let input = Tensor::from_shape(&[WINDOW_SAMPLES], window)?;
        let out = self.plan.run(tvec!(input.into()))?;
        let scores = out[0].to_plain_array_view::<f32>()?;
        let row: Vec<f32> = scores.iter().take(CLASSES).copied().collect();
        if row.len() != CLASSES {
            return Err(TractError::msg("unexpected YAMNet output shape"));
        }
        Ok(row)
    }
}

pub fn map_scores(row: &[f32], level_db: f32) -> Scores {
    let max = |ids: &mut dyn Iterator<Item = usize>| ids.map(|i| row[i]).fold(0.0f32, f32::max);
    // YAMNet rarely scores "Silence" high on quiet room tone, so the level
    // counts too.
    let quiet = 1.0 - ((level_db + 60.0) / 15.0).clamp(0.0, 1.0);
    Scores {
        silence: row[SILENCE].max(quiet),
        speech: max(&mut SPEECH.iter().copied()),
        music: row[MUSIC],
        singing: max(&mut SINGING.clone()),
    }
}

impl SoundModel for Yamnet {
    fn kind(&self) -> ClassifierKind {
        ClassifierKind::Yamnet
    }

    fn scores(&mut self, window: &[f32]) -> Scores {
        match self.class_scores(window) {
            Ok(row) => map_scores(&row, rms_db(window)),
            // An inference error yields "uncertain" for this window only.
            Err(_) => Scores::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::estimate::tests::{music_like, singing_like, speech_like};
    use super::super::{SoundLabel, decide};
    use super::*;

    #[test]
    fn maps_class_groups() {
        let mut row = vec![0.0; CLASSES];
        row[2] = 0.8;
        row[25] = 0.3;
        row[MUSIC] = 0.6;
        let s = map_scores(&row, -20.0);
        assert_eq!((s.speech, s.singing, s.music), (0.8, 0.3, 0.6));
        assert_eq!(s.silence, 0.0);
        assert_eq!(map_scores(&row, -90.0).silence, 1.0);
    }

    /// Needs the downloaded model:
    /// `VX_YAMNET=/path/yamnet.onnx cargo test real_yamnet -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn real_yamnet() {
        let path = std::env::var("VX_YAMNET").expect("VX_YAMNET");
        let started = std::time::Instant::now();
        let mut model = Yamnet::load(Path::new(&path)).expect("load");
        println!("load {:?}", started.elapsed());
        for (name, audio) in [
            ("speech", speech_like(4.0)),
            ("singing", singing_like(4.0)),
            ("music", music_like(4.0)),
        ] {
            for w in audio.as_chunks::<WINDOW_SAMPLES>().0 {
                let t = std::time::Instant::now();
                let s = model.scores(w);
                println!("{name}: {:?} {s:?} in {:?}", decide(&s).0, t.elapsed());
            }
        }
        let silence = model.scores(&[0.0; WINDOW_SAMPLES]);
        assert_eq!(decide(&silence).0, SoundLabel::Silence);
    }
}
