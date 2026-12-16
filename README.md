# Voxlumeo

**Hear it. Discover it.** Voxlumeo is a local-first desktop app for audio discovery and live presentation. It listens during a session you start, suggests matching music, Scripture and book passages, and lets an operator decide what reaches the audience: an OBS Browser Source overlay or an optional projector window. Each feature also works on its own, without the microphone.

> **Status:** Phase 1 of 8. The application shell, design system, navigation, theme, settings and a built-in step-by-step Guide (`/guide`) are in place. Listening, recognition, content and presentation outputs are **not implemented yet**, and the UI says so rather than simulating them. See [docs/architecture/implementation-plan.md](docs/architecture/implementation-plan.md).

## Stack

- Next.js 16 (App Router, static export), TypeScript strict, Tailwind CSS v4, Zod, Lucide, next-themes
- Tauri v2 + Rust (native services; no Node runtime in the packaged app)
- Vitest + Testing Library, Playwright

## Prerequisites (macOS first)

- Node.js 24 LTS and npm 11
- Rust stable (tested with 1.100.1) and Xcode Command Line Tools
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

## Project layout

```
docs/brand/            original brand guidelines and assets (source of truth)
docs/architecture/     ADRs, phase plan, IPC contracts
public/brand, fonts/   optimized brand marks; bundled OFL fonts
src/app/               static routes: (workspace)/ = operator shell
src/core/              design system, config, keyboard, Tauri bridge, utils
src/features/          feature-first MVVM: models / services / viewmodels / views
src/styles/            semantic design tokens and @font-face
src-tauri/             Rust: commands/ errors/ models/ (more modules per phase)
tests/                 component tests (unit/) and Playwright (e2e/)
```

## Privacy

There is no history, no account and no telemetry. The microphone is used only after you choose Start. Audio and transcripts stay in memory. Only display preferences are stored locally.

## Licensing

See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md). The Voxlumeo brand is a proposed identity that has not been trademark-cleared.
