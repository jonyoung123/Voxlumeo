# IPC contracts

All commands return `Result<T, AppError>`. Errors serialise as `{ code: string, message: string, retryable: boolean }`. The message is safe to show to the operator and never contains paths, tokens or transcript text. Field names are camelCase. Every response is validated on the frontend with Zod (`src/core/tauri/*`).

## Implemented

| Command | Window | Request | Response | Since |
| --- | --- | --- | --- | --- |
| `get_app_info` | main | — | `AppInfo { contractVersion: 1, name, version, tauriVersion, os, arch, debug }` | Phase 1 |

## Planned (AGENTS.md §13; to be added with their owning services)

Commands are added only when they are implemented and tested. When a command lands, it moves to the table above with its exact types:

- Phase 2: content search
- Phase 3: program/overlay
- Phase 4: audio
- Phase 5: recognition and models
- Phase 6: music providers

No history, archive or export commands will ever be added (AGENTS.md §6).
