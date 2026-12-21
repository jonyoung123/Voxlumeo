# Voxlumeo

**Hear it. Discover it.** Voxlumeo is a local-first desktop app for audio discovery and live presentation. It listens during a session you start, suggests matching music, Scripture and book passages, and lets an operator decide what reaches the audience: an OBS Browser Source overlay or an optional projector window. Each feature also works on its own, without the microphone.

> **Status:** all eight phases are implemented. Some checks still need real hardware; see "Not yet verified" below.
>
> - **Shell:** design system, light and dark themes, layouts from 320 px, Settings and a built-in Guide.
> - **Offline readers and search:**
>   - Bible: WEB, BSB, KJV, ASV, BBE, Darby, YLT and Webster (all public domain; NLT, AMP and other copyrighted translations cannot be bundled).
>   - Hymns, with TXT/LRC import.
>   - Books, with TXT/EPUB import.
> - **Presentation:**
>   - preview and program, with lock, blank and a queue
>   - a transparent OBS Browser Source overlay on 127.0.0.1
>   - an optional projector window
>   - timed-lyric follow mode, started by the operator
> - **Listening:** one native microphone session that continues across screens.
> - **Local recognition:** whisper.cpp transcription on this computer, with ranked Scripture, hymn and book suggestions and their evidence.
> - **Sound classification:** speech, music or singing, used only to decide what to work on first. It uses a built-in estimate, or optional YAMNet.
> - **Add lyrics:** paste the words, import TXT/LRC, or import a CCLI SongSelect download (`.usr` or lyrics `.txt`, with its credit line shown on the first slide). When a song isn't found, "Search the web" opens your browser so you can copy the words in
> - **Online music (opt-in, off by default):**
>   - LRCLIB lyrics lookup by title and artist
>   - experimental recording identification through a SongRec you install yourself, manual or automatic; "Get its lyrics" then looks the song up and opens its lyrics, ready to add and preview
> - **Online Bible versions (opt-in, off by default):** licensed translations such as NLT or AMP from API.Bible, with your own free key (ADR-0009)
> - **NDI® output (Phase 9, off by default):** the approved program as a transparent NDI source on your local network, for vMix, Wirecast or OBS with DistroAV, using an NDI runtime you install yourself (ADR-0010). Built and unit-tested; not yet tested with a real NDI receiver
>
> **Not yet verified:**
> - the overlay in real OBS Studio
> - a projector on a physical second display
> - an acoustic microphone test with a live speaker or choir
> - Intel Macs, Windows and Linux
>
> **Planned next, in order:** a Windows build, matching by meaning, and a bigger speech model.
>
> See [docs/architecture/implementation-plan.md](docs/architecture/implementation-plan.md) and [docs/architecture/quality-audit.md](docs/architecture/quality-audit.md).

## Optional downloads and tools

Nothing here is needed for reading, searching or presenting.

