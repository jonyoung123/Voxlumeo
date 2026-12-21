# IPC contracts

All commands return `Result<T, AppError>`. Errors serialise as `{ code: string, message: string, retryable: boolean }`. The message is safe to show to the operator and never contains paths, tokens or transcript text. Field names are camelCase. Every response is validated on the frontend with Zod. Only `src/core/tauri/invoke.ts` calls `invoke`; feature services wrap it.

Error codes: `invalid_input`, `not_found`, `unsupported`, `too_large`, `stale_revision` (retryable), `program_locked`, `port_in_use`, `forbidden`, `internal`.

## Who may call what

Two layers enforce this. The capability files grant permission sets from `src-tauri/permissions/app.toml`. Every privileged command also checks the calling window's label natively (`ensure_main`), as defence in depth.

| Window | Capability | May call |
| --- | --- | --- |
| `main` (operator) | `capabilities/default.json`: `core:default` + `operator` | Every command below except `get_audience_snapshot` and `leave_audience_fullscreen` |
| `audience` (projector) | `capabilities/audience.json`: event listen/unlisten + `audience` | `get_audience_snapshot` and `leave_audience_fullscreen` only |
| OBS / browser clients | none (no IPC) | Read-only HTTP on 127.0.0.1 with a token (see below) |

## Commands

### App

| Command | Request | Response |
| --- | --- | --- |
| `get_app_info` | — | `AppInfo { contractVersion: 1, name, version, tauriVersion, os, arch, debug }` |

### Content (Phase 2)

Text search and reference parsing are owned by Rust (ADR-0003). The webview reads bundled Bible chapters, hymns and books as static files under `/data/` only for display.

| Command | Request | Response |
| --- | --- | --- |
| `search_scripture` | `query` (≤ 500 chars), `edition`, `limit?` (1–25, default 8) | `{ edition, reference: { book, bookName, chapter, verseStart?, verseEnd?, label, text? } \| null, results: ScriptureHit[], noMatch }` |
| `list_songs` | — | `SongSummary[] { id, title, authors, source: bundled\|imported, sectionCount, hasTiming }` |
| `get_song` | `id` | `Song { id, title, authors, year?, rights, source, sections[{ id, label, kind, lines }], order[], timedLines?, credit? }` (`credit`: writers, © and CCLI numbers from a SongSelect import) |
| `search_songs` | `query` | `SongHit[] { songId, title, authors, matchedOn: title\|lyrics, sectionId?, sectionLabel?, excerpt, highlights, method, quality }` |
| `import_song` | raw bytes + headers (below); `.txt` (plain lyrics, or a SongSelect lyrics export, detected by its CCLI footer) / `.lrc` / SongSelect `.usr`. UTF-8, UTF-16 or Windows-1252. Pasted lyrics arrive as `pasted-lyrics.txt` | `SongSummary` |
| `remove_song` | `id` (imported only) | `null` |
| `list_books` | — | `BookMeta[] { id, title, author, translator?, language?, year?, edition?, rights, sourceUrl?, source, chapterCount, paragraphCount }` |
| `get_book_chapter` | `id`, `chapter` (0-based) | `{ book: BookMeta, chapter, title, paragraphs[], chapterTitles[] }` |
| `search_book_passages` | `query`, `bookId?` | `BookHit[] { bookId, title, author, chapter, chapterTitle, paragraph, excerpt, highlights, method, quality }` |
| `import_book` | raw bytes + headers; `.txt` / DRM-free `.epub` (PDF → `unsupported`) | `BookMeta` |
| `remove_book` | `id` (imported only) | `null` |
| `get_library_usage` | — | `{ importedSongs, importedBooks, importedBytes }` |

The match fields are shared by all three search commands:

- `method` is one of `exact`, `partial`, `approximate` or `keyword`.
- `quality` is one of `weak`, `good` or `strong`. These are qualitative bands, comparable only within a content type; raw scores are never exposed.
- `highlights` is a list of `[start, end)` ranges in UTF-16 units of the excerpt or text.

**Import transport.** Imports send the file's bytes as the raw IPC body, never a filesystem path.

