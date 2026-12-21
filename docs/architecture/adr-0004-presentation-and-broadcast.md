# ADR-0004: Program state, outputs and the OBS overlay

**Status:** Accepted (Phase 3, 2026-12-16). **Not yet verified in real OBS Studio or with a physical second display.**

## Context

AGENTS.md §10 sets these requirements:

- One authoritative program, with private preview.
- Explicit take-live.
- Lock, blank and restore.
- A transparent OBS Browser Source as the primary output, plus an optional projector window.
- No output may ever show unapproved or private data.

## Decisions

### 1. Rust owns `ProgramState`

`src-tauri/src/presentation/program.rs` holds:

- the content (resolved from a `ContentRef`)
- the block index
- visible, locked
- one `OutputStyle` per output
- a monotonic `revision` and a random per-launch `epoch`

Changes are pure functions on that state, which keeps them unit-testable:

- **Take:** replaces the content; refused while locked.
- **Navigate:** next/previous/to; allowed while locked.
- **Blank/restore:** blank keeps the content; allowed while locked.
- **Clear:** refused while locked.
- **Style:** sets one output's style.

Content-changing calls must carry the revision the operator saw. A stale one returns `stale_revision`, so two quick actions cannot silently overwrite each other.

Startup is always blank. Nothing is read from disk, so presented content is never restored (AGENTS.md §6).

### 2. Text comes from the corpus, never the webview

The operator UI sends `ContentRef`s. Rust resolves them from the local corpus into blocks:

- Scripture: one verse per block, split above 240 characters.
- Songs: 1–4 lines per block, following the arrangement order.
- Books: one paragraph per block, split above 320 characters, at most 10 paragraphs.

Unindexed or invented text therefore cannot reach an output.

### 3. One render contract for every output

`RenderPayload { epoch, revision, visible, kind, lines, meta, style }` is the only data any output receives. It is published in two ways:

- to the projector window as a targeted event (`audience:render`)
- to the overlay through a `tokio::sync::watch` channel

The React `StageRenderer` (operator monitors, projector) and the overlay's vanilla `overlay.js` share `src/styles/stage.css`. Rust embeds that file with `include_str!`, so the monitors match the broadcast.

### 4. The overlay is a small Axum server on loopback

The full contract is in ipc-contracts.md. In summary:

- It binds `127.0.0.1` only.
- The preferred port is 17890, or any free port on request, which then becomes the saved port.
- Each URL carries a 64-hex token.
- All routes are GET-only, with a Host check, a strict CSP and no CORS. URLs are never logged.
- It serves at most 8 SSE clients.
- On stop it sends `shutdown` and the client clears.
- The client clears after 5 s disconnected and reconnects with backoff up to 30 s.
- It renders text with `textContent` only.
- `html`, `body` and the stage are transparent. Blank renders nothing.

The enabled flag, port and token are saved in `app_config_dir/broadcast.json`. This keeps the OBS URL stable, and the overlay restarts at launch if it was on.

The saved file holds no content. If the OS random source fails, the server refuses to start rather than use a predictable token.

### 5. The projector window is isolated by capability and by label

The window has label `audience` and loads the `/audience` route, outside the operator shell. It opens unfocused and starts blank.

Its capability grants only:

- event listen/unlisten
- `get_audience_snapshot`
- `leave_audience_fullscreen` (Esc)

Every operator command also checks natively that it was called from `main`. Closing the projector window changes nothing else. Closing the main window exits the app.

### 6. Operator UI

Root-level stores (`presentationStore.ts`) mirror the native snapshot and reject stale revisions. They also hold the private preview and a bounded queue (at most 30 items, in memory only). They are synced once by `PresentationSync` in `AppProviders`.

Shortcuts are suppressed while typing. Those that change the audience output need a modifier:

| Action | Keys |
| --- | --- |
| Take live | Mod+Enter |
| Program next / previous | Alt+→ / Alt+← |
| Blank or restore | Alt+B |
| Lock | Alt+L |
| Preview next / previous | Alt+↓ / Alt+↑ |

Style edits are private drafts until the operator presses Apply.

## Consequences and open items

- **Must verify before Phase 5:** real OBS Studio Browser Source compositing, refresh, hide/show, two simultaneous sources, and latency against the 250 ms target. Also the projector on a physical second display, including disconnect.
- Monitor IDs are indexes into the current monitor list. If displays change between listing and opening, the wrong display may be chosen. The operator can refresh and re-open.
- LAN/remote output, OBS WebSocket control and NDI remain future, opt-in adapters.
