# ADR-0001 — Application architecture and ownership

- **Status:** Accepted (Phase 1)
- **Date:** 2026-12-16

## Context

Voxlumeo needs one shared, continuous audio session feeding three recognisers (music, Scripture, books). That session must survive route changes. Operator-controlled output must go to an OBS overlay and an optional projector. The packaged app has no Node runtime: Next.js is a static export and Tauri v2 provides native services.

## Decisions

### 1. Feature-first MVVM in the frontend

```
src/app/                 static routes only (thin pages) + root providers
src/core/                design system, config, keyboard, Tauri bridge, utils
src/features/<feature>/  models/ services/ viewmodels/ views/ (+ colocated tests)
```

- **Views** are presentational. They use view-model hooks and never call raw IPC or third-party APIs.
- **View models** are hooks that coordinate state and actions.
- **Services** hold typed contracts and adapters, such as storage or IPC wrappers.
- **Models** hold domain types and pure functions.
- Only `src/core/tauri/invoke.ts` calls `@tauri-apps/api` `invoke`. It validates every response with Zod and maps failures to `AppError`.

### 2. Routes and windows

- `src/app/layout.tsx` is the bare document: fonts, tokens and the pre-paint appearance script.
- `src/app/(workspace)/layout.tsx` mounts the operator providers and the persistent `AppShell`. All operator workspaces live in this route group, so the shell and its stores never remount on navigation.
- The future `src/app/audience/` route sits **outside** the group. It gets no operator shell, theme provider or stores, only the approved render payload (Phase 3).

### 3. State that must outlive routes

Module-scoped stores (`core/utils/createStore.ts` + `useSyncExternalStore`) hold root-level state. Examples are the recognition focus, the audio session mirror and the program summary. We use no external state library and no single global store. Each feature owns its store.

### 4. Single owner per concern

| Concern | Owner | Notes |
| --- | --- | --- |
| Microphone capture, ring buffer, VAD, classification | Rust `audio/` (Phase 4) | One CPAL stream on a dedicated owner thread |
| Transcription, recognition scheduling, candidate queue, dedup, expiry | Rust `recognition/` (Phase 5) | Session/generation IDs; late results dropped |
| Scripture, book and hymn text retrieval and ranking | Rust services (Phase 2) | Decision: Rust, so the recognition pipeline and manual search share **one** implementation. Fuse.js is used only for UI-local filtering of small in-memory lists, never as a second matcher. To be confirmed by a Phase 2 spike that measures index size and latency |
| Authoritative `ProgramState` (preview/program, lock, blank, revisions) | Rust `presentation/` (Phase 3) | Consumed by the main window, projector window and overlay server |
| OBS overlay HTTP/SSE server | Rust `broadcast/` (Phase 3) | Axum on `127.0.0.1`, read-only, token-scoped |
| External HTTP (LRCLIB, SongRec, metadata) | Rust `services/` | Reusable `reqwest` client, allowlisted, opt-in |
| Operator UI preferences (layout, text size, motion, onboarding) | Frontend, webview local storage | See ADR-0002 |
| Theme | `next-themes` (webview local storage) | Needs to apply before first paint |
| Native preferences (device, overlay port, providers) | Rust preferences file (Phase 3/4) | Added with the owning services |

The frontend currently holds *mirrors* of native state with honest initial values: listening stopped, output blank, overlay off, capture unavailable. When the native owners exist, these mirrors are fed by snapshot + revisioned events. The UI never simulates listening or recognition.

### 5. Native module layout (grows per phase)

`commands/` holds thin validated IPC entry points. `errors/` holds the user-safe `{code, message, retryable}` error type. `models/` holds versioned camelCase contracts. Planned modules are `audio/`, `recognition/`, `services/`, `presentation/`, `broadcast/` and `state/`. They are added when implemented, never as empty folders.

### 6. Security baseline

- Production CSP in `tauri.conf.json`: `script-src 'self'`; Tauri hashes the inline scripts it bundles. `connect-src` allows IPC only. There are no remote origins. `'unsafe-inline'` is allowed for styles only, because React and Next emit inline style attributes. `devCsp` is `null`, so the Next dev server (HMR) works.
- The capability `default.json` is scoped to the `main` window. The audience window will get its own minimal capability with no recording, filesystem or approval commands.
- `Info.plist` declares `NSMicrophoneUsageDescription`.

## Consequences

- Route changes cannot interrupt capture or output, because the stores and shell persist and the native side owns the real state.
- Matching logic lives in one place (Rust). The browser preview (`next dev`) cannot run real recognition and must say so (`native_unavailable`).
- The overlay and projector consume the same revisioned render contract as the main window. This is defined in Phase 3.
