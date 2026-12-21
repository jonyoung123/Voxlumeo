# ADR-0010: NDI® output

**Status:** Accepted (2026-12-17). The owner asked for Phase 9 ("proceed with phase 9", including the in-app guide), which accepts the NDI runtime as an **optional, user-installed** proprietary dependency, as was done for SongRec.

NDI® is a registered trademark of Vizrt NDI AB. https://ndi.video

## Context

Some productions use a switcher such as vMix, Wirecast or TriCaster, often on another computer, instead of OBS. The OBS Browser Source (ADR-0004) only works on the same machine and needs a browser source. NDI is the common way to share a video source with alpha over a local network.

The NDI SDK is free to use but proprietary. Redistributing its runtime binaries brings licence obligations; NDI's documentation says applications may instead load an installed runtime (`NDI_RUNTIME_DIR_V6` on Windows, `/usr/local/lib/libndi.dylib` on macOS, `libndi.so.6` on Linux). The trademark rules require the "registered trademark of Vizrt NDI AB" line near the first use and a link to ndi.video wherever NDI is offered.

## Decision

- **Runtime loaded dynamically, never bundled.** `ndi::runtime` uses `libloading` to open the runtime from fixed locations only, taking the Windows folder from NDI's own environment variable. It does not search the `PATH` or use any user-supplied path. It resolves six functions declared from the SDK headers: `NDIlib_initialize`, `NDIlib_version`, `NDIlib_send_create`, `NDIlib_send_destroy`, `NDIlib_send_send_video_v2` and `NDIlib_send_get_no_connections`. The struct layouts are checked by a unit test. If no runtime is found, the status says so and links to NDI's official redistributable (`ndi.link/NDIRedistV6Apple` on macOS, `ndi.link/NDIRedistV6` on Windows).
- **Native renderer, no webview.** `presentation::frame` draws the same `RenderPayload` used by the overlay into a BGRA frame with straight alpha, using `tiny-skia` (drawing), `rustybuzz` (shaping) and the bundled Lato Bold TTF (OFL). It mirrors `stage.css`: sizes as a share of frame height, margins, plates, balanced line breaks, and an outline plus soft shadow. Blank or hidden payloads become fully transparent frames.
- **Same approved content as the overlay.** The sender subscribes to the overlay's `watch` channel (`subscribe_overlay`), so it receives only approved program payloads with the overlay style. Previews, transcripts, suggestions and errors cannot reach it.
- **Few frames.** A worker thread renders only when the revision, epoch, visibility or style changes, re-sends the last frame once a second (receivers also get the last frame when they connect), and polls the receiver count once a second. It sends at a nominal 29.97 fps, with `clock_video` off.
- **Its own lifecycle.** `NdiService` is separate from listening and the program: starting, stopping or reconfiguring NDI changes neither. Settings (`enabled`, `sourceName`, `resolution`) are saved to `ndi.json`, and NDI is **off by default**. If the operator left it on, it restarts on launch (blank, like every output) when the runtime is still installed. It stops on exit.
- **Network visibility is explicit.** NDI announces itself over mDNS, so the panel says that devices on the network can see the source while it is on. There is no remote control; the source name is limited to 1–48 letters, digits, spaces and `-_.`.
- **Commands (operator window only):** `get_ndi_status`, `start_ndi_output`, `stop_ndi_output`, `set_ndi_config`, `open_ndi_page` (fixed URLs only), and the event `ndi:status`.
- **Trademark:** the "NDI® is a registered trademark of Vizrt NDI AB" line and an ndi.video link are in the Presentation panel and Settings › Presentation. The guide, README and THIRD_PARTY_NOTICES name NDI® and link to ndi.video.

## Consequences

- No NDI binaries or SDK files are shipped, so no NDI EULA terms are added to Voxlumeo's licence. Users install NDI Tools themselves.
- OBS needs the DistroAV plugin to receive NDI; the Browser Source overlay stays the simpler choice on one machine.
- The native renderer is a second implementation of the stage look. It is tested for layout and transparency and was compared visually, but it is not pixel-identical to the browser (different text rasteriser, and only one weight of one font).
- **Verified (2026-12-20, macOS 26.6, NDI runtime 6.4.0.2 at `/usr/local/lib/libndi.dylib`):** the runtime loads, frames send, and the runtime's own finder lists the source as `<COMPUTER> (Voxlumeo Test)` within a second (ignored test `ndi::runtime::tests::real_ndi_discoverable`).
- **macOS Local Network privacy:** NDI announces sources over Bonjour (`_ndi._tcp`), so `Info.plist` declares `NSLocalNetworkUsageDescription` and `NSBonjourServices`. macOS asks once; if refused, receivers cannot see Voxlumeo (System Settings › Privacy & Security › Local Network).
- **Not yet verified:** OBS with DistroAV (OBS 33.0.3 on the development Mac has no DistroAV installed; OBS cannot receive NDI without it), alpha display in vMix, NDI Studio Monitor, two receivers at once, the Windows firewall prompt, and the 250 ms action-to-frame target.