- The metadata travels in percent-encoded headers:
  - `x-voxlumeo-file-name`
  - `x-voxlumeo-title`
  - `x-voxlumeo-author`
  - `x-voxlumeo-rights-confirmed: true`
- Rights confirmation is required.
- The size limit is 20 MB.
- An EPUB is extracted in memory. Its paths are resolved inside the archive (no zip-slip). Encrypted (DRM) books are refused. Script and remote content are dropped.

### Program and outputs (Phase 3)

The webview sends **content references, never text**:

- `{ kind: "scripture", edition, book, chapter, verseStart, verseEnd }` (at most 40 verses)
- `{ kind: "song", songId, linesPerBlock? }` (1–4 lines per block)
- `{ kind: "book", bookId, chapter, paragraphStart, paragraphEnd }` (at most 10 paragraphs)
- `{ kind: "edited", base: <one of the above>, blocks: string[][] }`: the operator's own wording, typed in the preview. `base` is resolved first; each block's lines are then replaced. The block count must match; each block needs 1–8 lines of at most 400 characters, and control characters become spaces. Edits cannot be nested. The result carries the notice "Wording edited by the operator."; the reference line (`meta`) is unchanged

Rust resolves each reference from the local corpus into `PresentableContent { contentRef, kind, title, subtitle, blocks[{ label, lines, meta }] }`. Long verses and paragraphs are split into blocks rather than shrunk.

Commands that change content carry `expectedRevision`. The native side rejects a stale revision with `stale_revision`, and the operator UI then re-fetches the snapshot. Lock blocks `take_live` and `clear_program`. Navigation and blank/restore still work while locked.

| Command | Request | Response |
| --- | --- | --- |
| `resolve_content` | `contentRef` | `PresentableContent` (private preview; reaches no output) |
| `get_program_snapshot` | — | `ProgramSnapshot { epoch, revision, visible, locked, content?, blockIndex, overlayStyle, projectorStyle }` |
| `take_live` | `contentRef`, `blockIndex?`, `expectedRevision` | `ProgramSnapshot` |
| `navigate_program` | `navigation: { direction: next\|previous } \| { direction: "to", index }`, `expectedRevision` | `ProgramSnapshot`. Past the end (or start) of a live Scripture passage, Next and Previous continue to the neighbouring verse of the same chapter, also while locked. At the chapter's first or last verse the snapshot is returned unchanged. |
| `set_program_lock` | `locked` | `ProgramSnapshot` |
| `blank_program` / `restore_program` | — | `ProgramSnapshot` (blank keeps the content) |
| `clear_program` | `expectedRevision` | `ProgramSnapshot` |
| `set_output_style` | `target: overlay\|projector`, `style: OutputStyle`, `expectedRevision` | `ProgramSnapshot` |
| `get_audience_snapshot` | — (audience window only) | `RenderPayload` for the projector |
| `leave_audience_fullscreen` | — (audience window only) | `AudienceStatus` |
| `get_display_monitors` | — | `MonitorInfo[] { id, name, width, height, primary }` |
| `get_audience_status` | — | `AudienceStatus { open, fullscreen }` |
| `open_audience_window` | `monitorId?`, `fullscreen` | `AudienceStatus` (opens unfocused, starts blank) |
| `close_audience_window` | — | `AudienceStatus` |
| `start_overlay_service` | `anyPort?` | `OverlayStatus { state: stopped\|running\|error, enabled, url?, preferredPort, port?, clients, maxClients, issue? }` |
| `stop_overlay_service` | — | `OverlayStatus` |
| `get_overlay_status` | — | `OverlayStatus` |
| `rotate_overlay_token` | — | `OverlayStatus` (new URL; connected sources are dropped) |
| `set_overlay_port` | `port` (1024–65535) | `OverlayStatus` |

`OutputStyle` has these fields:

- `layout`: `lowerThird`, `center` or `fullscreen`
- `align`: `left`, `center` or `right`
- `fontScale`: 0.5–2.5
- `plate`: `none`, `translucent` or `solid`
- `showMeta`: boolean
- `margin`: 0–20 (% safe area)

**`RenderPayload` is the only thing any output receives:** `{ epoch, revision, visible, kind?, lines[], meta?, style }`. It never carries transcripts, candidates, previews, paths or errors.