| What | Why | How |
| --- | --- | --- |
| Whisper speech model (base.en 148 MB recommended, tiny.en 78 MB) | Recognising speech and singing on this computer | Settings › Recognition › Download |
| YAMNet sound classifier (16 MB) | More accurate speech, music and singing labels than the built-in estimate | Settings › Recognition › Sound classification |
| An API.Bible key (free, non-commercial plan) | Showing licensed Bible versions such as NLT or AMP. Needs an internet connection; projection may need the publisher's permission | Sign up at api.bible, create an app, then paste its key under Settings › Content › Online Bible versions |
| NDI runtime (NDI Tools; proprietary, free) | NDI output to vMix, OBS (DistroAV) and other NDI tools. Off by default; makes a source visible on your network while on | Download from [ndi.video/tools](https://ndi.video/tools/) (macOS: `brew install --cask ndi-tools`), then choose Check again in Presentation › NDI output |
| SongRec (GPL-3.0, unofficial Shazam client; macOS support is unofficial) | Identifying *recorded* music. Off by default; sends an audio fingerprint when used | Install it yourself (for example `brew install songrec`), then opt in under Settings › Recognition |

## Stack

- Next.js 16 (App Router, static export), TypeScript strict, Tailwind CSS v4, Zod, Lucide, next-themes
- Tauri v2 + Rust (native services; no Node runtime in the packaged app)
- Vitest + Testing Library, Playwright

## Prerequisites (macOS first)

- Node.js 24 LTS and npm 11
- Rust stable (tested with 1.100.1) and Xcode Command Line Tools
- CMake (builds whisper.cpp): `brew install cmake`
- One time, for end-to-end tests: `npx playwright install chromium`

## Commands

| Task | Command |
| --- | --- |
| Install | `npm install` |
| Desktop app (dev) | `npm run tauri dev` |
| Browser preview (native features shown as unavailable) | `npm run dev` → http://localhost:3000 |
| Static build (`out/`) | `npm run build` |
| Lint / types | `npm run lint` · `npm run typecheck` |
| Unit and component tests | `npm test` |
| End-to-end tests (builds, then serves `out/` on 127.0.0.1:3210) | `npm run test:e2e` |
| Rust fmt + clippy + tests | `npm run check:rust` |
| Desktop build | `npm run tauri build` (debug: `npx tauri build --debug --no-bundle`) |
| Re-download bundled Bibles and books (network) | `node scripts/fetch-content.mjs` |

### Hardware, model and network checks (opt-in, `cd src-tauri`)

These are `#[ignore]`d so CI never needs a microphone, models or the network.

| Check | Command |
| --- | --- |
| Microphone capture | `cargo test live_capture -- --ignored --nocapture` |
| Whisper on a WAV | `VOXLUMEO_TEST_MODEL=<ggml-base.en.bin> VOXLUMEO_TEST_WAV=<16 kHz wav> cargo test --release real_transcription -- --ignored --nocapture` |
| Full recognition pipeline | `VOXLUMEO_TEST_MODEL_DIR=<dir> VOXLUMEO_TEST_WAV=<wav> cargo test --release real_pipeline -- --ignored --nocapture` |
| 60-minute session | `VOXLUMEO_TEST_MODEL_DIR=<dir> VX_CLIPS=<dir> VX_LONG_MINUTES=60 cargo test --release long_session -- --ignored --nocapture` |
| Classifier measurement | `VX_CLIPS=<dir> VX_YAMNET=<yamnet.onnx> cargo test --release measure_classifiers -- --ignored --nocapture` |
| Model downloads | `cargo test --release -- --ignored --nocapture real_model_download real_yamnet_download` |
| LRCLIB (live) | `cargo test real_lrclib -- --ignored --nocapture` |

## Project layout

```
docs/brand/            original brand guidelines and assets (source of truth)
docs/architecture/     ADRs, phase plan, IPC contracts
public/brand, fonts/   optimized brand marks; bundled OFL fonts
src/app/               static routes: (workspace)/ = operator shell
src/core/              design system, config, keyboard, Tauri bridge, utils
src/features/          feature-first MVVM: models / services / viewmodels / views
src/styles/            semantic design tokens and @font-face
public/data/           bundled public-domain Bibles, hymns and books (see THIRD_PARTY_NOTICES.md)
src-tauri/             Rust: commands/ audio/ recognition/ providers/ content/ text/
                       presentation/ broadcast/ errors/
tests/                 component tests (unit/) and Playwright (e2e/)
```

## Privacy

There is no history, no account and no telemetry. The microphone is used only after you choose Start. Audio and transcripts stay in memory.

Only these things are stored locally:

- display and reading preferences
- bookmarks you create
- songs and books you import
- the overlay's port and access key
- whether you turned on online lyrics, recording identification or online Bible versions (all off by default)
- your API.Bible key, if you add one, in the system keychain (not in Voxlumeo's files)

Online lyrics lookup sends only the title and artist you type to LRCLIB. Recording identification (optional SongRec) sends a fingerprint of the last 10 seconds, only when you choose Identify. Online Bible versions send only the version and chapter being shown, plus the usage report API.Bible requires (an anonymous id made fresh each launch). NDI output, while on, publishes the approved program as video on your local network only. "Search the web" opens your own browser at a Google search for the song title and artist; Voxlumeo itself sends and reads nothing.

What was presented is never saved. Every launch starts blank.

## Using the OBS overlay

1. In Presentation, choose **Start overlay**, then **Copy** the URL (`http://127.0.0.1:<port>/overlay/<key>/`).
2. In OBS, add **Sources › Browser** and paste the URL. Leave **Local file** unticked.
3. Set the source size to your canvas, for example 1920 × 1080, and place it above your camera.

The page is transparent. Only text you take live appears, and **Blank** makes it fully transparent again.

## Licensing

See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md). The Voxlumeo brand is a proposed identity that has not been trademark-cleared.

NDI® is a registered trademark of Vizrt NDI AB ([ndi.video](https://ndi.video)).
