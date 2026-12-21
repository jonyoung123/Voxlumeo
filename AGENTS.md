# Voxlumeo — Master Development Prompt

**Version:** 2.2 — Continuous audio intelligence, OBS/broadcast overlays and no persistent history  
**Brand:** Voxlumeo · Hear it. Discover it.  
**Audience:** Full-stack coding agent / engineering team

## 1. Role and objective

Act as a senior full-stack desktop architect, Rust engineer, Next.js engineer, audio/ML engineer, and product UI/UX designer. Build **Voxlumeo**, a local-first, open-source, desktop-first audio discovery and live presentation application. It continuously listens during an explicitly started session, recognizes potentially identifiable music, Scripture and book passages, and offers ranked suggestions for a human operator to review. Users can also use each of the three features independently without listening or presenting.

The application is intended for individuals, churches and technical teams, educators and live events. Prioritize a dependable workflow for an operator who must manage a live audience while recognition continues in the background. Deliver working, testable implementations, not a static UI or silently mocked recognition pipeline.

## 2. Attached brand guidelines and assets

I will attach these files alongside this prompt:

- `Voxlumeo_Brand_Guidelines.pdf`
- `Voxlumeo_Logo_Assets.zip`

Read the guidelines and inspect the extracted assets before implementing the UI. Treat them as the source of truth for the logo, wordmark, app icon, typography, colors, design tokens and visual personality. Preserve the original assets in `docs/brand/` and place only the required optimized assets in `public/brand/` and `src-tauri/icons/`. Use the official supplied assets, not recreated or generic substitutes. If the attachments are unavailable, clearly report the blocker rather than inventing replacement branding.

Create a centralized semantic design system for both themes and presentation modes. The proposed palette in the guidelines includes Midnight Ink `#14182B`, Signal Violet `#5947D7`, Lume Mint `#B7F4D1`, Soft Paper `#F5F4FB`, White `#FFFFFF`, and Slate `#596174`; verify these against the files. Use accessible text contrast, readable typography, consistent spacing, and locally bundled, licensed fonts where practical. Design a compelling operator-focused experience with minimal visual noise. Audience-facing design must prioritize readability at a distance.

## 3. Technology stack and hard constraints

- Frontend: Next.js App Router, TypeScript strict mode, Tailwind CSS, static export (`output: 'export'`), Lucide icons, next-themes, Zod, Fuse.js or a measured local search alternative.
- Native application: Tauri v2 and Rust; CPAL for microphone capture; bounded audio queues, resampling, local VAD and audio classification; whisper.cpp for local speech transcription (prefer a reusable model context/worker with Rust bindings or a persistent sidecar where feasible).
- Network integrations: Rust `reqwest`, independent adapters for experimental music fingerprinting (SongRec, subject to platform and terms verification), LRCLIB for lyrics, and optionally a compliant keyless book metadata provider. Prefer a local, authorized text corpus for Bible and book matching.
- Local data: appropriately licensed Bible JSON, authorized book and hymn text, generated local indexes and local settings. No recognition or presentation history in this release. No external database, database server, mandatory accounts, authentication, paid APIs, API keys, cloud storage or hosted backend. Do not introduce a mandatory database engine; JSON, compact indexes and files are sufficient for the first implementation.
- No Next.js runtime server in the packaged application. Use Tauri IPC for native operations and a static UI. A lightweight embedded Rust loopback HTTP/SSE overlay service is explicitly permitted and required for broadcast integration; it is not a hosted backend or a Next.js runtime server. No server actions, runtime API routes or dynamic server-rendered routes requiring Node.js in production.
- **Approved exception (owner, 2026-12-17):** an optional, off-by-default API.Bible integration may use the *user's own* API key, stored in the OS keychain, to display licensed Bible versions. It is display only and must follow `docs/architecture/adr-0009-online-bible-versions.md`. No key ships with the app, and nothing else may require a key.
- Personal/open-source project; target zero software infrastructure fees for local development. Online endpoints can fail, impose limits or change terms. Do not promise zero total distribution, signing, licensing or ongoing operating costs. Verify exact dataset and provider permissions before distribution. Free API access is not a license to reproduce copyrighted text or project it publicly.
- macOS first (verify Apple Silicon and Intel support where practical), then Windows and Linux with documented platform-specific requirements. Responsive mobile layout in desktop app is required; native Android/iOS applications are not required for this release.

Inspect the initialized repository and available tools first. Preserve existing code and lockfiles; use compatible pinned dependencies and verify actual CLI flags and API contracts against official docs. Do not unnecessarily regenerate an existing project.

## 4. Product structure and navigation

Use **one shared application-wide audio session and recognition engine**, plus dedicated standalone feature screens. Do not launch a microphone stream per feature or remount the engine on route changes. Separate audio listening, detection, suggestion, preview, approval, and audience output. Route changes should not stop an active session or automatically replace currently displayed content.

| Workspace | Required behavior |
| --- | --- |
| Live Workspace | Unified operator console with continuous listening, transcript, music/Scripture/book suggestions, preview, program output controls and status. Default landing experience. |
| Music | Standalone audio recognition, title/artist/lyrics search, local hymn/song library, synced and manual lyric display. |
| Bible | Standalone full offline Bible reader and search, plus optional Scripture-only recognition. |
| Books | Standalone metadata search, authorized local library/import, text reader, passage search and optional book-only recognition. |
| Presentation | OBS-compatible transparent browser overlays (primary broadcast output), optional projector window, preview/program state, queue, overlay styling, connection status and keyboard shortcuts. |
| Settings | Audio devices, listening modes, model/provider status, privacy, appearance, content sources, local storage and about. |

Live Workspace should be available in personal discovery and operator/presentation contexts. In operator mode, no recognition result changes the audience display without explicit operator action. In personal mode the user may opt into auto-opening high-confidence matches in their personal reader only; the audience output remains isolated. Users may turn on Auto (all enabled content types), Music only, Scripture only, Books only, or a configurable combination. Manual searches and reading must work when the microphone is stopped. Navigation to a feature must not silently change global mode; expose a clear action to select a recognition focus.

