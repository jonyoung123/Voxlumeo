# Implementation plan and status

Each phase is a reviewable vertical slice. It must compile, pass its checks and be documented before the next phase starts. Architecture decisions: [ADR-0001](adr-0001-architecture.md), [ADR-0002](adr-0002-design-system-and-preferences.md).

## Phase 0 — Foundation (verified 2026-12-16)

| Item | Result |
| --- | --- |
| Host | macOS (Darwin 25.6), Apple Silicon (arm64), Xcode CLT |
| Node / npm | v24.24.0 / 11.21.3 |
| Rust / Cargo / Clippy / rustfmt | 1.100.1 stable |
| Next.js | 16.5.2 (Turbopack), `output: 'export'`, `images.unoptimized` |
| Tauri | CLI 2.13.1, `tauri` crate 2.13.1, `@tauri-apps/api` 2.13 |
| React / Tailwind / Zod | 19.3.1 / 4.3.5 / 4.6.7 |
| Brand files | Guidelines PDF and asset pack in `docs/brand/`; palette verified |

Spikes still open; they are flagged as risks and scheduled into the phase that needs them:

- CPAL capture on this Mac (Phase 4)
- whisper.cpp model context reuse (Phase 5)
- SongRec headless/macOS feasibility and terms (Phase 6)
- Embedded loopback overlay in real OBS Studio (Phase 3; verify before recognition work)
- Dual-window behaviour (Phase 3)

## Phase 1 — Brand and shell ✅

Delivered:

- Semantic design tokens (light/dark/stage) with WCAG AA checked by tests. Lato and Noto Serif are bundled locally (OFL). Official logos are in `public/brand/`; the app icon is `src/app/icon.svg`.
- Reusable accessible components in `src/core/components`.
- Persistent `AppShell` in the `(workspace)` route group:
  - desktop sidebar, or a compact header with a 6-item bottom tab bar
  - skip link
  - always-visible mic, program and overlay status (text + icon)
  - Alt/⌥+1…6 navigation, suppressed while typing
- Live Workspace shell:
  - three regions on desktop; accessible tabs on narrow layouts
  - honest unavailable/empty states: Start and Go live are disabled, the meter shows no signal
  - global recognition focus (Auto or any combination) that survives navigation
  - first-run welcome card
- Settings:
  - Appearance (theme, Auto/Desktop/Compact layout, text size, motion), persisted and applied before first paint
  - Keyboard shortcuts
  - Privacy facts
  - About (runtime, version, platform via the `get_app_info` IPC command)
  - "Not available in this build yet" notices for later sections
- Music, Bible, Books and Presentation routes describe their planned capabilities without fake data.
- Native:
  - modular `commands/ errors/ models/`
  - user-safe `AppError`
  - production CSP
  - corrected `NSMicrophoneUsageDescription`

Checks run (2026-12-16):

| Check | Result |
| --- | --- |
| `npm run lint` | ✅ 0 problems |
| `npm run typecheck` | ✅ |
| `npm test` (Vitest) | ✅ 79 tests: token contrast, preferences, boot script, shortcuts, focus, navigation, shell/workspace/settings components |
| `npm run build` (static export) | ✅ 7 static routes |
| Playwright (Chromium, static export) | ✅ 11 tests: every route at 320/390/768/1024/1440 px with no horizontal overflow and no console errors; dark theme; pre-paint preferences; keyboard; focus persistence |
| `cargo fmt --check`, `cargo clippy --all-targets -D warnings`, `cargo test` | ✅ (3 tests). Clippy notes that `cpal`/`hound` are unused until Phase 4 |
| `npx tauri build --debug --no-bundle` | ✅ compiles with CSP and bundled export |
| Desktop window launch / IPC round-trip in the webview | ⏳ **not yet observed**; needs a manual `npm run tauri dev` check |

### Phase 1 polish — shell and Settings (2026-12-16)

Prompted by review feedback that the shell and Settings looked sparse, and by an overflow bug when Desktop layout was forced on a narrow window.

- **Bug fix:**
  - Page layouts now use container queries, not the layout preference.
  - Forcing Desktop below 48rem collapses the sidebar to an icon rail.
  - Playwright covers forced Desktop at 320, 520 and 900 px on every route.
- **Shell:**
  - The sidebar is grouped (Live / Library / Output) with Settings pinned at the bottom.
  - A session card shows mic, output and overlay status, using the same view model as the header.
  - The header shows a breadcrumb instead of repeating the page title.
- **Settings:** two-pane layout. The category list (live summaries and phase badges) sits beside one panel, or becomes list → detail in narrow containers. The selected category is in the URL hash, so it deep-links and Back works.
  - Appearance has theme preview cards, text-size cards and a sample preview.
  - Audio, Recognition and Presentation show their future controls **disabled**, with a "Coming in Phase N" badge and a notice saying they do nothing yet.
  - Content & storage reports real local-storage usage and offers a confirmed "Reset display preferences".
- **Checks:**
  - Lint and typecheck clean.
  - Vitest: 92 tests passed.
  - Playwright: 13 tests passed.
  - `cargo fmt`/`clippy`/`test` passed.

### Phase 1 addition — built-in Guide (2026-12-16)

- **What it is:** `/guide` (Alt + 7), step-by-step walkthroughs for:
  - getting started
  - running a live session
  - Bible, music and books
  - the OBS Browser Source overlay
  - projector output
  - shortcuts
  - privacy
- **Where it lives:**
  - Content is static data in `src/features/guide/models/guides.ts`.
  - Nothing is tracked: no "read" or "completed" state, in line with no history.
- **Honesty rule:**
  - Each step whose feature isn't built carries `availableInPhase` and shows "Coming in Phase N".
  - Each guide's badge (Available now / Partly available / Coming in Phase N) is derived from its steps.
  - **When a phase ships, remove its markers and re-check the guide wording against the real UI.**
  - Tests check that every guide link points to a real route and section.
- **How to get there:**
  - the sidebar (Settings and Guide are pinned at the bottom)
  - the help button in the compact header (the six-item tab bar is unchanged)
  - "How to use" on each workspace
  - the welcome card
- **Shared code:** `MasterDetail` and `useHashSelection` in `src/core` now power both Settings and the Guide.

## Phase 2 — Offline content ✅ (2026-12-16)

- **Bundled data** (`scripts/fetch-content.mjs` → `public/data/`, about 12.7 MB in total):
  - WEB, KJV and ASV Bibles from eBible.org (public domain). The script records the source URL, SHA-256 and retrieval date for each.
  - 9 public-domain hymns, transcribed by the project.
  - Two Project Gutenberg books: Chesterton's *Orthodoxy* and Thomas à Kempis's *The Imitation of Christ* (Benham translation).
- **Native text index and reference parser** (ADR-0003):
  - Scripture, lyric and passage search with match method, quality band and highlights.
  - Abstains on out-of-corpus quotes.
- **Bible** (`/bible`):
  - Edition, book and chapter selectors; previous/next across book boundaries.
  - Verse and range selection with Copy, Bookmark, Preview, Queue and Go live.
  - Search: references and phrases; desktop only, and the browser preview says so.
  - Reading settings and per-edition rights notices.
- **Music** (`/music`):
  - Library list with a title/author filter, and native lyric search.
  - Song reader in arrangement order.
  - TXT/LRC import with rights confirmation; remove imported songs.
  - Lines per screen (1–4); bookmarks.
- **Books** (`/books`):
  - Library list.
  - Passage search, across all books or within one.
  - Reader with chapter navigation and paragraph selection (up to 10).
  - TXT/EPUB import (DRM refused, PDF unsupported); remove imported books; bookmarks.
- **Settings › Content & storage:** shows the real editions, library counts and the disk used by imports.

## Phase 3 — Operator and presentation ✅ in code (2026-12-16); real OBS and projector checks pending

