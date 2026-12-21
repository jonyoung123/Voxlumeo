# ADR-0005 — Native audio capture session

**Status:** accepted (Phase 4, 2026-12-17)

## Context

AGENTS.md §6 requires a single microphone capture stream, owned natively, that keeps running while the operator moves between screens. The stream must start only when the operator asks. It must survive pause, device changes and unplugging, release the hardware on Stop, and never persist audio.

`cpal::Stream` is not `Send` on every platform, so it cannot live in Tauri managed state.

## Decision

### 1. Threads and ownership

| Thread | Owns | Does |
| --- | --- | --- |
| `vx-audio` (owner) | the `cpal::Stream` and the `Processor` handle | Receives `Start/Pause/Resume/Stop/Switch/Shutdown` commands over an mpsc channel and replies through a `SyncSender`. Callers wait at most 15 s. |
| CPAL real-time callback | an `rtrb` SPSC producer (2 s capacity) | Converts any sample format to f32 and mixes to mono. It does not allocate, takes no locks and does not block. On overflow it drops samples and counts them. |
| `vx-audio-process` | the consumer, resampler, ring, VAD and sink | Resamples to 16 kHz (windowed-sinc low-pass then linear interpolation) and applies gain. It writes a 30 s `PcmRing` with absolute sample indexes, runs the energy VAD and emits levels at about 15 Hz. It warns after 4 s of digital silence and forwards PCM with VAD flags to the recognition `AudioSink`. |

`AudioService` is a cheap, cloneable handle (a command sender plus `Arc<Shared>`). The Tauri commands call it through `spawn_blocking`.

Field order in `Capture { _processor, stream }` makes the processing thread stop and join before the stream is dropped.

### 2. Session lifecycle

The states are `idle → starting → listening ⇄ paused → stopping → idle`, plus a recoverable `interrupted` state.

- A second Start returns the running session; it never opens a second stream.
- Switching device releases the old stream before opening the new one, and keeps the session ID.
- A stream error first checks a generation counter, so errors from a stream that has already been replaced are ignored. It then moves to `interrupted` with `device_lost` or `stream_interrupted`. The operator can choose Resume (which reopens the device) or another input.
- Stop drops the stream, then clears the ring, the clock and the sink, and returns to `idle`. Late level events carry the old session ID and the UI drops them.
- The clock counts active (listening) time only.
- On app exit, `RunEvent::Exit` shuts audio down before the broadcast server.

### 3. Permissions

- **macOS:** `AVCaptureDevice.authorizationStatusForMediaType(AVMediaTypeAudio)` is reported in the snapshot.
- **First Start:** opening the stream triggers the system prompt.
- **Denied:** returns `permission_denied`. The UI explains where to change it.
- **Info.plist:** carries `NSMicrophoneUsageDescription`.

### 4. Frontend mirror

- `audioStore` is a module-level store mounted by `useAudioSync` in `AppProviders`, which never remounts. Native status and level events update it.
- Levels live in a separate `levelStore`, so the 15 Hz meter does not re-render the shell. The header timer subscribes to whole seconds only.
- Commands always return the authoritative snapshot. After any error the store re-reads `get_audio_status`.
- The chosen input ID and gain are display preferences in local storage. Nothing else about the session is stored.

### 5. What is not done here

- **Classification (speech/music/singing):** Phase 7.
- **Transcription and matching:** Phase 5, through the `AudioSink`.
- **Measurement:** the VAD is a simple energy detector used for level and voice cues only, until measured against real rooms.

## Consequences

- One stream, one owner, and bounded memory: 2 s queue plus 30 s ring (about 1.9 MB at 16 kHz mono f32).
- Device hot-plug is handled by stream errors and Resume or Switch. There is no automatic re-routing to a different device without the operator's say-so.
- The browser preview has no audio engine. It says so and never simulates input.