## 5. Live operator experience — primary use case

Design a three-region desktop workspace, with responsive reflow on narrower screens:

1. **Live input:** selected microphone, real signal level/waveform, listening timer, connection/model indicators, mode selector, transcript with partial/final states, start/pause/resume/stop controls.
2. **Suggestions:** non-blocking ranked cards grouped/filterable by Music, Scripture and Books, with a time/recency indicator, evidence snippet, source, match quality, alternatives and actions (Preview, Queue, Go Live, Dismiss, Snooze). Pending suggestions never steal keyboard focus or force a route change.
3. **Preview and program:** show what is being prepared and what the audience currently sees as distinct states; clear live indicator, take/go-live action, previous/next content, lock output, blank/restore, and external display status.

For narrow layouts show tabs or a compact drawer for the three regions; keep essential audio and live status available. Do not merely shrink a desktop layout. Avoid modal interruptions for ordinary recognition results. Provide keyboard shortcuts, configurable when practical, for preview navigation, taking content live, next/previous line/verse, blank, and dismiss. Suppress shortcuts while typing; use accessible labels and visible focus indicators. Any shortcuts that could change the public display must be unambiguous and operator-initiated.

### Essential end-to-end scenario

- Operator connects a microphone or sound-console input, starts Live Workspace in Auto mode and enables the local broadcast overlay and adds its URL to OBS as a Browser Source above the camera feed, or opens the optional audience window for a projector.
- Pastor speaks a Bible quotation without announcing a reference. Local transcription creates a normalized text segment. Scripture retrieval returns ranked, actual passages with matching text evidence; direct matches are distinguished from merely related themes. Operator previews candidates, selects the correct reference, optionally changes translation, and explicitly takes it live. The audience sees the selected verse or passage, not the transcript or alternatives.
- While that verse is on screen the pastor continues preaching. Capture, transcription and matching continue. Repeated suggestions are deduplicated; the current output does not change.
- Pastor begins singing, with or without accompaniment. The shared engine can route music and speech-like/singing input to relevant providers concurrently. For a recorded song, fingerprinting may identify the recording. For live or unaccompanied singing, transcribed phrases may match authorized local hymn/lyric text; if the words are unclear, suggest alternatives or allow manual search. A possible song appears in the suggestion queue without replacing Scripture. Operator previews lyrics and explicitly accepts/goes live, then advances lyrics manually or enables verified timed synchronization when applicable.
- Pastor quotes an identifiable book passage. Book candidates appear with title, author, edition/source and matching snippet; only verified and permitted content can be presented. Operator previews, queues or dismisses it.
- Operator may lock the output, pause suggestions, switch screens, search manually, blank the audience screen, or stop the session. The engine and current program state remain consistent. Closing the audience window must not terminate listening; ending listening must not automatically blank the audience window. Clear the session suggestion queue, transcript, deduplication state and audio buffers on stop; the current explicitly approved program may remain in memory until replaced, cleared or the app exits. Never restore previous program content from disk.

## 6. Shared continuous audio intelligence engine

Implement a native audio session manager independent of frontend routing, with one active microphone capture stream. Default to stopped at startup. Continuous listening means uninterrupted capture within a user-started session, including when changing workspace or displaying content. Provide persistent visible recording indicator, input device selector, elapsed time, explicit pause/stop, and optionally consented minimize behavior. Do not record secretly or start on boot. Handle denied permission, no input device, unplugging, device change, sleep/wake, app shutdown and model/provider failures. Never run a second transcription tool that opens its own microphone while CPAL owns capture; feed bounded clips or PCM into the transcription adapter.

Suggested pipeline:

```text
Microphone / sound desk input (CPAL)
  -> non-blocking capture callback + bounded PCM ring buffer
  -> normalization / channel mixing / resampling / monotonic timestamps
  -> RMS/peak meters, VAD and multi-label classification
  -> overlapping speech/singing windows -> local transcription worker
      -> Scripture matcher
      -> book passage matcher
      -> authorized hymn/lyrics text matcher
  -> music-like windows -> rate-limited fingerprint provider (opt-in network)
  -> merge, score, deduplicate, rank and expire candidates
  -> shared operator suggestion queue -> preview -> explicit take live
```

Avoid hard exclusive music-vs-speech routing: music may include words, spoken Scripture may be accompanied by music, and a hymn can quote Scripture. Treat classifier labels as routing signals with confidence/hysteresis, not absolute decisions. Support silence, speech, music, singing/mixed and uncertain input. Evaluate YAMNet or another suitable local multi-label model with a compatible runtime; measure accuracy on sermons, choir, room noise and speech over music. If unavailable, run manual focus or conservative VAD-based routing rather than fake classification. Keep concurrent work bounded and prioritize responsive Scripture suggestions and operator controls over bulk indexing.

Suggested initial tuning parameters (not guaranteed performance): waveform updates 10–20 Hz; speech windows roughly 3–8 seconds with overlap; merge partial transcript segments and finalize when appropriate; music clips approximately 8–15 seconds or provider-recommended lengths, with configurable cooldown and backoff; bounded ring buffer around 20–30 seconds. Tune on actual hardware; no unbounded recordings or task queues. Use monotonic timing and session/generation IDs. Reuse worker/model context rather than loading Whisper per clip. Track latency, CPU, memory, network request rates and queue depth without logging sensitive transcript content. If backlog grows, discard stale low-priority work and clearly show degraded status. Stop must release capture and cancel outstanding recognition work; late results must be ignored.

### Suggestion orchestration and relevance

