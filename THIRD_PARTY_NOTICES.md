# Third-party notices

This file lists third-party material that is **bundled or redistributed** with Voxlumeo. Build-time and development tools are listed in `package.json` and `src-tauri/Cargo.toml` under their own licences. This file will be extended whenever content (Bible editions, hymns, books), models or sidecars are added. Each addition will carry its source, edition and rights notice.

## Fonts

| Asset | Licence | Source | Location |
| --- | --- | --- | --- |
| Lato Bold TTF 2.015 (for NDI frames) | SIL Open Font License 1.1 | Łukasz Dziedzic, via github.com/google/fonts | `src-tauri/assets/fonts/Lato-Bold.ttf` (licence: `OFL.txt`) |
| Lato (Regular, Italic, Bold, Black; latin & latin-ext) | SIL Open Font License 1.1 | Łukasz Dziedzic, via Fontsource `@fontsource/lato` 5.3.1 | `public/fonts/lato/` (licence: `OFL.txt`) |
| Noto Serif (variable wght, normal & italic; latin & latin-ext) | SIL Open Font License 1.1 | The Noto Project Authors, via `@fontsource-variable/noto-serif` 5.3.1 | `public/fonts/noto-serif/` (licence: `OFL.txt`) |

## Runtime libraries (frontend)

| Package | Licence |
| --- | --- |
| next, react, react-dom | MIT |
| @tauri-apps/api | Apache-2.0 OR MIT |
| lucide-react (icons) | ISC |
| next-themes, clsx, tailwind-merge, zod, fuse.js | MIT / MIT / MIT / MIT / Apache-2.0 |

## Runtime libraries (native)

| Crate | Licence |
| --- | --- |
| tauri, tauri-plugin-log | Apache-2.0 OR MIT |
| serde, serde_json, tokio, log, thiserror | MIT OR Apache-2.0 / MIT |
| axum, tokio-stream | MIT |
| futures-util, getrandom | MIT OR Apache-2.0 |
| zip (deflate via zlib-rs) | MIT (zlib-rs: Zlib) |
| cpal, rtrb | Apache-2.0 / MIT OR Apache-2.0 |
| objc2-av-foundation (macOS microphone permission status) | MIT OR Zlib OR Apache-2.0 |
| whisper-rs / whisper-rs-sys (bindings) | Unlicense |
| whisper.cpp and ggml (compiled in through whisper-rs-sys) | MIT, © The ggml authors |
| reqwest (rustls), sha2, libc | MIT OR Apache-2.0 |
| hound (WAV clips for SongRec) | Apache-2.0 |
| tract-onnx (pure-Rust ONNX runtime for the optional YAMNet classifier) | MIT OR Apache-2.0 |
| keyring (API.Bible key in the OS credential store), tauri-plugin-opener | MIT OR Apache-2.0 / Apache-2.0 OR MIT |
| libloading (loads the user-installed NDI runtime) | ISC |
| tiny-skia (NDI frame drawing) | BSD-3-Clause |
| rustybuzz, ttf-parser (NDI text shaping) | MIT / MIT OR Apache-2.0 |

### Licence scan of the whole dependency tree (2026-12-17)

