# ADR-0009: Licensed Bible versions from API.Bible

**Status:** Accepted (2026-12-17). The owner explicitly approved an exception to AGENTS.md §3 ("no … API keys") for this optional feature, on the terms below.

## Context

Users asked for NLT, AMP and other copyrighted translations. They cannot be bundled: their publishers hold the rights, and eBible.org lists AMP as not redistributable. API.Bible (American Bible Society) serves many licensed versions to registered apps. It needs an API key, and its terms add obligations (verified 2026-12-17 against docs.api.bible and api.bible/terms-and-conditions):

- **Key:** one key per account or app. The terms forbid making a key available to third parties, so none can ship inside an open-source app.
- **Free "Starter" plan:** non-commercial use, 5,000 calls a month and up to 3 licensed Bibles. It requires a visible citation and a link to https://api.bible.
- **FUMS (Fair Use Management System):** each view of copyrighted text must be reported with the token API.Bible returns. A manual GET is documented for apps not running in a browser.
- **Offline copies:** these must be refreshed every 30 days and removed when access ends.
- **Projection and broadcast:** the terms don't cover these. Publishers may require their own licence.

## Decision

- **Off by default:**
  - a separate consent flag (`onlineBible` in `providers.json`), checked natively by every command
  - plus the user's **own** key, entered in Settings › Content
- **Key handling:**
  - Voxlumeo checks the key against `GET /v1/bibles` before saving it.
  - It is kept in the OS credential store (`keyring` 3: macOS Keychain, Windows Credential Manager), never in a file, log, error or IPC response. Errors are reported by HTTP status only.
  - On Linux the crate is built without a backend and falls back to memory, so the key lasts until the app quits (not yet built or tested there).
- **Display only.** Recognition, search and reference parsing stay on bundled editions. While an online version is open, the reader searches the WEB and opens results in the online version. The recognition engine is given the WEB too.
  - Only the version id and chapter are sent (`GET /v1/bibles/{id}/chapters/{BOOK}.{n}?content-type=text`, without notes or titles).
  - Never audio, transcripts or search text.
- **Edition ids:** online versions appear as `ab-<API.Bible id>` beside bundled editions. The reading preference accepts up to 48 characters `[a-z0-9-]`.
- **Content path is unchanged.** Preview and take-live still send only a reference. The native side fetches the chapter, then builds the blocks with the same `scripture_content` function used for bundled editions, so the approval rules are unchanged.
  - `PresentableContent.notice` carries the publisher's copyright for the operator.
  - The audience sees the usual `John 3:16 · NLT` line.
- **Cache:** at most 64 chapters, in memory, for the session; cleared when the consent or key is removed. Nothing is written to disk, which also meets the 30-day rule.
- **FUMS:**
  - The token is reported when a chapter is first fetched for display, and again when a passage goes live.
  - The device id and session id are random values generated each launch, with no user id. API.Bible describes the device id as long-lived; a per-launch id is a deliberate privacy choice, and still counts every view.
  - Reports are fire-and-forget; a failure never affects the operator.
  - The consent text says this before anything is sent.
- **Links:** the free plan's link to api.bible opens through `tauri-plugin-opener`, called natively by `open_api_bible_page` with two fixed URLs. The webviews get no opener permission.
- **Network hygiene:** redirects off, 8 s connect and 20 s total timeouts, 6 MB body cap, clear messages for 401, 403, 404 and 429. A session request counter is shown next to the free plan's monthly allowance; no monthly count is stored.

## Consequences

- With their own key and API.Bible's approval for each version, users can read and present NLT, AMP and similar versions.
- Licences for projection and broadcast remain the user's responsibility; the UI says so.
- A combined verse (`[16-17]`) is stored under its first number, and parsing depends on API.Bible's documented `[n]` verse markers.
- Not tested against the live service: no key was available during development. Tests use a local stand-in that follows the documented request and response shapes.