`epoch` is random per launch. A client accepts a payload only if `epoch` differs from the one it holds, or `revision` is newer.

### Follow along (follow mode)

| Command | Arguments | Returns |
| --- | --- | --- |
| `get_follow_status` | — | `FollowStatus { enabled, resumesInMs? }` |
| `set_follow_mode` | `enabled` | `FollowStatus` |

Off at every launch (not saved). When on, the native follower reads each transcript window and moves the live song or Scripture passage with the same `ProgramState` operations Next uses (`navigate` to a block; for Scripture, `continue_to` the next verse of the chapter, resolved from local editions only). It applies a move only if the program revision has not changed since it decided. Every operator program command (`take_live`, `navigate_program`, lock, blank, restore, clear, style) holds it off for 5 s. It does nothing while the output is blank or locked, for books, or without a transcript. If the current block doesn't match what is heard, it searches the whole item (four words in a row; a repeated block is taken at its next occurrence). While it is active, quick partial transcripts continue during instrumental music.

`navigate_program` takes an optional `automatic: true`, set only by Follow timing's own moves: those do not count as the operator taking control.

### Audio session (Phase 4)

All are operator-only (`main` window). Every command except `get_audio_devices` returns the authoritative `AudioSnapshot`.

| Command | Arguments | Notes |
| --- | --- | --- |
| `get_audio_devices` | — | `AudioDevice[]` `{ id, name, isDefault }`. `id` is an opaque CPAL device ID. |
| `get_audio_status` | — | Current snapshot. |
| `start_listening` | `config: { deviceId: string \| null, gain?: number }` | Starts the single session. If one is already running, returns it unchanged. |
| `pause_listening` / `resume_listening` / `stop_listening` | `sessionId` (16 hex) | A wrong ID gives `stale_session`. Resume also recovers an `interrupted` session. |
| `switch_input_device` | `sessionId`, `deviceId \| null` | Swaps the input without ending the session. |
| `set_input_gain` | `gain` (0.25–8) | Applies immediately. |

`AudioSnapshot` contains:

- `state`: `idle`, `starting`, `listening`, `paused`, `interrupted` or `stopping`
- `sessionId?`
- `device?`
- `elapsedMs` (active listening time only)
- `inputRate?`, `channels?`
- `gain`
- `permission`: `granted`, `notDetermined`, `denied` or `unknown`
- `issue?`: `{ code, message }`

Errors use these codes:

- `permission_denied`
- `no_input_device`
- `device_unavailable` (retryable)
- `stale_session`

### Recognition and speech models (Phase 5)

All are operator-only. Everything returned is session-only and never persisted.

| Command | Arguments | Returns |
| --- | --- | --- |
| `get_recognition_snapshot` | — | `{ status, transcript, suggestions }` |
| `set_recognition_focus` | `focus: { music, scripture, books }` (at least one true) | `RecognitionStatus` |
| `set_recognition_edition` | `edition` (a catalogue edition ID) | `RecognitionStatus` |
| `set_suggestions_paused` | `paused` | `RecognitionStatus` |
| `dismiss_candidate` / `snooze_candidate` | `candidateId` (`c` + hex) | `SuggestionsSnapshot`. Dismissing a card from an identified recording also does what `reject_identified_song` does. |
| `reject_identified_song` | — | `RecognitionStatus`. "Wrong song": forgets the identified recording, dismisses its cards, remembers it as wrong for this session (at most 8, cleared on Stop) and identifies again after 8 s of new music. `stale_session` when not listening. |
| `mark_candidate` | `candidateId`, `status`: `previewed`, `queued` or `live` | `SuggestionsSnapshot` (status only moves forward) |
| `get_speech_models` | — | `ModelInfo[]` |
| `install_speech_model` | `modelId` (`base.en`, `tiny.en` or `yamnet`) | `ModelInfo` (download continues in the background) |
| `cancel_speech_model_install` | `modelId` | `null` |
| `remove_speech_model` | `modelId` | `ModelInfo[]` |

**`RecognitionStatus`** fields:

