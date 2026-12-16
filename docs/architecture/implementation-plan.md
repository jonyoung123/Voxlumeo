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

## Next phases

| Phase | Deliverable | Key risks and decisions to confirm |
| --- | --- | --- |
| 2 — Offline content | Bible reader/search (KJV/WEB/ASV after licence verification), local hymn library, book import/index/search/reader, content manifests | Edition rights per territory; Rust index format and size; EPUB sanitisation; zip-slip protection |
| 3 — Operator/presentation | Native `ProgramState` (revisions, lock, blank), candidate queue model, preview/program, Axum loopback overlay (SSE, token, CSP), output setup panel, optional audience window with its own capability | **Verify in real OBS Studio before Phase 5.** Port conflicts; transparency |
| 4 — Native capture | Single CPAL session on an owner thread, meters, ring buffer, permissions, device change, mic status wired into the shell | macOS permission prompts; Intel verification |
| 5 — Local recognition | whisper.cpp worker with model management, overlapping windows, Scripture/book/hymn matching, ranked/deduplicated suggestions | Latency on target hardware; model licence and size |
| 6 — Music and lyrics | Experimental SongRec adapter (if feasible on macOS), LRCLIB adapter, LRC parsing, timeline, manual progression | Provider terms; no fake sync |
| 7 — Unified intelligence | Multi-label classifier routing, throttling, mixed-audio tests, 60-minute session test | Classifier runtime availability |
| 8 — Quality and release | Accessibility, security and rights audit, packaging, real-hardware results | Signing costs; trademark clearance (brand is proposed) |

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