Use a shared `RecognitionCandidate` model and a single source of truth for suggestion state. Each candidate includes a stable ID, session ID, content type, provider/source, timestamps, content reference, matching evidence, score or calibrated confidence band, match method, status, and optional alternatives. Raw scores across unrelated providers are not comparable probabilities; calibrate per type or display understandable qualitative match levels. Distinguish exact quote, partial quote, paraphrase/semantic candidate, explicit reference and related-but-not-matching results. Rank within type and group related candidates; deduplicate across overlapping windows and suppress repeated dismissed items for a configurable interval. Repeated evidence can update an existing card. Expire stale unreviewed suggestions without dropping pinned/queued/approved ones. Provide a bounded in-memory active suggestion queue, operator search and manual selection; do not keep a recent-results list or archive. Do not invent sources when confidence is low; abstain with an actionable no-match state.

Suggested candidate lifecycle: `pending -> previewed -> queued/approved -> live -> released`; allow dismissal, expiry and retry where applicable. Preview is private. Explicit approval may queue for later; only Go Live/Accept & Display or another clearly labeled operator action changes the program. Lock prevents replacement until intentionally unlocked (blanking remains available). Session lifecycle: `idle -> starting -> listening <-> paused -> stopping -> idle`, with recoverable error/degraded states.

### Session-only state and storage limits (mandatory)

Do not implement recognition history, recently identified content, presentation archives, saved transcripts or recordings, or any history-related route, service, IPC command, setting, export or persistence schema. Do not add an optional toggle for history. The live suggestion queue, preview, current program, transcript context, deduplication and temporary provider results are runtime state, not history. Bound queue length, transcript rolling window, candidate TTL and clip buffers; cap manual queue size and show a useful warning if it is full. Release dismissed, expired and replaced items as soon as no active preview/program/queue references need them; deduplication keys must be bounded and expire. Use no persistent lyrics or recognition-result cache; a bounded in-memory cache within the session is permitted. On Stop, clear all session-derived suggestions, queue, transcript and buffers, cancel in-flight tasks and invalidate stale events; preserve only the explicitly approved current program and any minimal state needed for its live navigation until the operator replaces/clears it or exits. On restart start with an empty queue and blank program. Explicitly imported authorized Bible/book/hymn resources, compact indexes, model files, display preferences, and user-created bookmark references are legitimate local data, not automatic activity tracking. Do not duplicate content unnecessarily. Show model/library disk usage and allow removal of optional resources; never silently persist live audio or results.

## 7. Music and lyrics feature

Implement replaceable `SongRecognitionProvider`, `LyricsProvider`, `LocalSongLibrary`, `LyricPhraseMatcher`, and `LyricTimeline` contracts. Use SongRec only as an experimental recording-fingerprint adapter after verifying the installed platform, headless CLI and applicable terms. It is an unofficial Shazam client originally targeting Linux; no guarantee of access or Mac support. Fingerprinting matches recordings and is not a reliable live singing, humming or cover-song detector. Do not present it as such. Do not bypass access controls or provider limits. If the provider is unavailable, keep local library search and manual metadata/lyrics search working.

- Recorded music: capture a suitable clip; request recognition only with user permission to send audio-derived data to that provider. Return title, artist, album, artwork if allowed, duration, provider metadata, and actual playback offset if supplied and reliable.
- Live worship/singing: transcribe lyrical phrases locally and match against an indexed authorized hymn/song library (e.g., public-domain hymns verified for distribution territory, or user-imported authorized TXT/LRC/JSON). Use multiple lyric lines and fuzzy phrase matching, not a single generic phrase. Display possible songs and evidence. If transcription is poor, offer manual title/artist or lyric phrase search. Do not assume LRCLIB offers full-corpus reverse lyric phrase search; implement local phrase retrieval and use documented LRCLIB metadata search.
- LRCLIB: dedicated Rust HTTP adapter for documented search/get endpoints, metadata disambiguation, duration matching, timeouts, caching only as permitted, and structured plain/synced/instrumental/unavailable responses. No invented endpoints. Parse LRC including multiple timestamps, offsets and malformed lines. Respect provider terms and underlying lyric rights.
- Present approved lyrics line by line or in configurable blocks. For recordings, align using actual offset and a monotonic local timeline; compensate for clip capture time and retrieval latency. If no reliable offset is available, show manual synchronization or unsynced mode rather than false auto-sync.
- Live singing differs from a studio recording: manual next/previous, verse/chorus/repeat navigation and operator cueing are required. Optional experimental live line following may use successive sung-phrase matches, monotonic position with repeat/section handling, and confidence gating. Never auto-advance the public output in operator mode unless the operator explicitly enables a defined follow mode after approving the song. Auto-follow should stop or defer when confidence degrades and allow immediate manual override. No claim that clicking a line controls external Spotify/YouTube playback.
- Support song title/artist search, local lyric phrase search, preview, bookmarks where licensed, manual text import, pause/resume, timing adjustment, instrumental and no-lyrics states. Do not bundle unauthorized commercial lyrics or artwork. Use original or public-domain fixtures. Public projection requires the relevant rights even for a free app.

## 8. Scripture recognition and standalone Bible reader

Use verified, locally bundled Bible editions such as WEB, KJV and ASV, subject to exact edition rights and territory. Keep per-edition attribution and canon/versification metadata. Do not assume all translations or editions are redistributable. Allow users to add properly licensed editions via validated imports. Start with English; design for additional languages and translation-specific normalization.

Use a layered retrieval pipeline: explicit references (including spoken numbers and ordinal book names); normalized exact quote/n-gram retrieval; local inverted index to shortlist verse ranges; fuzzy scoring (Fuse.js or equivalent on shortlisted results); optional local embedding/semantic search after measuring benefit. Index single verses and overlapping multi-verse spans. Normalize punctuation, case, common speech transcription variants and book abbreviations; avoid over-normalizing meaningful words. Support partial quotations, paraphrases, quotations from a different translation, chapter-only references and quotes without references. Semantic matches should be labeled as approximate and must resolve to actual text in a local edition, never hallucinated verses. Separate reference confidence from text/translation confidence. Provide top candidates (e.g. 3–5) with matched phrase highlights, book/chapter/verse range, edition, score band and chapter context. Detect repeated or conflicting references and preserve alternatives. Default to the operator's chosen translation for output while showing which edition matched when different.

