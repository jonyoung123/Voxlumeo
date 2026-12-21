# Quality audit — Phase 8 (2026-12-17)

Accessibility, security, privacy, content rights and packaging, as checked on the development Mac (Apple Silicon, macOS 26). Items marked **not verified** need real hardware or people this build has not been tested with.

## Accessibility

### Automated

`tests/e2e/a11y.spec.ts` runs axe-core with the WCAG 2.0, 2.1 and 2.2 A/AA rule sets. It scans every route (`/`, `/music`, `/bible`, `/books`, `/presentation`, `/settings`, `/settings#recognition`, `/guide`, `/audience`) in light and dark themes, at 1280 px and 375 px.

- **First run:** two failures, both fixed.
  - **Label in name (WCAG 2.5.3):** the compact tab "Output" was announced as "Presentation". Its accessible name is now "Output: Presentation".
  - **Contrast:** the reference/attribution line on stage previews was mint on the light transparency checkerboard. The checkerboard is now dark, as in video tools. The reference line now has the same black outline as the main text, which also improves the live OBS overlay on bright video.
- **Now:** 0 violations in all four runs.
- **Existing tests:**
  - token contrast is checked in unit tests
  - no horizontal overflow from 320 px to 1440 px in every layout mode
  - keyboard navigation, skip link and visible focus
  - shortcuts suppressed while typing
  - suggestions never take focus

**Limits:**
- axe scans the static build in a browser. Desktop-only states (listening, live suggestions, the projector window) were exercised by unit tests, not axe.
- **Not verified:** VoiceOver walkthrough, Windows/Linux screen readers, and use by operators with access needs.

## Security

| Area | What protects it | Evidence |
| --- | --- | --- |
| Webview | CSP: `default-src 'self'`; script `'self'` (Tauri hashes inline scripts); `connect-src` limited to IPC; no frames or objects; `form-action 'none'` | `tauri.conf.json` |
| IPC | Capabilities split into `operator` (main window) and `audience` (projector: its snapshot and leaving fullscreen only). Every operator command also checks the calling window natively (`ensure_main`), except `get_app_info` (name and version only) | 58 commands checked; `permissions/app.toml` |
| Overlay server | `127.0.0.1` only; 256-bit URL token; Host check (421); GET only; strict CSP, `nosniff`, `no-referrer`, `no-store`; no CORS; at most 8 SSE clients; URLs never logged | Phase 3 tests |
| Imports | Size caps, type checks, zip-slip and zip-bomb defences, EPUB/HTML sanitising, no remote content | Phase 2 tests |
| Network | Rust only (`reqwest`, rustls). LRCLIB: fixed base, no redirects, timeouts, 4 MB cap, rate spacing, `Retry-After`. Models: HTTPS, redirect host allowlist, size and SHA-256, disk check | Phase 5–7 tests |
| Subprocess | SongRec only: fixed install paths (not `PATH`), no shell; the only argument is a temporary 0600 WAV path; 45 s timeout; kill on drop; file always deleted; orphans swept at startup | `providers/songrec.rs` |
| Consent | Online features off by default and checked natively before every request; unreadable consent file = everything off | Phase 6–7 tests |
| Logging | No transcript text, audio, tokenised URLs, file paths or lyric text in logs. Identification failures log only an error code | code review (grep of all `log::` calls) |
| Dependencies | `npm audit`: 0 vulnerabilities (all and production-only). Rust advisories: see Packaging below | 2026-12-17 |

**Residual risks:**
- SongRec and Shazam are unofficial and third-party: the JSON format can change, and the parser is defensive.
- The overlay token is in the OBS source URL, so anyone who can read the operator's OBS scene collection can view the (already public) overlay.
- The app is not code-signed or notarised yet, so macOS Gatekeeper will warn.

## Privacy and session-only storage

- **Real app data folder** (checked 2026-12-17) contains only:
  - `broadcast.json` (overlay port and token)
  - (since Phase 9, after that check: `ndi.json` holds NDI on/off, source name and frame size; it is written only once the operator changes an NDI setting)
  - `models/ggml-base.en.bin`
  - an empty `Voxlumeo.log`
- `providers.json` appears only once consent is changed.
- The webview's local storage holds display and reading preferences and bookmarks.
- No recognition results, transcripts, audio, program content or history are written anywhere. Stop clears suggestions, transcript, classification, identification state and buffers (unit and integration tests). The long-session test also asserts that no files were written.

## Content rights

- **Bundled content:** WEB, ASV, BSB, Darby, YLT and Webster (public domain), KJV (public domain outside the UK, with the Crown notice shown), BBE (public domain in the US only, with a notice shown), Project Gutenberg books with licence text removed as Gutenberg requires for redistribution, and public-domain hymns. Sources, dates and notices are in `THIRD_PARTY_NOTICES.md`.
- **Online lyrics:** LRCLIB's API docs state no licence for the lyrics. Voxlumeo shows that, and imports lyrics into the library only after the operator confirms their rights. Nothing from LRCLIB is ever cached on disk.
- **Models:** Whisper (MIT) and YAMNet (Apache-2.0) are downloaded on request with their source and licence shown, not bundled.
- **Dependencies:** licence scan in `THIRD_PARTY_NOTICES.md`. All are permissive except unmodified MPL-2.0 crates (notice given) and build-time-only LGPL/CC-BY tools that are not shipped.
- **Measurement audio:** GarageBand Apple Loops and macOS voices were used locally to measure the classifier. They are not in the repository or the app.
- **Open:**
  - The project itself has no licence yet: choosing one is the owner's decision.
  - The brand is not trademark-cleared.
  - Projection and streaming rights for songs (for example CCLI or streaming licences) remain the user's responsibility.

## Packaging (`npm run tauri build`, 2026-12-17)

- **`Voxlumeo.app`:** 52 MB, arm64 only. The 53.8 MB executable links only system libraries and has the Bible, hymn and book data embedded.
  - `Info.plist` has `NSMicrophoneUsageDescription` and the identifier `com.voxlumeo.desktop`.
  - `LSMinimumSystemVersion` is Tauri's default (10.13). It has not been tested below macOS 26.
- **DMG:** Tauri's DMG step failed: its Finder AppleScript timed out (`-1712`) because this session can't automate Finder. A plain DMG was made from the same `.app` with `hdiutil create -format UDZO` (23 MB, includes an Applications link, no window styling). On a normal desktop login, `npm run tauri build` should produce the styled DMG; not re-checked.
- **Signing:** only an automatic build signature (no developer ID) and no notarisation. Gatekeeper will warn until it is signed with a Developer ID and notarised, which needs a paid Apple Developer account. That is a cost decision for the owner.
- **Release smoke test:** launched, stayed up for 15 s at about 106 MB RSS and idle CPU, opened no listening sockets (overlay off), logged nothing.
- **Advisories:** `cargo audit` (RustSec, 1,654 advisories) found nothing for the 548 crates; `npm audit` found 0 vulnerabilities.
- **Not built:** Intel (x86_64) or universal macOS, Windows and Linux.