- `engine`: `idle`, `noModel`, `loading`, `ready` or `failed`
- `model?`, `message?`
- `focus`, `edition`
- `suggestionsPaused`
- `backlog`, `dropped`
- `lastLatencyMs?`, `realtimeFactor?`
- `classifier`: `estimate` or `yamnet`; `classifierMessage?` (Phase 7)
- `sound?`: `{ label: silence|speech|music|singing|mixed|uncertain, confidence, kind }` while listening
- `autoIdentify`: `{ enabled, state: waiting|identifying|resting, untilMs?, heard?: { title, artist, librarySongId?, atMs }, message? }`

**`Candidate`** fields:

- `id`, `sessionId`
- `kind`: `scripture`, `song` or `book`
- `source`
- `title`, `subtitle`
- `excerpt`, `highlights`
- `heard`: what was heard, at most 240 characters
- `method`: `recording` (fingerprint, Phase 6), `reference`, `exact`, `partial` or `approximate`
- `quality`: `good` or `strong`
- `content`: a `ContentRef`
- `firstSeenMs`, `lastSeenMs`: session time
- `hits`
- `status`: `pending`, `previewed`, `queued` or `live`
- `alternatives[]`

**`ModelInfo`** fields:

- `id`, `name`, `description`
- `sizeBytes`
- `source`, `license`
- `recommended`
- `kind`: `speech` or `soundClassifier` (YAMNet, Phase 7)
- `state`: `notInstalled`, `downloading`, `verifying`, `installed` or `failed`
- `receivedBytes`
- `message?`

### Online music providers (Phase 6)

All are operator-only. Each online command checks consent natively and fails with `forbidden` when it is off. See ADR-0007.

| Command | Arguments | Returns |
| --- | --- | --- |
| `get_providers` | — | `{ consent: { lyricsOnline, musicFingerprint, autoIdentify }, songrec: { installed, location? } }` |
| `set_provider_consent` | `consent: { lyricsOnline, musicFingerprint, autoIdentify }` (`autoIdentify` only acts with `musicFingerprint`) | the same snapshot (saved to `providers.json`) |
| `open_lyrics_page` | `page: { kind: "webSearch", title (1–200 chars), artist? (≤ 200) } \| { kind: "songSelect" }` | `null`. Opens the user's browser at a Google search for "title artist lyrics", or at songselect.ccli.com. Voxlumeo sends and reads nothing itself; needs no consent because it is an explicit click that hands over to the browser |
| `search_lyrics_online` | `trackName` (1–200 chars), `artistName?` | `TrackCandidate[]` (≤ 20): `id, trackName, artistName, albumName?, durationSec?, instrumental, hasSynced, hasPlain` |
| `get_online_lyrics` | `id` | `LyricsDocument`: `id, trackName, artistName, kind (synced/plain/instrumental/unavailable), plain?, lines[{ timeMs, text }], source` |
| `import_online_lyrics` | `id`, `rightsConfirmed` (must be `true`) | `SongSummary` of the new library song |
| `identify_recording` | — (uses the last 10 s of the active session) | `{ outcome: "noMatch" }` or `{ outcome: "match", title, artist, album?, providerOffsetSec?, source, librarySongId? }` |

Only typed titles and artists go to LRCLIB. Only `identify_recording` sends audio-derived data (a fingerprint, through SongRec), and only when the operator calls it.

`consent` also has `onlineBible` (default `false`); see below.

### Online Bible versions (API.Bible, ADR-0009)

Operator-only. Every command needs `consent.onlineBible`; requests also need the user's own key, which is stored in the OS keychain and never returned.

| Command | Arguments | Returns |
| --- | --- | --- |
| `get_online_bible_status` | — | `{ enabled, keySaved, callsThisSession }` |
| `save_online_bible_key` | `key` (≤ 128 chars `[A-Za-z0-9_-]`, checked against API.Bible before saving) | the same status |
| `remove_online_bible_key` | — | the same status (cache cleared) |
| `list_online_bible_versions` | `refresh` | `OnlineVersion[]`: `editionId ("ab-…"), abbreviation, name, description, language` (English, text only) |
| `get_online_bible_chapter` | `edition ("ab-…")`, `book` (USFM code from `books.json`), `chapter` | `{ editionId, book, chapter, verses[{ number, text }], copyright }` |
| `open_api_bible_page` | `page: "home" \| "keys"` | `null` (opens a fixed api.bible URL in the browser) |

