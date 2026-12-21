# ADR-0006 — Local speech recognition and the suggestion queue

**Status:** accepted (Phase 5, 2026-12-17)

## Context

AGENTS.md §6–9 asks the shared session to:

- transcribe speech locally;
- match it against Scripture, authorised books and the hymn library;
- give the operator a bounded, deduplicated, session-only suggestion queue.

The operator, and nothing else, decides what goes live.

## Decision

### 1. Pipeline and ownership (all native, `src-tauri/src/recognition/`)

```text
AudioSink (processing thread)
  → Windower       VAD-gated windows: final at a 0.7 s pause or 8 s (1 s overlap),
                   partial every 1.5 s of ongoing speech; ≤ 10 s buffered
  → Transcriber    one `vx-whisper` thread, one reused WhisperContext/State
                   (Metal on macOS), greedy decoding, English, no context carry-over
  → Matcher        word windows (12 words, stride 6) over the text index:
                   spoken references, Scripture (edition = reading preference),
                   books, hymn lyrics; abstains below "good"
  → SuggestionQueue  bounded (24), dedupe (overlapping or adjacent verses = one
                   card), dismiss 10 min / snooze 3 min suppression,
                   pending TTL 3 min, previewed 10 min; queued/live kept
```

- **One owner per algorithm:** matching uses the Phase 2 Rust text index, with no TypeScript duplicate.
- **Frontend role:** the frontend renders the queue and forwards operator actions.

### 2. Generations, cancellation and bounds

- **Session lifecycle:** each audio session creates a sink (`SinkFactory`) and a new generation. Dropping the sink on Stop ends the recognition session.
- **Generation guard:** bumping the generation aborts the running whisper inference through the abort callback. It also clears queued work and makes late results drop on the generation check.
- **Queue:** up to 3 final windows wait. When full, the oldest is dropped and counted as `dropped`, which the UI shows as falling behind. Partials are "latest wins" and lower priority.
- **Retention:** transcript is the last 12 segments, at most 3 minutes. Candidates: at most 24. Suppressions: at most 128. All of it lives in memory only.

### 3. What a suggestion is

A suggestion is actual local text. It carries a `ContentRef` that Phase 3 resolves for preview and output, plus:

- **Evidence:** the matching excerpt with highlights, and what was heard (at most 240 characters).
- **Match method:** reference, exact, partial or approximate.
- **Quality band:** good or strong, as qualitative labels rather than probabilities.
- **Alternatives:** up to 3 other passages.

Weak or keyword-only overlap is never proposed.

### 4. Operator actions

Each action is an explicit operator action and moves the card's status forward:

| Action | Result | Card status |
| --- | --- | --- |
| Preview | Private preview | previewed |
| Queue | Presentation queue | queued |
| Go live | Program | live |

Dismiss and Snooze remove the card and suppress the item for a while. Shortcuts: Alt+P previews the top suggestion and Alt+D dismisses it. No shortcut sends a suggestion live.

### 5. Models

Models are downloaded only when the operator chooses to.

- **Catalogue:** `base.en` (148 MB, recommended) and `tiny.en` (78 MB) from the official whisper.cpp files on Hugging Face. Each has its published size and SHA-256.
- **Download safety:** HTTPS only, with redirects limited to `huggingface.co`/`hf.co` hosts. Free disk space is checked first, progress events are sent, and the download can be cancelled.
- **Storage:** downloads go to a `.part` file, are verified, then renamed. Partial files are cleaned on failure, on cancel and at launch.
- **Removal:** removing a model unloads it from the worker.

### 6. whisper-rs note

whisper-rs 0.16's `set_abort_callback_safe` reinterprets its boxed closure as the wrong type. Inference then aborted at random with `GenericError(-6)` (found in testing). Voxlumeo therefore uses the raw `set_abort_callback` plus user data, which points to a stack value that outlives `full`. whisper.cpp's own logging is routed to a no-op hook, so nothing, including transcript text, reaches the logs.

## Measured (development Mac, Apple Silicon, base.en, release build)

| Measurement | Result |
| --- | --- |
| 10 s clip | 356 ms on first use, 113 ms warm (real-time factor ≈ 0.01) |
| 39 s synthetic service clip, fed in real time with light noise | 80–87 ms per window; 0 dropped |
| Quote, hymn and book | each surfaced as a single strong card before the speaker finished, helped by partial matching |
| Closing announcement | produced nothing |

## Limitations

- **Test audio:** synthetic speech (`say`) is cleaner than a room. Real sermons, accents, music beds and choirs have not been measured yet (Phase 7 long-session work).
- **Paraphrases:** these match only when enough distinctive words survive. There is no semantic embedding search yet.
- **Language:** English only (`.en` models).