The independent Bible reader must function completely offline with no microphone or model installed. Provide version, book, chapter and verse selectors; direct reference and keyword search; highlighted target verse within full chapter; previous/next verse and chapter, including book boundaries; font size, reading width, line spacing; copying, explicit user-created bookmarks (store only lightweight references, not automatic reading history); translation switch preserving reference where valid. In operator mode provide private preview and explicit Go Live action with verse/range selection, not automatic projection. If a passage is already on screen, new matches only enter suggestions. Allow disabling personal auto-navigation.

## 9. Book and audiobook passage discovery

Books are a real third feature, not just a placeholder, but a global universal passage-recognition service cannot be guaranteed with a zero-cost local corpus. Implement a useful bounded MVP and be explicit about coverage.

- Local authorized corpus: import user-provided TXT, EPUB (DRM-free, authorized), and optionally text-based PDF via a safe parser. Do not bypass DRM or assume that ownership permits redistribution/public projection. Start with a small set of verified public-domain books, optionally sourced from Project Gutenberg. Track title, author, language, edition, source URL, rights notice and stable chapter/paragraph offsets. Store local files and index data without an external DB. Avoid silently uploading imported content.
- Text ingestion: validate type, size, path and archive extraction; prevent zip-slip and oversized archives; sanitize HTML/EPUB text and reject executable or remote content. Extract text in a background worker, preserve chapter boundaries, normalize text, and create overlapping passage chunks with an inverted/phrase index. Use bounded incremental indexing, cancelable jobs and progress. PDF/OCR may be deferred or show unsupported state.
- Recognition: use local speech transcripts to retrieve and rank actual indexed passages using exact, lexical/fuzzy and optional local semantic methods. Include evidence, title, author, edition and chapter/paragraph position. Distinguish confirmed passage from topical similarity. Do not infer precise print page numbers from reflowable editions. For live audiobook recognition, align to available text as a best-effort follow mode with manual navigation.
- Online discovery: optionally use a compliant metadata/preview source such as Project Gutenberg catalogs or Open Library (verify current terms and keyless limits). Metadata/title lookup is not full-text passage search. Never claim a book was identified from an exact phrase unless actual matching evidence is available. Link out to lawful sources when content is unavailable; do not scrape restricted texts, invent missing passages or fetch pirated books.
- Standalone Books workspace: local library, import/remove/reindex, title/author search, passage search, reader with chapter/paragraph navigation, font controls, bookmarks and manual recognition mode. Display readable preview and explicitly approved, legally permitted excerpt in the audience window. Offer missing-text/no-match states and guidance to import an authorized edition. Book matching should work offline for indexed titles.

## 10. Live presentation / broadcast overlay and optional dual display

For direct projector output, optionally implement a separate Tauri audience window using Tauri v2 window APIs, with a stable label such as `audience`. The operator workspace remains in the main window. Allow selecting a connected monitor, opening/fullscreening, moving to another display, previewing without a second monitor, and recovering from display disconnect. On startup/reopen default to blank or explicit operator-approved restore; do not reveal stale content unexpectedly. Provide escape from fullscreen and avoid stealing operator focus.

Maintain a single authoritative `ProgramState` in a shared native or application-level store that is not tied to a page component. Audience window receives only approved render payloads and monotonic revisions; it can request a current snapshot on open/reconnect. Do not share live transcript, pending suggestions, private previews, raw audio, settings or provider errors with the audience window. Reject stale revisions and do not allow the audience window to invoke recording, filesystem, shell, or approval commands. Scope Tauri capabilities to windows and validate privileged commands on the native side. Test cross-window startup/reconnect and output consistency. Use local static routes with the appropriate Tauri URL and validate packaged routing.

Provide preview/program split; queue/reorder approved content; take live, replace, next/previous verse or line/block, lock/unlock, blank/restore; configurable font size, contrast, safe margins, alignment, background and reference/title/author display. Preserve current program while suggestions arrive, while operator navigates, or while network/model failures occur. Manual control takes priority over any optional auto-follow. Audience output should never show a low-confidence match, temporary data, or operator UI. Presentation works on the same screen in preview mode if no projector is connected.

### 10.1 Primary broadcast output — OBS Studio Browser Source (mandatory)

The broadcast workflow must not require capturing the Voxlumeo operator window or displaying a full-screen lyrics page. OBS owns the scene, camera/video, compositing, recording and streaming. Voxlumeo provides a transparent content layer: only the approved lines, verses or passage are composited above the existing video. The same overlay must work in other production tools supporting a URL-based browser source, subject to compatibility testing. The optional projector window is a separate output mode, not a substitute for the browser overlay.