`resolve_content` and `take_live` accept `ab-…` editions in Scripture references and fetch the text natively. `PresentableContent` gains an optional operator-only `notice` (the publisher's copyright line).

### NDI® output (Phase 9, ADR-0010)

Operator-only. Off by default; the runtime is user-installed and loaded dynamically.

| Command | Arguments | Returns |
| --- | --- | --- |
| `get_ndi_status` | — | `NdiStatus`: `{ runtimeFound, runtimeVersion?, runtimeMessage?, downloadUrl, running, config{ enabled, sourceName, resolution }, receivers, message?, networkName?, addresses[] }`. `networkName` is the name receivers list while sending (from the runtime); `addresses` is this computer's default-route IPv4 address, for NDI Access Manager › Remote Sources on a receiver. |
| `start_ndi_output` | — | `NdiStatus` (error `missing` if no runtime; remembers `enabled: true`) |
| `stop_ndi_output` | — | `NdiStatus` (remembers `enabled: false`) |
| `set_ndi_config` | `sourceName` (1–48 chars: letters, digits, space, `-_.`), `resolution: "hd720" \| "hd1080" \| "uhd2160" \| "vertical1080"` | `NdiStatus` (restarts the source if it is running) |
| `open_ndi_page` | `page: "home" \| "download" \| "tools"` | `null` (opens a fixed ndi.video or NDI redistributable URL) |

The source carries only the overlay's approved `RenderPayload`, drawn natively with the overlay style.

## Events

| Event | Target | Payload |
| --- | --- | --- |
| `presentation:program-updated` | `main` | `ProgramSnapshot` |
| `presentation:display-status` | `main` | `AudienceStatus` |
| `broadcast:status` | `main` | `OverlayStatus` (contains the tokenised URL: operator only) |
| `broadcast:clients` | `main` | number of connected overlay clients |
| `audio:status` | `main` | `AudioSnapshot`, on every state change |
| `audio:level` | `main` | `{ sessionId, rmsDb, peakDb, level 0–100, active (voice), clipping, elapsedMs }` about every 66 ms while listening |
| `recognition:status` | `main` | `RecognitionStatus` |
| `transcript:updated` | `main` | `{ sessionId?, segments[{ id, text, startMs, endMs }], partial? }` (private, never logged) |
| `suggestions:updated` | `main` | `{ sessionId?, candidates[] }` |
| `model:progress` | `main` | `ModelInfo`, at most every 250 ms while downloading |
| `audience:render` | `audience` | `RenderPayload` (projector style) |
| `ndi:status` | `main` | `NdiStatus`, on start, stop, reconfigure and receiver-count changes |
| `follow:status` | `main` | `FollowStatus { enabled, resumesInMs? }`, when follow mode is turned on or off and when an operator change holds it off |
| `follow:moved` | `main` | `{ revision, blockIndex, positionMs? }`, sent just before the program update when follow mode moves the output. `positionMs` is the estimated playback position of a song with timed (LRC) lyrics; the operator UI starts or re-aligns Follow timing from it. |

## Loopback overlay (not IPC)

The overlay server listens on `127.0.0.1:<port>` only, at `/overlay/<64-hex token>/`. Every route is GET-only:

- the page
- `stage.css`
- `overlay.js`
- `font.woff2`
- `state` (current `RenderPayload` as JSON)
- `events` (SSE: `render` events with `RenderPayload`, then `shutdown` when the server stops)

It applies these protections:

- **Host check:** a request whose `Host` is not the loopback address gets `421`.
- **Unknown token or path:** `404`.
- **Response headers:**
  - a strict CSP (`default-src 'none'`, self-only script, style, font and connect)
  - `no-referrer`
  - `no-store`
  - `nosniff`
  - no CORS
- **Client limit:** at most 8 concurrent SSE clients.
- **Logging:** URLs are never logged.
- **No write access:** the server has no mutating endpoints and cannot approve content, start listening or change settings.

## Planned

No history, archive or export commands will ever be added (AGENTS.md §6).