- **Rust:** 548 crates in the resolved graph. All are permissive (MIT, Apache-2.0, BSD, ISC, Zlib, Unicode-3.0, Unlicense, CC0, CDLA-Permissive-2.0, BSL-1.0 options), except:
  - **MPL-2.0:** `cssparser`, `cssparser-macros`, `selectors`, `dtoa-short` (through Tauri's HTML utilities) and `option-ext` (through `dirs`). They are used unmodified. MPL-2.0 is file-level copyleft: their source is available from crates.io at the versions in `src-tauri/Cargo.lock`, and any changes to those files would have to be shared under MPL-2.0.
  - `r-efi` is triple-licensed; Voxlumeo uses it under MIT OR Apache-2.0.
- **npm, production dependencies:** MIT, ISC, Apache-2.0 and BSD-3-Clause. `@img/sharp-libvips-*` (LGPL-3.0-or-later) and `caniuse-lite` (CC-BY-4.0) are Next.js build-time tools and are not in the static export or the packaged app.
- **Dev only, not shipped:** `@axe-core/playwright` / axe-core (MPL-2.0), used for the accessibility tests.

## Speech models (downloaded only on request, not bundled)

| Model | Licence | Source |
| --- | --- | --- |
| Whisper base.en, tiny.en (GGML conversions) | MIT (OpenAI Whisper weights; whisper.cpp conversion) | `huggingface.co/ggerganov/whisper.cpp`, verified by SHA-256 |
| YAMNet sound classifier (optional; unmodified tf2onnx export of Google's `google/yamnet` v1, AudioSet) | Apache-2.0, © Google. Modifications declared by the converter: format conversion only | `huggingface.co/audiomagic/yamnet-onnx` at revision `f25b741c…`, verified by SHA-256 |

## Online services and external tools (opt-in, not bundled)

| Service / tool | Terms | How Voxlumeo uses it |
| --- | --- | --- |
| LRCLIB (lrclib.net) | Free public API, no key; asks for an identifying User-Agent and gentle request rates. The API docs state no licence for the lyrics themselves. | Title/artist search and lyrics retrieval, only after the operator turns it on. Imported lyrics require the operator to confirm their rights. |
| API.Bible (api.bible, American Bible Society) | Free "Starter" plan for non-commercial use: 5,000 calls a month, up to 3 licensed Bibles, visible citation and link to api.bible required, and each view reported to API.Bible's Fair Use Management System. Keys may not be shared. Each version's text stays under its publisher's copyright; projection and broadcast are not covered by API.Bible's terms. | Optional and off by default. Shows versions such as NLT or AMP with the **user's own** key (kept in the system keychain). Sends only a version id and chapter reference, plus the required usage report with an anonymous per-launch id. Text is kept in memory only. |
| NDI® runtime (NDI Tools, ndi.video) | Proprietary, free to use under NDI's licence. NDI® is a registered trademark of Vizrt NDI AB. | Not bundled. If the user installs it and turns on NDI output, Voxlumeo loads it to send the approved program as a source on the local network. Nothing is sent to NDI's servers by Voxlumeo. |
| SongRec (github.com/marin-m/songrec) | GPL-3.0. Unofficial Shazam client; macOS support is unofficial. | Not bundled or installed. If the user installs it, Voxlumeo runs it as a separate program, on request, with a temporary 10 s clip. Fingerprints go to Shazam's servers under their terms. |

## Trademarks

- CCLI® and SongSelect® are trademarks of Christian Copyright Licensing International. Voxlumeo is not affiliated with or endorsed by CCLI. It only reads lyrics files that a licence holder downloads, and shows the credit line those files carry.

## Brand

The Voxlumeo name, logo, symbol and tagline (`docs/brand/`, `public/brand/`, `src-tauri/icons/`) belong to the project. Per the brand guidelines (v1.0), they are a **proposed identity**: trademark, domain and logo clearance have not been completed.

## Content

All bundled text lives in `public/data/` and is generated by `scripts/fetch-content.mjs`. That script records each source URL, SHA-256 and retrieval date in `public/data/bibles/editions.json` and `public/data/books/manifest.json`.

**Public domain status varies by territory.** Public display or projection may need permissions beyond private use. Check before presenting.

### Bible editions (from eBible.org VPL files, retrieved 2026-12-16 and 2026-12-17)

| Edition | Status | Notes |
| --- | --- | --- |
| World English Bible (WEB) | Public domain | “World English Bible” is a trademark of eBible.org. The text is bundled unmodified apart from removing formatting. |
| King James Version (KJV, 1769) | Public domain outside the United Kingdom | In the UK the Authorized Version is under Crown letters patent. Supplied-word brackets were removed. |
| American Standard Version (ASV, 1901) | Public domain | Supplied-word brackets were removed. |
| Berean Standard Bible (BSB) | Public domain (dedicated by BSB Publishing, 2023) | Added 2026-12-17. Bundled unmodified apart from removing formatting. |
| Bible in Basic English (BBE, 1965) | Public domain in the United States | Added 2026-12-17. Published without a copyright notice in the US. The translator died in 1968, so it may be in copyright in life + 70 year territories (UK, EU) until 2038. Editorial `***` markers were removed; 17 verses that were only markers are absent. |
| Darby Translation (DBY, 1890) | Public domain | Added 2026-12-17. Supplied-word brackets and `*` word-note markers were removed. |
| Young's Literal Translation (YLT, 1898) | Public domain | Added 2026-12-17. Supplied-word brackets were removed. |
| Noah Webster Bible (WBS, 1833) | Public domain | Added 2026-12-17. Supplied-word brackets were removed. |

**Not bundled because they are copyrighted:** NLT (Tyndale House), AMP (Lockman Foundation; eBible.org lists it as not redistributable), NIV, ESV, NKJV, NASB and similar. Their publishers' permission is needed to reproduce or project them. Users can show some of them through API.Bible with their own key (see below).

Only the 66 books of the Protestant canon are bundled.

### Books (Project Gutenberg plain text, header and licence removed, retrieved 2026-12-16)

| Book | Source | Status |
| --- | --- | --- |
| *Orthodoxy*, G. K. Chesterton (1908) | Gutenberg eBook #130 | Public domain in the US and in life + 70 territories (author died 1936) |
| *The Imitation of Christ*, Thomas à Kempis, trans. William Benham (1874) | Gutenberg eBook #1653 | Public domain in the US and in life + 70 territories (translator died 1910) |

The Project Gutenberg header, footer and licence text were removed, leaving the public-domain text. The source eBook number is still shown as attribution (in the manifest and the reader). **To review before distribution:** check that this attribution is acceptable under Project Gutenberg's trademark terms, or reduce it to a plain source note.

### Hymns (`public/data/hymns/hymns.json`)

The project transcribed nine hymn texts from their historical public-domain wording:

- Amazing Grace (Newton, 1779)
- Holy, Holy, Holy (Heber, 1826)
- It Is Well with My Soul (Spafford, 1873)
- Blessed Assurance (Crosby, 1873)
- Come, Thou Fount (Robinson, 1758)
- Rock of Ages (Toplady, 1776)
- A Mighty Fortress (Luther, trans. Hedge 1853)
- Joy to the World (Watts, 1719)
- When I Survey the Wondrous Cross (Watts, 1707)

No tunes or arrangements are included. Hymnals differ in small details, so check the wording before public display.
