# ADR-0008: Sound classification and routing

**Status:** Accepted (Phase 7, 2026-12-17)

## Context

AGENTS.md §6 asks for multi-label classification (silence, speech, music, singing/mixed) used as a **routing signal with hysteresis, not an absolute decision**, with YAMNet or a similar local model evaluated and measured, and a fallback to manual focus or conservative routing. The user chose both options: a simple local estimate as the default, labelled as an estimate, plus YAMNet as an optional download whose licence must be verified and whose performance must be measured.

## Decision

### Two classifiers, one interface (`src-tauri/src/recognition/classifier/`)

- **The classifiers** (`SoundModel`) both see non-overlapping 0.975 s windows at 16 kHz (YAMNet's patch length):
  - **Built-in estimate** (`estimate.rs`, always available): signal features per 32 ms frame (energy, spectral flatness from a small in-crate FFT, autocorrelation pitch). From these it derives, per window:
    - energy modulation (syllables and pauses)
    - held-pitch run length (sung notes)
    - beat regularity (the energy envelope repeating at lag L *and* 2L)
    - flatness (noise)
  - **YAMNet** (`yamnet.rs`, optional): Google's AudioSet classifier, an unmodified tf2onnx export (Apache-2.0), run by `tract-onnx`, a pure-Rust ONNX runtime, so there is no native library to bundle. Scores are taken from fixed groups of classes:
    - speech = max(Speech, Child speech, Conversation, Narration)
    - singing = max(Singing … Humming, classes 24–32)
    - music = Music (132)
    - silence = Silence (494) or a low level
- **`Classifier`** smooths scores (EMA, α = 0.6) and applies **hysteresis**: a new label must win two windows in a row.
- **Labels:** silence, speech, music, singing ("singing or music"), mixed (speech over music), uncertain.
- **Choice of classifier:** YAMNet is used when installed (installing it is the opt-in). A load failure falls back to the estimate with a visible message. The choice is made at session start.
- **Download:** YAMNet goes through the existing model manager:
  - a pinned Hugging Face revision URL
  - known size (16,093,355 bytes) and SHA-256
  - allowlisted hosts, progress, cancel and remove

### Routing (never exclusive)

- **Transcription always continues.**
  - During *instrumental music* (label Music and smoothed speech score < 0.25), partial windows are skipped and final windows are marked low priority. If transcription falls behind, low-priority windows are dropped first.
  - Speech, singing, mixed and uncertain audio are unaffected. Music can carry words, and a hymn can quote Scripture.
- **Automatic identification** (`routing.rs`, `AutoIdentify`) is a separate consent, `autoIdentify`, that only works together with `musicFingerprint` and an installed SongRec. Music must also be in the recognition focus.
  - **Trigger:** music-like sound (music or singing) for 8 s, then a fingerprint of the last 10 s. That clip comes from a bounded in-memory buffer in the sink, which is never written to disk except as SongRec's temporary file.
  - **Rate limits:**
    - one request at a time
    - after a match, a 2-minute hold, released when the music stops for 6 s (a new song may follow)
    - after a miss or an error, exponential backoff of 30 s → 5 min
    - at most 20 requests per rolling hour
  - **Late results:** results from a stopped session are ignored.
  - **Where a match goes:**
    - If its title is in the local library, it becomes a `recording` suggestion card, through the normal approval rules.
    - Otherwise it is shown as "Recording identified (online)", with a "Get its lyrics" link. The link searches LRCLIB for the identified title and artist and opens the best match in Music (once online lyrics lookup is on); the operator still confirms rights before adding and previewing.
  - Identification never changes the program.
- **Manual focus remains the fallback.** Focus (Music, Scripture, Books) still decides which matchers run, whatever the classifier says.

### Status

`RecognitionStatus` gains:
- `classifier` and `classifierMessage`
- `sound` (label, confidence, classifier kind), updated about once a second but emitted only when the label changes
- `autoIdentify`: whether it is enabled, its state (waiting, identifying or resting), the last recording heard and any error message

All of it is session-only and cleared on Stop.

## Measurements (development Mac, arm64; see implementation plan for the long session)

Label counts per 0.975 s window, after smoothing and hysteresis. Clips:

- **Speech:** two text-to-speech sermon clips, 49 s.
- **Music:** nine GarageBand Apple Loops (piano, synth, beats), 119 s. These were used locally for measurement only and are not shipped.
- **Singing:** macOS singing voices on hymn text, 32 s.
- **Speech over music:** the speech with the loops 10 dB below it.

| Material | Built-in estimate | YAMNet |
| --- | --- | --- |
| Speech | 50/50 speech | 50/50 speech |
| Instrumental loops | 105/121 music-like, 16 speech | 121/121 music |
| Sung (synthetic voices) | 31/32 singing | 6 singing, 17 speech, 9 unclear |
| Speech over music | 26 speech, 9 mixed, 15 music | 20 speech, 4 mixed, 12 music, 14 unclear |
| Cost per window | about 0.6–1.9 ms | about 0.8–2.2 ms (model load 75 ms) |

Conclusions:
- Both classifiers are reliable on clean speech.
- YAMNet is clearly better on instrumental music.
- The estimate is better on *synthetic* sung voices. YAMNet hears those as speech, which is plausible, but real choirs were not available to test.
- Speech over a quiet music bed is ambiguous for both. That is why routing uses the speech score and never stops transcription.

**Not yet measured:** real congregational singing, choirs, live bands and real room recordings.

## Consequences

- Classification costs about 0.1–0.2% of one core and adds no native dependency.
- `tract-onnx` adds compile time and binary size. Its share was not measured separately; the whole release binary is 53.8 MB, with Bible and book data embedded. It is kept because it avoids shipping a native onnxruntime.
- The labels are approximate and say so. The operator still decides everything that reaches the audience.