- **Native `ProgramState`** (ADR-0004):
  - revisions and per-launch epoch
  - lock, blank/restore, clear
  - per-output styles
  - stale-revision rejection
- **Content resolution** from references into blocks; text never comes from the webview.
- **OBS overlay:**
  - Axum on 127.0.0.1 with a token URL, SSE and a client limit.
  - Transparent renderer that clears on disconnect.
  - Saved port and token, with auto-start if it was enabled.
- **Projector window:** label `audience`, its own capability, starts blank, Esc leaves fullscreen.
- **Presentation page** (`/presentation`):
  - Preview and program monitors on checkerboard and camera backdrops.
  - Block lists and program controls.
  - Bounded in-memory queue.
  - Overlay setup with copy URL, port, any-port, new access key, client count and OBS steps.
  - Projector setup.
  - Style editor with a private draft and explicit Apply.
  - Keyboard reference.
- **Live Workspace:** the output region now uses the real preview and program monitors and controls.
- **Shell:** an operator toast confirms output actions; shortcuts are listed in the table in ADR-0004 §6.
- **Settings › Presentation** is functional. **Settings › Shortcuts** lists the real output shortcuts.
- **Guides:** Phase 2/3 markers removed and every step re-worded against the real UI.

### Verification (2026-12-16, development Mac)

| Check | Result |
| --- | --- |
| `npm run lint` | clean |
| `npm run typecheck` | clean |
| `npm test` (Vitest) | 17 files, 146 tests passed |
| `npm run test:e2e` (static build + Playwright Chromium) | 19 passed, including no overflow at 320–1440 px and forced-desktop 320/520/900 px |
| `npm run check:rust` (fmt, clippy `-D warnings`, tests) | 67 Rust tests passed; only the expected "unused dependency cpal/hound" manifest notes |
| `cargo build` (capabilities validated) | passed |
| Real OBS Studio Browser Source | **not yet tested** |
| Projector on a physical second display; Tauri multi-window smoke | **not yet tested** |
| Overlay update latency (target ≤ 250 ms) | **not measured** |

## Phase 4 — Native capture ✅ (2026-12-17)

- **Native session** (ADR-0005):
  - one CPAL stream on an owner thread, with a lock-free real-time callback
  - 16 kHz resampling, gain, a 30 s ring and an energy VAD
  - 15 Hz level events and silent-input warnings
  - device switching without ending the session; interrupted/resume on device loss
  - macOS permission status; stale-session guards
  - shutdown on exit
- **Frontend:**
  - a root-level `audioStore` mirror
  - **Live input:** device select, a real meter with level described in words, timer, Start, Pause, Resume and Stop, and issue notices
  - shell status and Session card: listening, paused, input lost, and so on
  - **Settings › Audio input:** device, gain, meter, permission and "Always manual"
  - Guide markers removed
- **Tests:**
  - Rust DSP, ring, VAD and service-state tests
  - an ignored `live_capture` hardware test
  - Vitest store and model tests, and updated workspace tests

### Verification (2026-12-17, development Mac, arm64)

| Check | Result |
| --- | --- |
| `npm run lint`, `npm run typecheck` | clean |
| `npm test` | 18 files, 154 tests passed |
| `npm run test:e2e` | 19 passed |
| `npm run check:rust` | 79 passed, 1 ignored; clippy clean except the "unused dependency hound" note (kept for Phase 6) |
| `cargo test live_capture -- --ignored` (real built-in mic, 48 kHz) | passed: about 2 s captured, about 14 level updates/s, Stop cleared the ring |
| Clicking Start in the packaged GUI (macOS permission prompt) | **not yet tested by hand** |
| Unplugging a USB interface mid-session | **not yet tested** (logic is covered by unit tests) |
| Intel Mac | **not tested** |

## Phase 5 — Local recognition ✅ (2026-12-17)

- **Native coordinator** (ADR-0006):
  - VAD-gated overlapping windows
  - a whisper.cpp worker on Metal that reuses one context
  - generation-guarded cancellation
  - a matcher over the Rust text index with spoken references, sliding word windows, abstention and alternatives
  - a bounded suggestion queue: dedupe, adjacency merge, dismiss/snooze suppression, expiry
- **Model manager:** base.en and tiny.en, with checksum, allowlisted hosts, progress, cancel, remove and disk check.
- **Frontend:**
  - recognition store and sync, which forwards focus and reading edition to native
  - suggestion cards with Preview, Queue, Go live, Snooze, Dismiss and alternatives
  - live transcript (in memory, `role=log`)
  - pause suggestions; engine status and falling-behind badges
  - Settings › Recognition with model download/progress/remove
  - speech-model usage in Content & storage
  - shortcuts: Alt+P previews the top suggestion, Alt+D dismisses it
- **Docs:** guide step rewritten; Phase 5 markers removed.

### Verification (2026-12-17, development Mac, arm64)

