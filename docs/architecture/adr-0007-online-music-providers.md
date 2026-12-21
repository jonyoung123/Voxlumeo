# ADR-0007: Online music providers and lyric follow mode

**Status:** Accepted (Phase 6, 2026-12-17)

## Context

AGENTS.md §7 asks for replaceable song recognition and lyrics providers: SongRec as an experimental recording fingerprint adapter, and LRCLIB for lyrics. Both are free third-party services with their own terms. Neither may be used without the operator's explicit, separate consent. Recorded-music fingerprinting is not live-singing recognition, and timed lyrics must never be faked.

## Decision

### Consent

- Two independent switches, both **off by default**:
  - `lyricsOnline`: lets Voxlumeo send the title and artist the operator types to LRCLIB.
  - `musicFingerprint`: lets the operator ask SongRec to identify a recording.
- Stored in `app_config_dir/providers.json`, the only thing Phase 6 persists. No results, queries or audio are stored.
- Every provider command re-checks consent natively and fails with `Forbidden` without it. Turning lyrics off also clears the in-memory lyrics cache.
- The switches are in Music (next to each feature) and in Settings › Recognition, and share one store.

### LRCLIB (`src-tauri/src/providers/lrclib.rs`)

- Only the documented endpoints, verified against https://lrclib.net/docs.md: `GET /api/search` (track_name, artist_name) and `GET /api/get/{id}`.
- **User-Agent:** a generic `Voxlumeo v<version> (local-first desktop app; lyrics lookup)`, with no user details.
- **Connection rules:**
  - redirects disabled
  - 8 s connect and 15 s total timeouts
  - a 4 MB body cap
- **Rate limits:**
  - requests are serialised with at least 350 ms between them (the docs ask for 200–500 ms)
  - `Retry-After` on 429/503 blocks further requests until it passes
- **Results:** structured as `synced`, `plain`, `instrumental` or `unavailable`.
- **Cache:** at most 64 records, in memory for the session only (no persistent lyrics cache, per AGENTS.md §6).
- **Library imports:** lyrics are imported into the local library only after the operator ticks "I have the right to use and display these lyrics" (`rightsConfirmed`). The import goes through the existing LRC/TXT importer, so the operator previews it like any other song. LRCLIB's docs give no lyrics licence; being reachable online does not grant projection rights.

### SongRec (`src-tauri/src/providers/songrec.rs`)

- **Not bundled or installed by Voxlumeo.** It is GPL-3.0, an unofficial Shazam client, and only experimental on macOS (Homebrew).
  - Detection checks fixed paths only: `/opt/homebrew/bin`, `/usr/local/bin`, `/usr/bin`, `~/.cargo/bin`. Nothing comes from `PATH` or user input, and no shell is used.
- **Identifying is a single operator action** and requires an active listening session.
  1. Take the last 10 s from the shared ring buffer. Never a second microphone.
  2. Write it as a mode-0600 16 kHz mono WAV in the app cache.
  3. Run `songrec audio-file-to-recognized-song <file>` with a 45 s timeout and kill-on-drop.
  4. Parse the JSON defensively.
  5. Delete the file. A startup sweep removes any orphans.
  - There is a 15 s cooldown between requests, and nothing is ever automatic.
- **A match is shown to the operator.**
  - If its title matches a song in the local library, it is also proposed as a suggestion card with method `recording` and source `fingerprint`. The normal approval rules apply.
  - The provider's offset is shown but **not used for sync**: the clip's capture time and the tool's latency make it approximate.

### Lyric follow mode (frontend, `src/features/presentation/viewmodels/lyricFollow.ts`)

- **Only for live songs whose every block has an LRC start time** (`ContentBlock.startMs`, set natively only when the song's timed lines map one-to-one to blocks).
- **The operator starts it explicitly**, by pressing "Follow timing from this line" as that line starts. The timeline is anchored there with a monotonic clock (`performance.now()`), with a ±0.25 s nudge.
- **It moves the program with the normal `navigate_program` command**, so lock and stale-revision rules still apply.
- **It stops immediately** if:
  - a line is moved by hand
  - the content changes
  - navigation fails
- It never starts by itself, never picks a song and is not offered for untimed lyrics. It is meant for recordings, not live singing.
- Live-singing line following is deferred (Phase 7+ only if measured).

## Consequences

- Without network access, without consent or without SongRec, the local library, phrase matching and manual navigation keep working, and the UI says which provider is unavailable.
- Fingerprinting depends on an unofficial client and a third-party service that may change or block access. It is labelled experimental.
