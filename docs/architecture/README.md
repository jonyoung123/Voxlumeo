# Architecture notes

These notes explain how Voxlumeo is put together and why. The [implementation plan](implementation-plan.md) is the best place to start: it covers each phase, what was built and what is still open.

Each design decision has its own record:

1. [How the app is structured, and which side owns what](adr-0001-architecture.md)
2. [Design system, appearance and preferences](adr-0002-design-system-and-preferences.md)
3. [Offline content and the text index](adr-0003-offline-content-and-text-index.md)
4. [Program state, outputs and the OBS overlay](adr-0004-presentation-and-broadcast.md)
5. [Capturing audio from the microphone](adr-0005-audio-capture.md)
6. [Local speech recognition and the suggestion queue](adr-0006-local-recognition.md)
7. [Online music providers and lyric follow mode](adr-0007-online-music-providers.md)
8. [Sound classification and routing](adr-0008-sound-classification-and-routing.md)
9. [Licensed Bible versions from API.Bible](adr-0009-online-bible-versions.md)
10. [NDI® output](adr-0010-ndi-output.md)

The commands and events passed between the interface and the Rust side are documented in [IPC contracts](ipc-contracts.md). [The quality audit](quality-audit.md) records the accessibility, security and performance checks.

The product requirements themselves live in [AGENTS.md](../../AGENTS.md).