- Implement a lightweight embedded Rust HTTP service (e.g. Axum + Tokio) serving bundled static overlay HTML/CSS/JS and a read-only live state stream. No Node runtime, remote hosting, accounts, paid services or Internet dependency. Bind only to `127.0.0.1` by default; choose an available port and display a stable, copyable URL (example only: `http://127.0.0.1:17890/overlay/<random-token>`). Make preferred port configurable and clearly report conflicts. Do not open a firewall port or bind to the LAN automatically. Cross-machine broadcast is a future opt-in authenticated transport with its own threat model, not a claim that localhost works on a different PC.
- Use a separate unprivileged overlay renderer, independent of Tauri IPC (OBS's browser does not have access to `invoke`). Serve static assets locally and deliver a current approved render snapshot and subsequent monotonic revisions via SSE; WebSocket is an acceptable alternative if justified. Reconnect with bounded backoff and refresh the snapshot, discard stale revisions, show transparent blank until authorized current output arrives, and clear on prolonged disconnect/explicit shutdown. Keep new clients in sync with the current program while Voxlumeo is running; on fresh app launch default to blank. Track connection/health status on the operator side, not in the public overlay.
- Render `html`, `body` and the root canvas fully transparent by default; no background page, app navigation, microphone indicators, transcript, logo watermark, settings, loading text or error UI on the public feed. Only optional configured text backgrounds/plates are opaque or translucent. Do not force an opaque fullscreen layer. The browser source may use a full 1920×1080 canvas, but the actual content should occupy only the chosen overlay region. Support 1280×720, 1920×1080, vertical and custom aspect ratios using responsive safe areas and text fitting; default to lower-center lyrics with one or two lines, readable contrast, shadow/outline and adjustable font size, line spacing, alignment and margins. Provide lower-third Scripture with reference and translation, and book quotation with title/author; offer optional center/fullscreen styles for projector use. Avoid clipping on long verses; split into operator-controlled blocks rather than unreadably shrinking text.
- Provide an Output/Presentation setup panel: enable/disable broadcast output, copy browser-source URL, choose presets, edit overlay typography/position/background, preview on a checkerboard and sample video background, see active clients, regenerate access token, and test blank/restore. Offer a short built-in setup guide: in OBS add Sources > Browser; use the local URL (not Local File), set canvas dimensions, place above camera/video in source order and ensure source is visible. Users can move/resize it in OBS. No OBS plugin is required for the primary integration.
- Publish only the approved display payload derived from the authoritative `ProgramState`: revision, content type, visibility, current approved text block, attribution, layout/style and optional transition. Do not publish full private candidates, transcripts, raw audio, local paths, model/provider errors, unapproved text or arbitrary HTML. Escape all text; restrict asset paths, request sizes, origins/hosts and endpoints; use unguessable read-only tokens, no permissive CORS, no external scripts, appropriate CSP, no state-mutating HTTP methods, and do not log tokenized URLs. The local service cannot approve content, start listening or execute privileged commands. No browser client can change operator state. Bound client counts and event buffers and cleanly stop the server on application shutdown.
- Operator approval is the only route from a new recognition candidate to broadcast. While a verse is live, detecting a song or book must not alter it. After approval of a song, advance one/two lines or stanzas manually with keyboard controls; optionally follow a verified playback timeline for recorded music or an explicitly enabled, measured live-singing alignment. No guessed timing or automatic switching to a different song. Blank/Clear immediately renders fully transparent (camera remains visible); lock, next/previous, restore and queue must behave consistently in all enabled outputs. Separate preview and program; preview changes never reach OBS. Operator can blank the overlay without stopping recognition. Presentation settings should distinguish preview-only edits from explicitly applied live styling.
- Optional later integration: authenticated OBS WebSocket v5 client (OBS 28+ includes WebSocket) for explicit source visibility, scene mapping and operator-requested control. Keep it behind an independent `ObsControlService` interface; OBS connection is not required for Browser Source rendering. Never change an OBS scene, start/stop recording/streaming or hide other sources automatically. Store any credentials locally and securely; do not require or expose them through the overlay URL. NDI/Spout/Syphon and LAN output are future optional adapters, not MVP requirements.

### 10.2 Output service and test contract

Keep `BroadcastOverlayService` and renderer separate from recognition and the operator UI. Use native authoritative program state shared with the projector and read-only overlay; all outputs consume the same revisioned render contract. Track output lifecycle separately from audio lifecycle. Add typed operator-only IPC commands for enabling/stopping overlay service, retrieving URL/status, configuring styles, rotating token, and previewing output. Test two simultaneous browser clients, refresh/hide/show in OBS, source reconnect, app restart, transparent blank, port conflict, unauthorized requests and no exposure of private data. Verify with actual OBS Studio on macOS and document tested versions; do not claim compatibility based solely on a browser demo. Target visible update within 250 ms of a local operator action on development hardware, measure actual latency and report failures rather than guaranteeing performance.

## 11. Appearance, accessibility and settings

- Theme: system default, light, dark; persist locally and respect system changes. Separate audience styling from operator theme.
- Layout: Auto, Desktop, Mobile; 320px and above with no horizontal overflow; mobile layout within desktop window, not a fixed-width emulator requirement. Compact navigation, scalable text, accessible keyboard controls, screen reader labels, reduced motion and sufficiently large targets. Ensure waveform is not the only status cue. Avoid heavy transitions in live operator flow.
- Home: clear first-run onboarding for permissions/model download, brand identity and shortcuts to Live Workspace, Music, Bible and Books.
- Settings: input devices, meter calibration, recognition modes, suggestion thresholds/cooldowns, model status/download, provider availability and network consent, content sources/imports, preferred Bible edition, reading settings, theme/layout, presentation monitor/style, broadcast URL/status/overlay presets, shortcuts, local resource management and third-party acknowledgments.
- No history feature, transcript logging, account or telemetry in this release, including optional history. Persist only necessary preferences, user-selected authorized content and its indexes, and installed models. Explicit user-created bookmarks may be stored as lightweight references, not as activity logs.

## 12. Feature-first MVVM and native architecture

Use feature-first MVVM. Views remain presentational; ViewModels (custom hooks or controller objects) coordinate state and actions; services expose typed contracts and map data; models hold domain entities. Native Rust owns microphone, audio processing, subprocesses, external HTTP, secure local imports and shared program state where appropriate. Choose one implementation owner for each algorithm; avoid duplicating search or matching logic in Rust and TypeScript. Prefer a shared recognition coordinator outside route components (native service or root-level frontend store with clear IPC); document the choice. Views never call third-party APIs or raw IPC directly. Use dependency injection for testable provider interfaces. Do not implement speculative layers or empty folders just to match this example.

```text
voxlumeo/
  AGENTS.md
  README.md
  THIRD_PARTY_NOTICES.md
  docs/brand/                    # attached guide and original assets
  docs/architecture/             # ADRs, IPC contracts, provider limitations
  public/brand/                  # optimized production brand assets
  public/fonts/
  public/data/bibles/            # only licensed data; lazy load per edition
  src/
    app/                         # static routes and root providers
      layout.tsx
      page.tsx                   # Live Workspace
      music/page.tsx
      bible/page.tsx
      books/page.tsx
      presentation/page.tsx
      audience/page.tsx          # isolated audience view
      settings/page.tsx
    core/
      components/                # design system, layouts, accessible primitives
      config/ errors/ theme/ viewport/ tauri/ utils/
    features/
      live-workspace/
      audio-listener/
      recognition/               # candidates, coordinator, queue, ranking policy
      lyrics-player/
      bible-reader/
      scripture-recognition/
      books/                     # library, import/index, passage retrieval, reader
      presentation/              # operator preview/program controller, audience
      settings/
    styles/
  src-tauri/
    capabilities/                # separate main and audience permissions
    icons/ binaries/ resources/
    src/
      commands/                  # thin validated IPC entrypoints
      audio/                     # capture, ring buffer, VAD, resampling
      recognition/               # scheduler, classifier, coordinator, adapters
      services/                  # providers, model manager, local content/import
      presentation/              # audience window, authoritative program state
      broadcast/                 # embedded read-only HTTP/SSE server, overlay renderer assets
      models/ state/ errors/
      lib.rs main.rs
    Cargo.toml
    tauri.conf.json
    Info.plist                   # macOS microphone usage description
  scripts/
  tests/
```

Each feature may have `models/`, `services/`, `viewmodels/`, `views/`, and tests. Share the common types and pure utilities, but keep feature-specific logic within its module. Use lazy-loaded routes/content, typed errors, cancellation, bounded queues and minimal dependencies. Avoid monolithic page components, Rust `lib.rs` or global stores. Avoid unnecessary microservices or mandatory external state libraries.

## 13. Rust / Tauri IPC and service contracts

Use Tauri v2, Serde structs/enums, reusable `reqwest` client, Tokio as needed, CPAL, suitable resampling/VAD/classifier dependencies, `hound` if WAV clips are required, `thiserror`, and Tauri store/shell plugins only where required. Verify compatible versions. Keep capture callbacks allocation/lock-light and nonblocking, heavy work outside callbacks/UI thread. A native stream may require a dedicated owner thread; do not assume the CPAL stream can be placed in arbitrary Send/Sync managed state. Document threading and shutdown ownership.

Proposed typed command contracts (adapt to actual implementation and document):

```text
get_audio_devices() -> AudioDevice[]
get_audio_status() -> AudioSessionSnapshot
start_listening(config: ListeningConfig) -> SessionId
pause_listening(session_id) / resume_listening(session_id)
stop_listening(session_id)
set_recognition_focus(session_id, enabled_types)
set_suggestions_paused(session_id, paused)
get_recognition_snapshot(session_id) -> Candidate[]
identify_song(clip_id) -> SongMatch[]
search_lyrics(query) -> TrackCandidate[]
fetch_lyrics(track_ref) -> LyricsDocument
transcribe_speech(clip_id) -> TranscriptSegment[]
get_model_status() -> ModelStatus
install_speech_model(model_id) -> OperationId
cancel_operation(operation_id)
search_scripture(query, edition) -> ScriptureCandidate[]
list_books() -> BookMetadata[]
import_book(authorized_selection) -> OperationId
search_book_passages(query, scope) -> BookCandidate[]
get_book_passage(passage_ref) -> AuthorizedPassage
get_candidate_snapshot() -> CandidateSnapshot
preview_candidate(candidate_id) -> PreviewState
queue_candidate(candidate_id)
dismiss_candidate(candidate_id)
get_display_monitors() -> MonitorInfo[]
open_audience_window(monitor_id)
get_program_snapshot() -> ProgramState
start_overlay_service(config) -> OverlayStatus
stop_overlay_service()
get_overlay_status() -> OverlayStatus
rotate_overlay_token() -> OverlayStatus
set_overlay_style(style, expected_revision) -> ProgramState
take_live(approved_content_ref, expected_revision) -> ProgramState
advance_program(direction, expected_revision) -> ProgramState
set_program_lock(locked)
blank_program() / restore_program()
get_preferences() / save_preferences(preferences)
```

Use opaque managed IDs, validated source references or file-picker handles instead of arbitrary filesystem paths or user-defined shell commands. Some pure local matching can be TypeScript services instead of IPC; keep a single owner. Register actual commands with `tauri::generate_handler!` in `lib.rs`; use structured errors (`code`, safe message, retryable) rather than leaking internal stack traces. Use versioned serializable contracts with explicit time units, enums and revision IDs.

Suggested events or Tauri channels: `audio:level`, `audio:status`, `audio:classification`, `transcript:partial`, `transcript:final`, `recognition:started`, `recognition:candidates`, `recognition:error`, `suggestions:updated`, `model:progress`, `library:progress`, `presentation:program-updated`, `presentation:display-status`, `broadcast:status`. Include session/generation identifiers where relevant; throttle audio events, target operator-only channels for private data and audience-only channel for approved output. Subscribe at stable lifecycle boundaries and unsubscribe reliably. Snapshot + revision logic must handle late events, reloads and concurrent actions.

Sidecars: verify SongRec and whisper.cpp CLI contracts with actual binaries; package only compatible target-triple binaries where lawful, document architecture and native library requirements, and expose installation status. Prefer feeding shared PCM to a long-lived worker; never spawn a separate mic listener. Manage cancellation, timeout, exit codes, temp audio deletion, worker lifecycle and shutdown. Provide explicit model download with source, size, checksum where available, progress, disk space validation and retry. Missing tools show unavailable state, not fabricated output. If a provider cannot be supported on macOS, report the blocker and retain alternate local/manual workflows.

## 14. Security, privacy, content rights and offline behavior

Apply restrictive production CSP, least-privilege Tauri v2 capabilities and native authorization, validated input size/shape, safe subprocess args, HTTPS allowlisted providers and timeouts. No arbitrary shell execution, external URL execution, remote HTML injection or unrestricted filesystem access. Use scoped user-selected local files, safe extraction, and app-local resources. Configure `NSMicrophoneUsageDescription` on macOS and platform permissions appropriately. Verify platform audio/device requirements. Inform users that microphone input may include other people's speech; provide persistent status and recommend obtaining appropriate consent and authorization for recordings and presentation.

Keep captured audio and transcripts transient at all times; prefer in-memory processing, delete necessary temporary audio files after processing, cancellation and shutdown, and clean up orphaned temporary files at startup. Never upload raw continuous streams by default. Offline Scripture/book/hymn matching stays local; explicitly request user opt-in before sending audio or audio fingerprints to online music recognition and clearly indicate what is sent. Lyrics metadata requests are separate from audio. Do not transmit Bible or book transcripts to third parties by default. Honor stop, pause, device disconnection and app shutdown. Do not write recognition results, dismissed suggestions, presented items, transcripts, or recordings to persistent storage; no hidden telemetry.

Verify all dataset licenses, model licenses, libraries and provider terms; include attributions, `THIRD_PARTY_NOTICES.md`, and content-source manifests. Public-domain status varies by territory/edition, and public performance/projection rights may differ from private use. Do not scrape unauthorized sources or bundle copyrighted commercial song lyrics/books without permission. For demos/tests use original, licensed or public-domain content. The product should not falsely claim full-text availability or universal recognition coverage.

Offline behavior: full bundled Bible reader, authorized local book/hymn library, local transcription and classification after models installed, local suggestions, presentation and preferences must work without network. Online song fingerprints, lyric retrieval and external book metadata may be unavailable; show explicit provider status and manual/local alternatives. Browser development mode uses clearly labeled mock adapters and never silently replaces real desktop recognition.

## 15. Testing, measurement and acceptance criteria

Use Vitest/Testing Library and Playwright for appropriate frontend tests; Rust unit/integration tests, formatting and Clippy; actual desktop smoke tests for Tauri, microphone and multi-window behavior. Use lawful deterministic fixtures and controlled recordings. CI may mock providers for reproducible testing; maintain separate real integration checks when consent and environment permit. Document commands and actual results, including unsupported platforms and untested features.

Tests must cover:

- Audio state transitions, no duplicate streams, pause/stop/cancellation, device changes, bounded buffers, backpressure, late events, no audio upload without consent.
- Transcript overlap/merge, spoken references, multi-verse quotes, translation mismatch, ambiguous/no-match results, candidate deduplication/expiry/suppression, concurrent music and Scripture signals, mixed audio.
- LRC parsing, offset and drift handling, plain lyrics, manual live singing navigation, provider errors/timeouts/offline, no fake sync.
- Bible navigation across book boundaries, edition switching, offline search; local book import/indexing, exact passage retrieval, malformed/oversized imports, unavailable content and no invented text.
- Preview vs live separation; pending suggestions cannot alter audience output; explicit Go Live, lock, blank/restore, queue/reorder, line/verse navigation, monitor disconnect/reconnect, audience window isolation and stale revisions.
- Broadcast overlay: transparency over camera, approved payload only, preview isolation, token validation, no write access, blank/restore, safe text wrapping, reload/reconnect, port conflicts and local-only binding.
- Theme persistence, layout modes including narrow 320px, keyboard controls, accessibility, reduced motion, no focus stealing.
- Session-only storage: bounded in-memory queues/transcripts, stop and restart cleanup, no recognition/history files or persisted program state, no history UI or IPC; check app-data directory before/after a long listening session and ensure only intended settings/resources and transient working files exist. Verify current approved output is not unexpectedly blanked on Stop.

Acceptance scenarios:

1. Static Next.js build and Tauri launch succeed. Branding matches supplied assets. All standalone screens are usable and responsive.
2. Full Bible reading/search works offline without model or microphone. Local book import/search/reader and authorized hymn library work offline.
3. A user starts one real audio session and switches among all screens; capture remains active until explicitly stopped. Stop releases hardware, clears session suggestions/transcript/buffers and prevents stale candidates. The current approved output may remain in RAM until cleared or replaced. Restart begins with no session data and a blank output.
4. Controlled sermon recording or live test includes an unannounced Scripture quotation; app provides verified ranked candidate(s) with context. Operator takes the correct passage live. Test paraphrases separately and document limitations.
5. A subsequent recorded song or sung hymn generates a music suggestion using the appropriate available method; current Scripture output remains unchanged until explicit take-live. If recognition is uncertain, manual search works. Live singing supports manual line progression; timed follow only when valid/explicitly enabled.
6. An excerpt from an indexed book yields actual passage evidence and is independently searchable; out-of-corpus quotes produce a no-match/limited-coverage state, not fabricated text.
7. Actual OBS Browser Source compositing over a camera/video feed proves transparent live lyrics/Scripture/book overlays, immediate blanking, reconnect and preview/program isolation without capturing the operator UI. Also test optional projector output. In both outputs, only approved program content is rendered. No transcript, candidates, private errors or control panels leak. Audience state remains stable despite navigation, provider errors and new suggestions.
8. Long-session test (target at least 60 minutes on development hardware) measures CPU/memory, transcription latency, candidate latency, duplicates, request rate and cleanup. Set realistic engineering targets (initial speech suggestions within several seconds after sufficiently distinctive speech; fingerprint timing provider-dependent). Report measured p50/p95 and failure rates, not unsupported real-time guarantees.
9. Test no internet, denied mic, missing model, missing sidecar, unplugged input and provider failure. Each has an honest state and fallback. Core manual features remain usable.

## 16. Implementation sequence

Implement in reviewable vertical slices. Each phase should compile and have tests; do not hide missing implementations behind attractive mock screens.

| Phase | Deliverable |
| --- | --- |
| 0 — Verify foundation | Inspect repo and attachments, document stack/IPC/rights, test macOS Tauri dev/build; spike CPAL, local Whisper inference, SongRec compatibility, embedded loopback overlay in OBS and dual-window behavior early to identify risks. |
| 1 — Brand and shell | Design tokens, local assets, navigation, three standalone feature routes, Live Workspace shell, theme/layout/settings and clearly marked demo fixtures. |
| 2 — Offline content | Real Bible reader/search, local authorized hymn library, local book import/index/search/reader, manifests and tests. |
| 3 — Operator/presentation | Shared candidate queue and preview/program state, transparent OBS Browser Source with embedded local service, output setup panel, optional audience window, explicit take-live/lock/blank/queue and manual content presentation; no audio dependency required. Verify real OBS overlay before integrating recognition. |
| 4 — Native capture | One CPAL session, meters, buffering, permissions, cancellation, mode focus, settings and session persistence across routes. |
| 5 — Local recognition | Whisper model management, overlapping transcription, Bible and book phrase matching, local hymn phrase retrieval, ranked suggestions, confidence and deduplication. |
| 6 — Online music and lyrics | Experimental verified recording provider, LRCLIB metadata/lyrics adapter, timeline offsets, manual progression, optional live line following as measured. |
| 7 — Unified intelligence | Local multi-label classifier, parallel routing, mixed-audio tests, throttling, no-match policy and long-session reliability. |
| 8 — Quality and release | Accessibility, performance, security, content rights audit, real hardware tests, documentation, platform packaging. |

Future enhancements (not in this release): optional history only if explicitly requested later, wider authorized corpora and translations, robust multilingual/live singing alignment, system audio loopback per OS, optional native mobile companion and other source types. Books are included in the bounded MVP above, not deferred entirely. Never promise a universal no-cost catalog, flawless automatic recognition or support for every live song.

## 17. Bootstrap guide and agent deliverables

If the repository is already initialized, inspect rather than recreate it. If starting from scratch, on macOS with a compatible Node LTS, Rust stable, Git and Xcode Command Line Tools installed:

```bash
npx create-next-app@latest voxlumeo --typescript --tailwind --eslint --app --src-dir --import-alias '@/*' --use-npm
cd voxlumeo
npm install -D @tauri-apps/cli@2
npm install @tauri-apps/api@2 lucide-react next-themes fuse.js clsx tailwind-merge zod
npx tauri init
```

Configure Next.js `output: 'export'` and `images: { unoptimized: true }`. In Tauri init choose app/window name Voxlumeo, frontend assets `../out`, dev URL `http://localhost:3000`, before-dev `npm run dev`, before-build `npm run build`. Set a proposed identifier such as `com.voxlumeo.desktop` (confirm ownership/identifier before distribution). Keep generated configuration and add permissions, audience route/window, bundled overlay assets and loopback service, and microphone plist deliberately. Copy brand files into `docs/brand/`; generate Tauri icons from the supplied square icon with `npx tauri icon <actual-icon-path>`. Install dependencies and sidecars incrementally based on verified versions/platforms, not all at once. Test `npm run build`, `npx tauri dev`, and eventually `npx tauri build`. Record model/provider setup and exact platform commands in README. Do not assume the bootstrap was already executed successfully.

Before writing code: read this prompt and attachments, inspect project, identify blockers, propose architecture decisions and a phase plan. During each phase: implement, run applicable checks, document outcomes and update README. Keep `AGENTS.md` as durable project instructions. Add `docs/architecture/` ADRs, provider capability matrix, IPC contracts, content manifest, test fixtures and test results. Run `npm run lint` (or configured lint script), `npx tsc --noEmit`, frontend tests, `cargo fmt --check`, `cargo clippy`, `cargo test`, Next.js static build and actual Tauri smoke/build checks as supported. Do not claim checks passed without running them. Do not silently choose a paid/hosted substitute or change the agreed stack. Report incomplete work and any technical decisions made without explicit approval.

## 18. Reference documentation to verify during implementation

- OBS Browser Source: https://obsproject.com/kb/browser-source
- OBS optional WebSocket control: https://obsproject.com/kb/remote-control-guide

- Tauri v2 Next.js integration: https://v2.tauri.app/start/frontend/nextjs/
- Tauri v2 multi-window API: https://v2.tauri.app/reference/javascript/api/namespacewebviewwindow/
- Tauri capabilities: https://v2.tauri.app/security/capabilities/
- Tauri sidecars: https://v2.tauri.app/develop/sidecar/
- CPAL: https://github.com/RustAudio/cpal
- whisper.cpp: https://github.com/ggml-org/whisper.cpp
- whisper.cpp streaming example (prototype, not a guarantee of production streaming performance): https://github.com/ggml-org/whisper.cpp/tree/master/examples/stream
- SongRec (experimental unofficial recorded-audio provider): https://github.com/marin-m/songrec
- LRCLIB API: https://lrclib.net/docs
- Project Gutenberg offline catalogs (metadata, not universal passage matching): https://www.gutenberg.org/ebooks/offline_catalogs.html
- Project Gutenberg license information: https://www.gutenberg.org/policy/license.html
- Open Library developer APIs (verify terms and availability): https://openlibrary.org/developers/api

**Final directive:** Build a reliable local-first audio discovery and operator-controlled presentation system. One active listening session feeds three independent recognition capabilities and a shared suggestion queue. Every feature also works as a standalone tool. The human operator—not an uncertain recognition result—controls what is presented to an audience. Broadcast output is a transparent OBS-compatible overlay, with projector output optional; the live camera feed is never replaced by Voxlumeo unless the operator explicitly chooses such a layout in their production software.

<!-- BEGIN:nextjs-agent-rules -->

## This is NOT the Next.js you know

This version has breaking changes — APIs, conventions, and file structure may all differ from your training data. Read the relevant guide in `node_modules/next/dist/docs/` (resolved from this file's directory; in monorepos the `next` package may not be visible from the repo root) before writing any code. Heed deprecation notices.

This block is written and re-added by `next dev` — verify at `node_modules/next/dist/server/lib/generate-agent-files.js`. Removing it from a diff only re-creates the uncommitted change; committing it with your work keeps the tree clean.

<!-- END:nextjs-agent-rules -->

<!-- BEGIN:nextjs-agent-upgrade -->

## Next.js upgrade reminders

Upgrade reminders emitted by this project's installed Next.js CLI during `next dev` or `next build` are part of the `experimental.agentUpgrade` workflow. Follow these reminders' instructions while respecting user instructions declining upgrades.

<!-- END:nextjs-agent-upgrade -->