| Check | Result |
| --- | --- |
| `npm run lint`, `npm run typecheck` | clean |
| `npm test` | 19 files, 160 tests passed |
| `npm run test:e2e` | 19 passed |
| `npm run check:rust` | 104 passed, 4 ignored (hardware/network); clippy clean |
| `real_transcription` (base.en, 10 s `say` clip) | word-accurate; 356 ms on first use, 113 ms warm |
| `real_pipeline` (39 s clip with a quote, hymn, book, announcement; real-time feed with noise) | John 3:16, Amazing Grace and Orthodoxy each surfaced once as Strong; the announcement produced nothing; 80–87 ms per window; 0 dropped |
| `real_model_download` (tiny.en through the app's code from Hugging Face) | installed and SHA-256-verified in 27 s; cancel left no partial file; remove worked |
| Debug desktop binary launch | started and stayed up, about 120 MB RSS, idle CPU, no errors |
| `live_recognition` (speakers → built-in mic) | **not run**: the Mac's output was muted, and Claude did not unmute it |
| Real sermon or room recordings, accents, music beds | **not measured yet** (Phase 7) |

## Phase 6 — Online music and lyrics ✅ (2026-12-17)

- **Consent:** two independent opt-in switches (`lyricsOnline`, `musicFingerprint`), off by default, saved in `providers.json`, enforced natively (ADR-0007).
- **LRCLIB adapter:**
  - documented `search` and `get` endpoints only
  - generic User-Agent, no redirects, timeouts, a 4 MB cap
  - 350 ms request spacing, honours `Retry-After`
  - session-only cache of 64 records
  - synced/plain/instrumental/unavailable results
  - import into the library only with rights confirmation
- **SongRec adapter (experimental, not bundled):**
  - fixed-path detection
  - the last 10 s from the shared ring buffer, written to a 0600 temporary WAV and always deleted, with an orphan sweep at startup
  - 45 s timeout, 15 s cooldown, defensive JSON parsing
  - a local-library title match becomes a `recording` suggestion card
- **Timed songs:** `ContentBlock.startMs` from LRC timings (one-to-one blocks only).
- **Follow mode:** started explicitly by the operator from the current line, with a ±0.25 s nudge. It stops on manual moves or content changes. The provider offset is never used.
- **Frontend:**
  - Music › "Look up lyrics online" and "Identify a recording" panels
  - real switches in Settings › Recognition
  - follow controls in the program monitor
  - Guide markers for Phase 6 removed

### Verification (2026-12-17, development Mac, arm64)

| Check | Result |
| --- | --- |
| `npm run lint`, `npm run typecheck` | clean |
| `npm test` | 22 files, 170 tests passed |
| `npm run test:e2e` | 19 passed |
| `npm run check:rust` | 113 passed, 6 ignored (hardware/network); clippy and fmt clean |
| LRCLIB adapter against a local mock server (search, 404, 429 + Retry-After, spacing) | passed |
| `real_lrclib` (live lrclib.net, "Amazing Grace") | 20 results; first synced with 25 lines |
| SongRec with a real binary | **not run**: SongRec is not installed (by your choice); the adapter is tested with parsing fixtures and the not-installed path |
| Follow mode against a real recording | **not run** (output audio muted); covered by unit tests of the timeline and stop rules |

## Phase 7 — Unified intelligence ✅ (2026-12-17)

- **Sound classification** (ADR-0008):
  - a built-in estimate (energy modulation, held pitch, beat regularity, flatness), labelled as an estimate
  - optional YAMNet (Apache-2.0), downloaded on request with a pinned revision and SHA-256, run by pure-Rust tract-onnx
  - smoothing with two-window hysteresis
  - labels: silence, speech, music, singing, speech over music, unclear
- **Routing, never exclusive:**
  - during instrumental music, partial transcription is skipped and finals are dropped first when behind
  - speech is never skipped
  - manual focus still selects the matchers
- **Opt-in automatic identification**, a third consent that requires fingerprint consent and SongRec:
  - triggers after 8 s of music; one request at a time
  - 2-minute hold after a match, released when the music ends
  - 30 s → 5 min backoff after misses or errors, at most 20 per hour
  - late results ignored
- **Status and UI:**
  - "Sounds like …" under the meter
  - auto-identify badge and "Recording identified (online)" line in Suggestions
  - Settings › Recognition: sound classification group, YAMNet download and the auto-identify switch
- **Degraded states:** dropped windows, classifier load failure and identification errors are shown, never hidden.

### Verification (2026-12-17, development Mac, arm64)

| Check | Result |
| --- | --- |
| Classifier measurement (ADR-0008) | speech 50/50 (both); instrumental loops 105/121 music-like (estimate) and 121/121 (YAMNet); synthetic singing 31/32 (estimate); speech over music ambiguous for both |
| `real_yamnet_download` | 16 MB downloaded through the app's model manager, SHA-256-verified in 7.1 s, loaded and run, removed |
| `real_pipeline` with the classifier in the sink | unchanged: John 3:16, Amazing Grace and Orthodoxy Strong; announcement ignored; 64 ms per window; 0 dropped |
| Routing policy unit tests | sustained-music trigger, hold, new-song release, backoff 33/63/123 s, hourly cap, single flight |
| Sink integration tests | music → one 10 s request → library suggestion; no consent → nothing sent; Stop clears it |
| Long session | see below |

### Long session (60 minutes of audio, fed in real time, 2026-12-17)

**Setup:**
- whisper base.en on Metal, with the built-in classifier.
- **Programme**, repeated about 22 times: a 39 s spoken service with three quotations, 10 s of room tone, 119 s of instrumental loops, 32 s of sung hymns, 49 s of sermon over a music bed 10 dB down, and 10 s of room tone.
- A fake identifier that always answers "no match", so the backoff and cap get exercised.
- Two short release builds ran during the hour, so the CPU figures include some contention.

| Measure | Result |
| --- | --- |
| CPU (whole process, all threads) | 86 s in 3,600 s = 2.4% of one core |
| Memory (RSS) | 26 MB before the model loaded; 204–225 MB for the whole hour, no growth (206 MB at the end) |
| Transcription time per window | p50 73 ms, p95 130 ms (2,086 windows); backlog never above 0; 0 dropped |
| Suggestion timing | quotations were suggested about 4.5 s **before** they finished (partial windows) |
| Re-finding repeated quotations | new evidence in 47 of 69 cycle occurrences (68%). Misses were not root-caused: window boundaries fall differently each cycle |
| Bounds | queue at most 11 of 24; transcript at most 12 segments; cleared on Stop |
| Repeats | cards update rather than multiply while pending (John 3:16 and Amazing Grace: one card each for the hour). Unreviewed cards expire after 3 minutes and return on the next hearing (Orthodoxy: 12 over 22 cycles) |
| Precision issue found | the sung line "early in the morning our song shall rise to thee" also produced partial-quote Scripture cards (Job 1:5, Exodus 8:20–21, 9:14: "rise up early in the morning"). These are real matching words but not meant as quotations. The operator dismisses them, and they stay suppressed for 10 minutes |
| Sound labels (estimate; share of seconds with a fitting label) | singing 100%, speech 94%, instrumental 82%, room tone 72% (hysteresis lag at each change), speech over music 32% |
| Automatic identification | 20 requests: exactly the hourly cap, each a 10 s clip |
| Files written | none (model folder unchanged) |

## Phase 8 — Quality and release ✅ in code (2026-12-17); hardware checks pending

See [quality-audit.md](quality-audit.md).

- **Accessibility:** an axe scan (WCAG 2.x A/AA) of every route, light and dark, at 1280 px and 375 px.
  - Two issues fixed: a label-in-name mismatch, and the contrast of the stage reference line.
  - The reference line now has the full outline on the live overlay too.
- **Security:**
  - review of CSP, capabilities, native window checks, overlay server, imports, network, subprocess, consent and logging
  - `npm audit` 0; `cargo audit` 0
- **Rights:** licence scan of all 548 crates and the production npm tree; notices updated (MPL-2.0 crates; build-time-only LGPL/CC-BY tools).
- **Packaging:**
  - release `.app` (52 MB) and a plain DMG (23 MB); the styled DMG step needs Finder automation
  - unsigned
  - release smoke launch OK
- **Docs:** README (status, optional downloads, hardware checks), ADR-0007, ADR-0008, the quality audit, and the IPC contracts.

### Final verification (2026-12-17, development Mac, arm64, macOS 26.6.2)

| Check | Result |
| --- | --- |
| `npm run lint`, `npm run typecheck` | clean |
| `npm test` | 23 files, 173 tests passed |
| `npm run test:e2e` | 23 passed (including 4 axe audits) |
| `npm run check:rust` | fmt and clippy clean; 126 passed, 10 ignored (hardware, model, network) |
| Ignored checks run this phase | `real_pipeline`, `real_yamnet_download`, `measure_classifiers`, `long_session` (60 min), `real_lrclib` (Phase 6) |

## Phases 4–8 summary (report to the owner, 2026-12-17)

All of Phases 4–8 are built, and every automated check passes (see the table above). Several items still need real hardware or people before Voxlumeo is relied on in a service (see [Still to verify](#still-to-verify-needs-hardware-people-or-accounts)).

**What each phase added**

- **4 – Listening:** one microphone session for the whole app, with device choice, a level meter, pause/resume, and recovery if the input is unplugged.
- **5 – Local recognition:** speech is transcribed on the device, and ranked Scripture, hymn and book suggestions appear with their evidence. The speech model (base.en) downloads from Settings.
- **6 – Online music, off by default:**
  - lyrics lookup by title and artist (LRCLIB); lyrics go into the library only after the rights box is ticked
  - experimental recorded-music identification through SongRec, if it is installed
  - timed lyrics follow along only after the operator presses "Follow timing from this line"
- **7 – Sound classification:** labels what is heard as speech, music or singing, only to decide what to work on first. Speech is never skipped. A built-in estimate is the default; YAMNet (16 MB) is an optional download. Automatic song identification has its own switch and is capped at 20 requests an hour.
- **8 – Quality and release:**
  - **Accessibility:** two axe issues fixed: a tab name that didn't match its visible label, and low contrast on the verse reference. The contrast fix also applies to the live OBS overlay.
  - **Security and licences:** `npm audit` and `cargo audit` found nothing; the licence scan found nothing blocking.
  - **Packaging:** a 52 MB app and a 23 MB DMG, unsigned. The release app launched and stayed up.

**60-minute real-time test** (details in [Long session](#long-session-60-minutes-of-audio-fed-in-real-time-2026-12-17))

- **Resources:** 2.4% of one CPU core; 204–225 MB of memory, with no growth.
- **Speed:** transcription p50 73 ms, p95 130 ms per window. Quotations were suggested about 4.5 s before the speaker finished them.
- **Bounds and storage:** nothing dropped, all queues within limits, no files written.

**Known weaknesses**

- Repeated quotations were re-found in only 47 of 69 repeats. Not yet root-caused.
- The hymn line "early in the morning our song shall rise" also produced Scripture cards such as Job 1:5. The words really match but are not a quotation; the operator dismisses them.
- The built-in classifier often calls speech over a music bed "music" (right 32% of the time). Transcription continues, so suggestions are not hidden.

**Owner decisions still open:** project licence, trademark clearance, an Apple Developer account for signing, and the hardware tests in the next section. Decisions made without explicit approval are listed in the last section (notably 20–44).

## Additions after Phase 8 (2026-12-17)

### More bundled editions
BSB, BBE, Darby, YLT and Webster, all public domain (decision 45).

### Online Bible versions through API.Bible ([ADR-0009](adr-0009-online-bible-versions.md))
The owner approved this exception to "no API keys".

- **Native:**
  - `providers/api_bible.rs`: key in the OS keychain, version list, chapter fetch and `[n]` verse parsing, a 64-chapter session cache, the FUMS usage report and a request counter.
  - `commands/online_bible.rs`: six operator-only commands.
  - `resolve_content` and `take_live` accept `ab-…` editions through the shared `scripture_content` builder.
- **UI:**
  - **Settings › Content:** a consent switch, the key field (checked before saving), the versions the key can use, and the request count.
  - **Bible reader:**
    - online versions are listed as "(online)" and loaded a chapter at a time
    - the reader shows the copyright and a link to api.bible
    - search and recognition stay on the WEB
  - **Preview:** shows the publisher's copyright line.

### "Get its lyrics" for identified recordings
The link on "Recording identified (online)", and "Look up its lyrics" in Music, now do the lookup for the operator:
- they search LRCLIB with the identified title and artist
- they choose the clearly matching result (`pickBestTrack`: same title, matching artist, timed lyrics preferred; no guess when nothing fits) and open its lyrics
- if online lookup is off, the request waits until the operator turns it on
- adding still needs the rights checkbox; **"Add and preview"** imports the lyrics and opens them in the private preview, and Go live stays a separate step

### Verification (development Mac, arm64)

| Check | Result |
| --- | --- |
| `npm run lint`, `npm run typecheck` | clean |
| `npm test` | 25 files, 184 tests passed (new: online Bible models and Settings, `pickBestTrack`, automatic lookup and add-and-preview) |
| `npm run test:e2e` | 23 passed, including the axe audits |
| `npm run check:rust` | fmt and clippy clean; 131 passed, 10 ignored. New tests check all bundled editions, the API.Bible client against a local stand-in (key check, version list, chapter parse, cache, FUMS, 401/403/404), and edition-id validation |
| Desktop debug build | launched; ran 12 s with no errors; keychain not touched at startup |
| **Not verified** | API.Bible with a real key (none available): real responses, the FUMS endpoint, and access to NLT/AMP on the free plan. LRCLIB auto-pick was not tried against a live identified song. |

### Known weakness seen in use
Sung lines can produce weak Scripture cards. For example, "You are not doing good" suggested Mark 12:34, because the normaliser folds "thou art not" into "you are not". This is the precision issue from the long-session test. Not yet fixed.

## Additions after Phase 9 (2026-12-17)

### Paste lyrics, web search and CCLI SongSelect import
The owner asked whether AI could fetch lyrics that LRCLIB lacks. That was declined: Google's AI answers have no API, AI services refuse or invent lyrics, and invented lines must never reach an audience. The owner then chose **both** alternatives:
- **Paste lyrics:** Music › Add lyrics opens on **Paste**. Title, artist, a lyrics box and the usual rights confirmation. The text is imported natively as `pasted-lyrics.txt`, through the same plain-text parser as file imports.
- **Search the web:** shown when a library search or an LRCLIB lookup finds nothing, and in the paste form. `open_lyrics_page` opens the user's browser at a Google search for "title artist lyrics", then prefills the paste form. Voxlumeo reads nothing from the web. The UI says to check every line, because AI summaries and lyric sites can be wrong.
- **CCLI SongSelect import:** `.usr` files and SongSelect lyrics `.txt` exports (old and 2023 footers), as a file or pasted text. Sections, writers, ©, the CCLI song number and the licence number are read. The credit line is shown in the reader, on the song's first audience block, and as the operator notice. A repeated chorus with the same words is reused rather than duplicated. Formats follow OpenLP's documented importer; no code was copied. Text decoding: UTF-8 (BOM), UTF-16 (BOM or zero bytes), otherwise Windows-1252. Other control characters are rejected.
- **Guide:** the Music guide has two new steps ("Song not found? Search the web, then paste" and "Import from CCLI SongSelect").
- **Tests:** 7 Rust parser and decoding tests, 2 URL tests, an import-to-presentation credit test, and 4 frontend tests for the panel.
- **Not verified:** a real SongSelect download (no CCLI account here). The tests use original lyrics in the documented layouts.
- **LRCLIB coverage check:** the owner's example, "We Pray" by John Olasupo, is not on LRCLIB (no entries for that artist at all; 20 other "We Pray" songs). This led to the fix in decision 62.

## Live operator improvements (2026-12-18)

The owner reported that suggestions were slow: a called Bible passage was not suggested until the text itself was read. They asked for chapter-called references to appear quickly, verse and chapter tweaking in the Live Workspace, Next through to the end of the chapter, and editable preview text.

**Cause:**
- Partial transcripts arrive while someone speaks, but they were matched only once they had 8 words.
- "John chapter three" has three, so it waited for the end of the utterance: a 0.7 s pause or the 8 s window cap, plus transcription.
- Transcription itself is fast: p50 73 ms per window in the long-session test.

**Changes:**
- **Faster references:**
  - Every partial transcript, however short, is now checked for spoken references. The reference parser is cheap; full text search still waits for 8 words.
  - The previous sentence joins in when it is recent (within 3 s), so "Turn to John chapter three." followed by "Verse sixteen" still parses.
  - Partials come every 0.8 s instead of every 1.5 s.
- **Chapter → verse:** a pending chapter card ("John 3", verses 1–3) becomes the verse card when the verse is called, instead of a second card appearing. Cards the operator has acted on are never changed.
- **Reference editor** in the preview, for Scripture: Book, Chapter, first and last verse (typing the first verse keeps the span), "To end", and Show. Limits come from the bundled catalogue and the matching local edition; the native side checks again. Only the private preview changes.
- **Next through the chapter:** `navigate_program` continues past the live passage to the neighbouring verse of the same chapter, and stops at verse 1 and at the last verse ("That is the last verse of the chapter."). This applies to buttons and shortcuts alike, and to online versions too (a FUMS view is reported for each verse shown).
- **Collapsible boxes:** "Change passage" and "Edit wording" are collapsible sections (a shared `Disclosure` component with `aria-expanded`). Change passage starts open and Edit wording closed; the choice is kept in memory for the session and not saved.
- **Resizable columns:** in the wide three-column layout, draggable dividers between Live input | Suggestions | Preview & program (shared `ResizeHandle`: `role="separator"`, pointer drag, arrow keys with Shift for bigger steps, Home/End, double-click resets). Live input is 15–36 rem (default 20) and Preview & program 17–44 rem (default 23); Suggestions always keeps at least 18 rem, and side columns still shrink to their minimum on small windows. The tabbed narrow layout is unchanged.
- **Wrong song and faster re-checks (2026-12-19):**
  - "Wrong song" next to "Recording identified", and dismissing a card that came from a recording, forget that answer, remember it as wrong for the session (at most 8, cleared on Stop) and identify again from the next 8 s of music, instead of waiting the 2-minute hold.
  - While the same music continues it now checks again every 60 s (was 120 s), so a medley's next song is found; misses back off 30 s → 120 s (was up to 300 s); at most 40 requests an hour (was 20).
  - Local lyric matching from the transcript was already continuous: dismissing a wrong lyric card silences only that song for 10 minutes, and the next lines keep being matched.
- **Follow along (2026-12-19):** native follow mode (`presentation/follow.rs`), off until the operator turns it on under Program.
  - Each transcript window (partials every 0.8 s) is compared with the live item's blocks by matching word pairs in the last 12 words. It moves forward when the closing words of the current block are heard (so the next lines are up as they start) or when a later block clearly matches; back only on stronger evidence, and never straight back to the block it just left (8 s).
  - Scripture continues to the next verse of the chapter (local editions; online versions are not looked ahead, Next still works).
  - Any operator program change holds it off for 5 s, then it continues from wherever the operator left the output. It pauses while blank or locked and never takes other content live. Follow along and Follow timing (LRC) exclude each other.
  - Measured with `real_follow` (TTS reading of Amazing Grace, 4 two-line blocks, whisper base.en): moves at 5.2 s, 10.5 s and 15.1 s of audio, each as the block's last words were heard; no wrong or backward moves, despite "'Twas grace" being heard as "to ask Grace". Not yet measured on real singing over instruments.
  - **Fix after the owner's test (2026-12-19):** turning Follow along on did not find the verse being sung. Two causes: it only looked one block back and two ahead, and during instrumental music the 0.8 s partial transcripts were skipped (only 8 s finals reached it). Now it searches the whole song when the current block doesn't match (four words in a row; a repeated chorus is taken at its next occurrence), and partials continue during music while Follow along is active.
  - **Follow timing starts by itself:** when Follow along finds the line in a song with timed (LRC) lyrics, it estimates the recording's position (the line's timestamp, plus how far into the line the words were, plus the transcript's age) and starts Follow timing from there, or re-aligns it if running. Manual "Follow timing from this line" still works; the two now cooperate instead of switching each other off.
  - Measured with `real_follow` starting at block 1 while the audio begins at block 3: jumped 1 → 3 at 1.6 s of audio and 3 → 4 at 4.9 s; the same with a synthetic organ-like chord bed mixed under the voice (1.7 s, 4.9 s). Real recordings with drums and a band are still untested.
- **Edit wording:** the Edit wording section in the preview has one box per block. "Use this wording" resolves `ContentRef::Edited` natively. It is marked in the preview, and "Original wording" restores the text.

**Tests:**
- Rust: short-partial reference test, chapter→verse upgrade, continuation (locked, stale, chapter ends) and edit validation.
- Frontend: reference limits, `canStep`, reference editor, wording editor, empty-block guard and the end-of-chapter notice.

- **Unfinished numbers are not trusted:** in a partial transcript the last word may still be being spoken. A reference that changes when that word is dropped falls back to its chapter; a chapter-only reference waits for the next partial. Finished utterances are trusted as they are.

**Measured (real whisper base.en, real-time streaming, 2026-12-18):**
- **Audio:** macOS TTS (voice "Daniel", rate 175), a 14.7 s sermon line: "Church, please turn with me to the book of John chapter three verse sixteen, and while you are turning there …". The speaker does not pause.
- **Before the fix:** the first card would only come from the first finished window, at 8.0 s of audio (the window cap).
- **After:**
  - "John 3" at 4.1 s
  - the same card became "John 3:16" at 5.7 s, about 1 s after "sixteen" was spoken
  - transcription latency 61 ms, real-time factor 0.05
- **Found and fixed on the first run:** a cut-off "verse six…" gave a wrong "John 3:6" card. That is why unfinished numbers are no longer trusted.
- **Still to do:** a real voice, room microphone and live service. The same run also showed approximate matches from ordinary sermon speech ("The Imitation of Christ", 2 Thessalonians 1:3, 1 John 4:15–17), the precision issue Phase 11 targets.

## Next phases (planned, in the owner's order, 2026-12-17)

Each phase follows the same rule as Phases 0–8: a reviewable slice that compiles, passes its checks and is documented, and is verified before the next one starts. The order comes from the competitor review (Pewbeam, AnchorCast, SmartVerses, CiteVerse): these are the gaps that matter most for live production. Nothing here changes the core rules: no history, operator approval before anything goes live, honest "unavailable" states, and licensed or public-domain content only.

### Phase 9: NDI output

> **Status (2026-12-17): built; unit-tested; not yet tested with a real NDI runtime or receiver.** See ADR-0010.
> - **Done:**
>   - `presentation::frame` native renderer (tiny-skia, rustybuzz, Lato Bold TTF), with 4 tests and PNG previews reviewed by eye
>   - `ndi::runtime`: dynamic loading through `libloading`, fixed paths only; a struct-layout test checks it against the SDK headers
>   - `NdiService` worker: renders on change, 1 s keep-alive, receiver count, persisted config, off by default, restarts on launch only if left on; 3 tests with a fake backend
>   - commands `get_ndi_status`, `start_ndi_output`, `stop_ndi_output`, `set_ndi_config` (replaces the planned `set_ndi_format`) and `open_ndi_page`, plus the `ndi:status` event
>   - UI: NDI panel in Presentation, a Settings › Presentation summary, and a new in-app guide, "Send to vMix or OBS with NDI®"
>   - trademark line and ndi.video link on every NDI surface
> - **Differences from the plan:**
>   - **Shaper:** `rustybuzz` was chosen instead of cosmic-text or swash (smaller, and enough for one font).
>   - **Fonts:** only Lato Bold is used (the overlay uses Lato 700 too).
>   - **Golden tests:** these are layout and transparency assertions, not pixel-identical comparisons with the browser.
>   - **Configuration:** no NDI group setting.
> - **Still to verify:**
>   - with NDI Tools installed: run `cargo test real_ndi_send -- --ignored`, then check NDI Studio Monitor, vMix and OBS with DistroAV
>   - alpha over camera, blank and restore, and two receivers
>   - time from action to frame, and idle CPU

**Goal:** a third output beside the OBS Browser Source and the projector window. A transparent NDI video source (for example "Voxlumeo (Program)") that vMix, OBS (with the DistroAV plugin), Wirecast, TriCaster, ATEM-based workflows and other NDI tools can receive over the local network. It shows exactly the same approved program as the other outputs.

**Licensing and distribution** (verify against the SDK's own licence text before building):
- **Proprietary runtime:** the NDI SDK is royalty-free but proprietary. The headers may ship with open-source projects under MIT, but redistributing the runtime binaries means meeting NDI's EULA terms in Voxlumeo's own EULA.
- **Plan: load it dynamically.** Voxlumeo will not bundle the NDI runtime. It looks for an installed runtime (`NDI_RUNTIME_DIR_V6`/`V5`, or the standard install paths), as NDI suggests. If none is found, Settings says so and links to NDI's official download. The same pattern as SongRec: optional, user-installed, honest status.
- **Trademark:** "NDI" is a trademark; it is used only as NDI's brand guidelines allow. Credit the runtime in THIRD_PARTY_NOTICES.
- **Owner decision needed:** accept a proprietary runtime as an *optional* dependency, as was done for SongRec.

**Design:**
- **Renderer:** a native `presentation::frame` module turns the same `RenderPayload` used by the overlay and projector into an RGBA frame with alpha, without a webview, using `tiny-skia` for drawing and a text shaper such as `cosmic-text` or `swash` with the bundled Lato and Noto Serif fonts.
  - **Must match the overlay:** safe areas, plates, outline and shadow, alignment, line breaking and font sizes. Overlay tests become shared golden tests over both renderers.
- **Sender:** an `NdiOutputService`, with its own lifecycle like `BroadcastService`. It loads the library dynamically through a thin FFI layer (bindgen headers or a maintained crate; choose after checking its licence and whether it loads at runtime).
  - **Output format:** BGRA with alpha at 1920×1080 by default (720p, 4K and vertical as options), progressive at 30 fps.
  - **No needless frames:** a new frame is rendered only when the program revision or style changes; between changes the last frame is re-sent, so the CPU stays idle.
- **Isolation:** the sender sees only the approved render payload, never previews, transcripts, suggestions or errors. Blank sends a fully transparent frame. Stopping NDI never touches listening or the program.
- **Network:** NDI announces itself on the LAN through mDNS. This is the first output that leaves the computer, so it gets its own **off by default** switch and a plain explanation ("visible to devices on your network"). Source name and group are configurable; there is no remote control.
- **Commands:** `get_ndi_status` (runtime found, version, running, receiver count), `start_ndi_output(config)`, `stop_ndi_output`, `set_ndi_format`. Operator window only.
- **UI:** an NDI card in Presentation › Outputs and Settings › Presentation: runtime status and install link, on/off, source name, resolution, a receiver count, and a short setup guide (vMix: Add Input › NDI; OBS: DistroAV › NDI Source).

**Verification:**
- **Automated:**
  - unit tests: frame renderer golden images, revision-driven frame scheduling, and "runtime not found" behaviour
  - an ignored hardware test sends to NDI Studio Monitor or a local receiver
- **Manual, with real tools:**
  - NDI Studio Monitor, vMix (Windows) and OBS with DistroAV
  - alpha over camera, blank and restore, lock, two receivers, reconnect, and the switch off
- **Measurements:** time from operator action to visible frame (the 250 ms target from AGENTS.md §10.2), and CPU while idle and while changing.

### Phase 10: Windows build and compatibility

**Goal:** a signed (or clearly unsigned) Windows 10/11 x64 installer with feature parity, each feature tested on real hardware. ARM64 is a later target.

**Known platform work** (from the code today):
- **Microphone:**
  - `audio/permission.rs`: Windows has no AVFoundation prompt. Detect "Privacy › Microphone" denial (WASAPI access errors) and show an honest "allow microphone access in Windows Settings" state with the exact path.
  - CPAL uses WASAPI: verify the default and named devices, unplugging, exclusive-mode conflicts, 44.1/48 kHz resampling, and USB audio interfaces and sound desks.
- **File permissions:**
  - `providers/songrec.rs` and `speech_models.rs` have `#[cfg(unix)]` file-mode code. Windows equivalents: temp files in the per-user temp folder, which per-user ACLs already protect, and the same delete-after-use rule.
  - SongRec on Windows: look for its installed location in fixed places only (Program Files, `%LOCALAPPDATA%`), and keep it optional.
- **Build toolchain:**
  - whisper.cpp through `whisper-rs` needs MSVC, CMake and LLVM/clang for bindgen; Metal is replaced by CPU.
  - Measure base.en on a mid-range CPU. GPU acceleration (Vulkan, CUDA) is optional and only if measured and lawful to ship.
  - `tract-onnx` (YAMNet) and the rest are pure Rust: build and test as they are.
- **Keychain:** the `keyring` `windows-native` feature (Credential Manager) is already enabled. Verify that save, load and remove work for the API.Bible key.
- **Overlay and network:**
  - the loopback server binds to 127.0.0.1 only, so Windows Firewall shouldn't prompt; verify that
  - NDI (Phase 9) will prompt the firewall: document the expected prompt
- **Displays:**
  - WebView2 runtime: Windows 11 includes it; the installer bootstraps it on Windows 10
  - per-monitor DPI scaling for the projector window
  - full-screen on the second display, and display hot-plugging
- **Paths and fonts:** app data and config in `%APPDATA%`/`%LOCALAPPDATA%` through Tauri's path API (already used); bundled fonts are used everywhere, so no system-font differences.
- **Packaging:**
  - `tauri build` targets NSIS (and/or MSI)
  - Authenticode signing needs a certificate, an owner cost decision; without one, SmartScreen warnings are documented
  - set `bundle.windows` (WebView2 install mode, publisher, icons)

**CI and checks:**
- a GitHub Actions `windows-latest` job for lint, typecheck, unit tests, `cargo clippy`/`cargo test`, and an unsigned installer artifact, plus the existing macOS job
- platform-gated tests for permission and path behaviour

**Verification on a real Windows machine:**
- install and uninstall (uninstall leaves only what the user chooses to keep)
- first run and microphone denial
- a full listening session across screens
- model download and checksum
- overlay in OBS for Windows
- projector on a second display
- NDI into vMix
- the API.Bible key in Credential Manager
- a 60-minute session with CPU, memory and latency measured, as in the macOS long-session table
- the app data folder checked for stray files

**Owner decisions:** a code-signing certificate (cost), and whether to publish an unsigned build for testers.

### Phase 11: Matching by meaning

**Goal:** catch paraphrases and loose quotations that wording-based matching misses. Results always resolve to real verse text from a local edition and are labelled clearly as "Similar meaning", never as a quotation. Books get the same treatment after Scripture.

**Design:**
- **Model:** a small local sentence-embedding model, run on the device.
  - **Candidates:** `bge-small-en-v1.5` (MIT, 384 dimensions, about 130 MB in fp32 and about 35 MB as int8) or `all-MiniLM-L6-v2` (Apache-2.0, 384 dimensions, about 90 MB).
  - Choose by measured accuracy on the paraphrase test set and by runtime support.
  - **Runtime:** try `tract-onnx` (already used, pure Rust) first. If it can't run the BERT graph efficiently, use `ort` (ONNX Runtime, MIT), after checking binary size and Windows/macOS packaging.
  - The model is an **optional download** from Settings, pinned to a fixed revision and checked against a SHA-256, like YAMNet. Without it, matching works exactly as today.
- **Index:**
  - one vector per verse plus overlapping 2–3 verse spans for the bundled edition used for matching (WEB by default)
  - built locally on first use, in the background, with progress, cancellation and a bounded worker
  - stored as an int8-quantised file in the app data folder (about 31k × 384 values: about 12 MB plus spans), with the model and edition hash in the header; rebuilt if either changes
  - it is a derived index of local content, not activity, so it may persist under AGENTS.md §6
- **Search:** brute-force cosine search over about 40k vectors takes about 1–3 ms with SIMD, so no vector database is needed.
- **Pipeline position:**
  - meaning search runs **only** when explicit references and exact or partial wording found nothing strong
  - it runs on final transcript segments, not partial ones
  - it is capped per window, so it can't starve the speech queue
- **Precision guards** (they also address the sung-line false positives):
  - a minimum segment length (e.g. ≥ 8 content words)
  - a high similarity threshold calibrated on the test set
  - a margin over the second-best verse
  - suppression while the sound label is Singing (or a configurable stricter threshold)
  - never ranked above a wording match
- **Labels:**
  - `MatchMethod::Semantic`, with its own quality bands, shown as "Similar meaning — check wording"
  - the evidence shows the transcript and the verse side by side
  - the same in manual Bible search, as a separate "Similar meaning" group

**Verification:**
- **Test set:** a lawful paraphrase set of about 200 pairs (hand-written paraphrases of public-domain verses, plus translation-difference quotes such as WEB versus KJV wording), with off-topic negatives and sung lines such as "you are not doing good".
- **Measure, with and without meaning search:**
  - top-1 and top-3 accuracy
  - false positives per hour in the 60-minute long session
  - extra CPU and latency
- **Enable gate:** ship it on by default only if false positives don't rise. Otherwise ship it as an opt-in, with the numbers in an ADR.

### Phase 12: Bigger speech model

**Goal:** better transcription of accents, fast speech, music beds and singing, chosen by measurement and by what the computer can keep up with in real time.

**Options** (whisper.cpp GGML; check sizes and SHA-256 against the files before pinning):
- **`small.en`** (about 466 MB): a moderate gain, and fine on most CPUs.
- **`large-v3-turbo-q5_0`** (about 547 MiB, multilingual): the best accuracy for its size. Needs Metal on Apple Silicon or a strong CPU or GPU on Windows. Also opens the door to non-English sermons later.
- **`medium.en` (q5_0)**: an option if turbo proves too slow on Intel or Windows CPUs.

**Design:**
- **Model manager:** add them to `speech_models.rs`, using the existing pinned-URL, checksum, disk-space and progress download path.
- **Recommendation:**
  - Settings recommends a model for this computer from a quick on-device benchmark: transcribe a bundled 10 s public-domain clip and report the real-time factor.
  - It never picks one silently; the operator chooses.
- **Graceful fallback:** if the chosen model falls behind (the queue drops windows), the engine shows "Falling behind" as it does today and suggests a smaller model. It never switches by itself mid-service.
- **Language:** with a multilingual model, a language setting (English by default). Non-English matching needs non-English Bible editions, which is future work.
- **Memory:** load one model at a time; free the old one when switching. Record peak RAM per model.

**Verification:**
- word error rate on lawful, controlled recordings: sermon-style speech, speech over music, choir, and accented speech (recorded with consent, or public-domain or licensed)
- per model and machine: real-time factor, transcription latency p50/p95, CPU, GPU and memory
- the 60-minute long session repeated with the chosen default
- the recommended model per hardware class documented (Apple Silicon, Intel Mac, Windows CPU, Windows with GPU)

### Order and dependencies

- **9 → 10:** NDI output must also be verified on Windows (vMix is Windows-only), so Phase 10 re-tests it.
- **11 and 12 are independent:** a better transcript (12) also improves meaning search (11), so the Phase 11 thresholds are re-checked after Phase 12.
- **Owner decisions to settle up front:**
  - NDI runtime as an optional proprietary dependency (9)
  - Windows code-signing certificate (10)
  - whether meaning search ships on by default, based on the measured numbers (11)

References:
- [NDI SDK licensing](https://docs.ndi.video/docs/sdk/licensing)
- [NDI software distribution](https://docs.ndi.video/docs/sdk/software-distribution)
- [whisper.cpp models](https://huggingface.co/ggerganov/whisper.cpp)

## Still to verify (needs hardware, people or accounts)

| Item | Why it isn't done |
| --- | --- |
| Overlay in real OBS Studio: transparency over a camera, reconnect, measured 250 ms latency | OBS is not installed in this environment |
| Projector on a physical second display | No second display |
| Acoustic test: speakers or a live voice into the microphone | Output audio was muted; not unmuted without the owner |
| Real sermons, congregational singing, choirs, live bands, accents | No recordings available; classifier and matching were measured only on text-to-speech, macOS singing voices and GarageBand loops |
| SongRec with a real binary | Not installed, by the owner's choice |
| Intel/universal macOS, Windows, Linux | Not built |
| Developer ID signing and notarisation | Needs a paid Apple Developer account |
| Project licence; trademark clearance | The owner's decisions |
| API.Bible with a real key, and whether projection is allowed for each version | Needs the owner's key and the publishers' answers |

## Decisions made without explicit approval (please review)

1. **Text matching is owned by Rust** (ADR-0001 §4). Fuse.js stays for UI-only filtering.
2. **UI preferences live in webview local storage**, not in a native file, so they can apply before first paint (ADR-0002 §6).
3. **Fonts are in `public/fonts/` with plain `@font-face`** instead of `next/font`, to avoid a duplicate copy and match the AGENTS.md layout.
4. **The Next default boilerplate was removed:** `public/*.svg`, `src/app/favicon.ico` and the template `page.tsx`. The favicon is now the official app icon SVG.
5. **`public/brand/app-icon.png` (815 KB, 1024 px) was left in place.** It was already there and is not used by the UI; delete it or optimise it at your discretion.
6. **The Rust crate keeps its generated name `app` / `app_lib`.** Renaming changes the binary name and is better done deliberately before release.
7. **Settings category and Guide topic in the URL hash** (`/settings#privacy`), set with `history.pushState`, rather than a query parameter (which would need a Suspense boundary under static export).
8. **The Guide is not in the compact bottom tab bar.** Seven tabs are too cramped at 320 px, so on narrow layouts it is reached from a help button in the header.
9. **Guides cover planned features too, clearly marked by phase**, so the full workflow is documented from the start. Their wording must be re-checked as each phase ships.
10. **Bundled content selection:**
    - Bibles: WEB, KJV, ASV; BSB, BBE, Darby, YLT and Webster added 2026-12-17 (see decision 45).
    - Books: *Orthodoxy* and *The Imitation of Christ*.
    - Hymns: nine hymns whose text was **transcribed by the project**, not taken from a digitised hymnal. Each carries a check-against-your-hymnal notice.
    - The deuterocanon is excluded for now.
11. **KJV is marked "public domain outside the UK"** with a Crown letters-patent notice. No territory restriction is enforced in the app.
12. **Rust indexes are built in memory, lazily**, on first search per edition or library. Nothing is persisted.
13. **Lock semantics:**
    - Lock blocks Take live and Clear.
    - Next/Previous and Blank/Restore stay available while locked, so the operator can still move through a song or clear the screen in an emergency.
14. **Output shortcuts** use the keys in the table in ADR-0004 §6. They are not yet user-configurable.
15. **Overlay defaults:**
    - lower third, centred, no text background (shadowed text over video)
    - the projector defaults to full screen
16. **The overlay's enabled flag, port and access token are saved** (`app_config_dir/broadcast.json`), so the OBS URL survives restarts and the overlay restarts at launch if it was on. Program content is never saved.
17. **Bookmarks and reading preferences are kept in webview local storage**, alongside display preferences.
18. **Reader positions and the output queue are session-only**; they are not restored on restart.
19. **Library filtering in Music uses a plain substring filter** (not Fuse.js). Fuzzy search goes through the native matcher.
20. **Device hot-plug does not auto-switch inputs.** A lost device moves the session to "Input lost"; the operator chooses Resume or another input.
21. **The chosen input and gain are kept with display preferences** (webview local storage). No audio, levels or session details are stored.
22. **Silence warning after 4 s of digital silence** (all-zero samples), which usually means a muted or wrongly routed input.
23. **Speech models: base.en (recommended) and tiny.en only**, English, from the official whisper.cpp Hugging Face repository. The verified base.en test download was copied into the app's models folder (`~/Library/Application Support/com.voxlumeo.desktop/models/`) so the desktop app can use it immediately. Remove it in Settings › Recognition.
24. **Suggestion policy is fixed for now:**
    - Only good or strong matches are shown.
    - Dismiss suppresses for 10 minutes; snooze for 3 minutes.
    - Unreviewed items expire after 3 minutes.
    - The planned "sensitivity" and "cooldown" settings were not built. Measure on real recordings before exposing them.
25. **Scripture matching uses the reading edition preference.** The engine has no separate "recognition edition" setting.
26. **Partial transcripts are matched too** (when they have at least 8 words), so suggestions can appear before a sentence ends. The transcript shows partial text in italics.
27. **Neighbouring verses merge into one card**, and never replace its content (e.g. John 3:15 after John 3:16). Overlapping verses update the card only while it is still pending.
28. **Suggestion shortcuts:** Alt+P previews the top suggestion and Alt+D dismisses it. There is no shortcut that sends a suggestion live.
29. **LRCLIB User-Agent is generic** ("Voxlumeo v<version> (local-first desktop app; lyrics lookup)"), with no contact details, to keep personal data out of requests.
30. **Online lyrics enter the library only with a rights checkbox**, and are previewed like imported songs. They are not shown live straight from LRCLIB.
31. **SongRec is looked up at fixed install paths only** (Homebrew, /usr/local, /usr, ~/.cargo/bin), not on `PATH`, so no user-defined program can run.
32. **The SongRec offset is shown but never used for automatic sync**; follow mode is anchored by the operator instead.
33. **Provider consent is saved** (`providers.json`) so the operator doesn't have to re-consent each launch. It never turns itself on.
34. **A fingerprint match becomes a suggestion card only if the title matches a song in the local library**; otherwise it is shown only in the Identify panel, with "Look up its lyrics".
35. **YAMNet comes from `audiomagic/yamnet-onnx`**, an unmodified tf2onnx export of Google's model (Apache-2.0), pinned to revision `f25b741c…` with its SHA-256, and run with pure-Rust `tract-onnx` (no native onnxruntime). Installing it is what turns it on; there is no separate switch.
36. **Classifier thresholds were tuned on synthetic and local sample audio** (text-to-speech, macOS singing voices, GarageBand loops), not on real services. Labels are shown as an estimate, or as "YAMNet".
37. **Routing never stops final transcription.** During instrumental music it only skips partial windows and lowers the priority of finals.
38. **Automatic identification is a separate, third consent** (`autoIdentify`), with fixed limits: 8 s of music to trigger; a 2-minute hold after a match; 30 s → 5 min backoff; 20 per hour. These are not user-configurable.
39. **The SongRec 15 s cooldown and the auto-identify policy both apply**; manual Identify does not count towards the hourly cap.
40. **axe-core was added as a dev dependency** (MPL-2.0, not shipped) for the accessibility audit.
41. **The stage preview checkerboard is now dark**, and the overlay's reference/attribution line uses the full text outline. This changes how the live OBS overlay looks.
42. **The compact "Output" tab is announced as "Output: Presentation".**
43. **A plain `hdiutil` DMG** was produced because the styled DMG needs Finder automation.
44. **`cargo-audit` was installed** in the developer's Cargo bin folder to run the advisory scan.
45. **Five more public-domain Bible editions were bundled on request (2026-12-17):**
    - BSB, BBE, Darby, YLT and Webster, from eBible.org verse-per-line files, with source URL, SHA-256 and date in `editions.json`.
    - The NLT and AMP that were asked for were **not** added: both are copyrighted (Tyndale House; Lockman Foundation, which eBible.org lists as not redistributable).
    - BSB was chosen as the modern-English option and BBE as the plain-English option, the closest lawful substitutes for NLT-style reading. BBE is public domain only in the US, and its notice says so.
    - `fetch-content.mjs` gained `bibles=<ids>`, so new editions are fetched without re-downloading (and possibly changing) WEB, KJV and ASV. It also strips `*` marker characters (absent from the earlier editions).
    - The bundled Bible data grew from about 12 MB to 33 MB. Editions still load lazily, one at a time, so memory only grows when an edition is used.
    - Importing a user's own licensed edition (AGENTS.md §8) is **not built yet**.
46. **API.Bible key handling:** the user's own key, stored with the `keyring` crate (3.x, macOS Keychain and Windows Credential Manager). On Linux, with no backend built, it falls back to memory. `keyring` 4 was skipped because its API changed.
47. **FUMS uses a random device and session id generated each launch**, rather than a long-lived device id, for privacy. Views are reported on first fetch for display and on take-live; reading cached chapters again is not re-reported.
48. **Online versions are display only:** search and recognition use the WEB while an online version is open.
49. **`tauri-plugin-opener` was added**, used only natively by `open_api_bible_page` with fixed api.bible URLs. The webviews have no opener permission.
50. **Chapters come in API.Bible's `text` format** (parsed by its `[n]` markers) rather than JSON; a combined verse is kept under its first number.
51. **"Get its lyrics" picks a result automatically** only when the title matches clearly; otherwise it shows the list. Rights confirmation is unchanged. "Add and preview" is the new default button, with "Add to my library only" beside it.
52. **AGENTS.md records the approved API.Bible exception** in §3, so later work doesn't treat the feature as a violation.
53. **NDI is loaded from fixed install paths only** (and NDI's own `NDI_RUNTIME_DIR_V6`/`_V5` on Windows), never the `PATH` or a user-chosen path, so a planted library elsewhere is not loaded.
54. **The NDI source uses the OBS overlay style** rather than a style of its own; both are composited over video.
55. **NDI frames are labelled 29.97 fps but sent only on change plus a 1 s keep-alive**, with `clock_video` off, so the CPU stays idle between changes.
56. **Rust crates added for NDI:** `libloading` 0.8 (ISC), `tiny-skia` 0.11 (BSD-3-Clause) and `rustybuzz` 0.20 (MIT). The Lato Bold TTF (OFL) is bundled for native drawing.
57. **A new guide, "Send to vMix or OBS with NDI®"**, was added between the projector and shortcuts guides, and the guide test's highest phase was raised from 8 to 12.
58. **Web search uses Google** (the owner mentioned it) through the user's browser. The query is only "title artist lyrics", typed or prefilled by the user.
59. **A SongSelect song's credit line goes on its first audience block** (and in the operator notice), not on every block. That follows CCLI's usual first-or-last-slide practice and keeps lower thirds short. There is no option to change this yet.
60. **Section labels from SongSelect files are capitalised** ("VERSE 1" becomes "Verse 1") and cut to 24 characters.
61. **The Music import panel was renamed "Add lyrics"**, with Paste as the default tab and File second.
62. **Bug fix: "Get its lyrics" no longer picks a same-titled song by another artist.** Before, an exact title (+4), a wrong artist (−2) and synced lyrics (+2) reached the pick threshold. "We Pray" by John Olasupo could have opened Coldplay's "We Pray". When the artist is known it must now match; otherwise the list is shown.
63. **Partial transcripts every 0.8 s** (was 1.5 s), with reference-only matching for short partials. Text search still needs 8 words, to avoid noisy quotation matches.
64. **Next and Previous continue verse by verse while the output is locked.** Lock still prevents taking new content. Continuing stays inside the chapter the operator approved, as navigating within a passage always could.
65. **Continuing shows one verse at a time** (the next verse replaces the current passage) rather than growing the passage, so the 40-verse limit never stops it.
66. **Edited wording keeps the original reference line** (for example "John 3:16 · KJV") on the audience output. Only the operator sees that it was edited. To present a paraphrase without the edition's name, the operator can turn off "Show reference or title" in the output style.
67. **Column widths are saved as a display preference** (`workspace.inputWidth` / `workspace.outputWidth` in the local preferences, rem units). They are layout only, not activity, so they fit the no-history rule. Older saved preferences without them get the defaults. Widths are saved when a drag ends, not on every pixel.
68. **Follow along is a switch the operator turns on**, not automatic on every song: AGENTS.md §7 allows auto-advance only "after the operator explicitly enables a defined follow mode". Once on, it stays on for the rest of the app session (for each song or passage taken live) until turned off; it is not saved, so every launch starts with it off.
69. **The 5-second hand-back applies to every operator program change** (Next, Previous, take live, blank, restore, lock, style), measured from the latest one.
70. **Follow along also follows Scripture** (verse by verse, on to the end of the chapter), as the request mentioned "lyrics or verses". Books are not followed.
71. **Identification re-checks every 60 s while music continues, up to 40 requests an hour.** This doubles SongRec traffic in a long worship set compared with before; it is still one 10 s fingerprint at a time, only with consent, and stops when Music is out of focus.
72. **Songs marked wrong are remembered for the session only** (at most 8, cleared on Stop). This is runtime state like dismissal suppression, not history.
73. **Follow timing is started automatically by Follow along** for songs with timed lyrics (the owner's request), since the operator already turned on a follow mode for this song. A manual move still stops Follow timing; Follow along then finds the line again after 5 s and restarts it.
74. **The playback position is estimated**, not measured: the line's timestamp plus 90 % of the line's duration × the fraction of its words heard, plus the transcript's age. It can be off by up to a second or so; the ±0.25 s nudges remain.
75. **While Follow along is active, quick transcripts continue during instrumental music**, so the speech worker does a little more work during songs.
