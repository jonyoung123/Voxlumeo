# Voxlumeo

*Hear it. Discover it.*

Voxlumeo is a desktop app for people who run the screens at church services, talks and live events. Once you start listening, it follows what's being said or sung and suggests the Bible verse, hymn or book passage it thinks it heard. You look at the suggestion, check it in a private preview, and send it to the audience only when you're happy with it. Nothing goes on screen by itself.

The output can go to OBS as a transparent browser overlay over your camera, to a projector window, or to anything that receives NDI. Everything runs on your own computer. The Bible reader, hymn library and book reader also work as ordinary tools with the microphone off.

## What it does

- **Bible.** WEB, BSB, KJV, ASV, BBE, Darby, YLT and Webster are included, all public domain, with reading and search that work offline. Copyrighted translations such as the NLT or AMP can't be bundled. You can show them through API.Bible with a free key of your own (see below).
- **Hymns and songs.** A small public-domain hymn library is included. You can add your own songs by pasting the words, importing a TXT or LRC file, or importing a CCLI SongSelect download (`.usr` or the lyrics `.txt`). The CCLI credit line appears on the first slide. If a song isn't found, "Search the web" opens your browser so you can find the words and paste them in.
- **Books.** Import your own TXT or EPUB files (DRM-free) and search or present passages from them.
- **Listening.** One microphone session runs across every screen until you stop it. Speech and singing are transcribed on your computer with whisper.cpp, and matching verses, hymns and passages show up as suggestions, along with the words that matched.
- **Presenting.** Preview and program are kept separate. You also get a queue, lock, blank, and next/previous line or verse. *Follow along* can keep a live song or Bible reading on the line being sung or read. You switch it on yourself, and it gives way the moment you take over.
- **Recorded music (optional).** If you install SongRec, Voxlumeo can try to identify a song that's playing and then fetch its lyrics from LRCLIB. If it gets the song wrong, press "Wrong song" and it will listen again.

## What still needs testing

These parts are written, but nobody has tried them on real equipment yet:

- the overlay in OBS Studio itself (so far it's only been tested in a browser)
- a projector on a second physical display
- NDI output reaching a receiver on another computer (the source shows up on the network, but no receiver has connected yet)
- a proper microphone test with a live speaker or choir
- Intel Macs, Windows and Linux

Coming next: a Windows build, matching by meaning as well as by words, and support for a larger speech model. The [implementation plan](docs/architecture/implementation-plan.md) and the [quality audit](docs/architecture/quality-audit.md) go into more detail.

## Optional extras

You don't need any of these to read, search or present. Each one is off until you turn it on.

| Extra | What it's for | How to get it |
| --- | --- | --- |
| Whisper speech model (base.en, 148 MB, recommended; or tiny.en, 78 MB) | Recognising speech and singing on your computer | Settings › Recognition › Download |
| YAMNet sound classifier (16 MB) | Telling speech, music and singing apart more reliably than the built-in estimate | Settings › Recognition › Sound classification |
| API.Bible key (free for non-commercial use) | Showing licensed versions such as the NLT or AMP. Needs internet, and projecting them may need the publisher's permission | Sign up at api.bible, create an app, and paste its key into Settings › Content › Online Bible versions |
| NDI runtime, part of NDI Tools (free, proprietary) | Sending the program to vMix, Wirecast, or OBS with DistroAV | Download it from [ndi.video/tools](https://ndi.video/tools/) (on a Mac, `brew install --cask ndi-tools`), then press Check again under Presentation › NDI output |
| SongRec (GPL-3.0, an unofficial Shazam client; Mac support is unofficial) | Identifying recorded music. It sends an audio fingerprint when used | Install it yourself (for example `brew install songrec`) and turn it on in Settings › Recognition |

## Getting started

You'll need:

- Node.js 24 LTS and npm 11
- Rust stable (I use 1.100.1), plus the Xcode Command Line Tools on a Mac
- CMake, which whisper.cpp needs to build: `brew install cmake`
- For the end-to-end tests, run `npx playwright install chromium` once

Then:

```bash
npm install
npm run tauri dev
```

`npm run dev` runs the interface in a normal browser at http://localhost:3000. That's handy for UI work, but anything that needs the native side (microphone, overlay, NDI) shows as unavailable there.

### Useful commands

| Task | Command |
| --- | --- |
| Static frontend build into `out/` | `npm run build` |
| Lint and type check | `npm run lint` and `npm run typecheck` |
| Unit and component tests | `npm test` |
| End-to-end tests (builds, then serves `out/` on 127.0.0.1:3210) | `npm run test:e2e` |
| Rust format, Clippy and tests | `npm run check:rust` |
| Desktop installer | `npm run tauri build` (a quicker debug build: `npx tauri build --debug --no-bundle`) |
| Download the bundled Bibles and books again | `node scripts/fetch-content.mjs` |

### Tests that need hardware, models or the network

The normal test run skips these, so CI never needs a microphone or a model. Run them from `src-tauri/` when you want to check the real thing:

| Check | Command |
| --- | --- |
| Microphone capture | `cargo test live_capture -- --ignored --nocapture` |
| Whisper on a WAV file | `VOXLUMEO_TEST_MODEL=<ggml-base.en.bin> VOXLUMEO_TEST_WAV=<16 kHz wav> cargo test --release real_transcription -- --ignored --nocapture` |
| The whole recognition pipeline | `VOXLUMEO_TEST_MODEL_DIR=<dir> VOXLUMEO_TEST_WAV=<wav> cargo test --release real_pipeline -- --ignored --nocapture` |
| A 60-minute session (macOS and Linux) | `VOXLUMEO_TEST_MODEL_DIR=<dir> VX_CLIPS=<dir> VX_LONG_MINUTES=60 cargo test --release long_session -- --ignored --nocapture` |
| Classifier accuracy | `VX_CLIPS=<dir> VX_YAMNET=<yamnet.onnx> cargo test --release measure_classifiers -- --ignored --nocapture` |
| Model downloads | `cargo test --release -- --ignored --nocapture real_model_download real_yamnet_download` |
| LRCLIB, live | `cargo test real_lrclib -- --ignored --nocapture` |

## Continuous integration

Every push to `main`, including a merged pull request, runs [the workflow](.github/workflows/ci.yml). It lints, type-checks, and runs the unit, end-to-end and Rust tests on macOS. If all of those pass, it builds a macOS `.dmg` (Apple silicon) and Windows `.msi` and `.exe` installers. You can download them from the run's page under **Artifacts** for 14 days. The installers aren't code-signed, so macOS Gatekeeper and Windows SmartScreen will warn when you first open them.

## Using the OBS overlay

1. In Presentation, choose **Start overlay** and **Copy** the address. It looks like `http://127.0.0.1:<port>/overlay/<key>/`.
2. In OBS, add a **Browser** source and paste the address. Leave **Local file** unticked.
3. Set the source to your canvas size, for example 1920 × 1080, and put it above your camera in the source list.

The page is transparent. Only what you take live appears on it, and **Blank** clears it straight away. The overlay only listens on your own computer (127.0.0.1), so OBS has to be running on the same machine. If OBS is on a different computer, use NDI.

## Privacy

There's no account, no telemetry and no history. The microphone only turns on when you press Start. Audio and transcripts stay in memory and are gone when you stop. Nothing you presented is saved, and every launch starts with a blank screen.

The only things saved on your computer are:

- your display and reading preferences
- bookmarks you made
- songs and books you imported
- the overlay's port and access key
- which online features you turned on (all of them start off)
- your API.Bible key, if you added one, kept in the system keychain rather than in Voxlumeo's own files

Here's what goes over the network, and when:

- **LRCLIB:** only the title and artist you searched for.
- **SongRec:** a fingerprint of the last 10 seconds of audio, only when it's identifying a song.
- **API.Bible:** the version and chapter on screen, plus the anonymous usage report API.Bible requires (a new random id each launch).
- **NDI:** while it's on, the approved program is visible as video on your local network.
- **Search the web:** this just opens your browser at a Google search for the song. Voxlumeo itself doesn't send or read anything.

## Project layout

```
docs/brand/            original brand guidelines and assets
docs/architecture/     design decisions, the phase plan and IPC contracts
public/brand, fonts/   brand marks and the bundled OFL fonts
public/data/           public-domain Bibles, hymns and books (see THIRD_PARTY_NOTICES.md)
src/app/               static routes; (workspace)/ is the operator shell
src/core/              design system, config, keyboard handling, the Tauri bridge
src/features/          one folder per feature: models, services, viewmodels, views
src/styles/            design tokens and fonts
src-tauri/             the Rust side: audio, recognition, providers, content,
                       presentation, the overlay server and NDI
tests/                 component tests (unit/) and Playwright (e2e/)
```

The frontend is Next.js 16 with a static export, TypeScript, Tailwind CSS 4 and Zod. The desktop shell is Tauri 2, and the native work is done in Rust. The packaged app doesn't run Node.

## Licensing

Third-party code, data and fonts are listed in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md). The Voxlumeo name and logo haven't been trademark-cleared yet.

NDI® is a registered trademark of Vizrt NDI AB ([ndi.video](https://ndi.video)).
