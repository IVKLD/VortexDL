# Testing Strategy

VortexDL is a local application: a Rust binary (HTTP API, CLI, SQLite/redb state, filesystem library, ADB/Git sync) with an Angular UI shell embedded into it. Tests must protect real local workflows, not implementation trivia.

## Principles

- Test behavior through the real binary, filesystem, redb database, HTTP/WebSocket API and local mock servers. No network access in tests.
- Angular is a GUI shell: keep regression tests only for user-visible state machines (player, search races, settings flow, download queue/websocket). Do not test helper functions, CSS, interceptors, icons, or component rendering trivia.
- Do not parse source files in tests (no "project integrity" string/HTML scans).
- Do not keep unit tests for private cache/helper details when the same behavior is covered by an integration scenario.
- Every fixed regression gets a test at the highest practical level: E2E for local workflows, library tests for parsers/streaming protocols, UI state tests for shell logic.

## Layers

| Layer | What is covered | Where |
|---|---|---|
| System E2E | Real server process: settings CRUD + persistence across restart, backups (local/WebDAV/URL), library scan/cache/reindex/delete, local file streaming with Range/206/416, API errors, search validation, download queue, devices, OpenAPI | `tests/e2e/` |
| Library sync E2E | Git library merge/conflict flow; ADB library sync via fake adb CLI + mock ADB server | `tests/library_sync/` |
| Streaming library | SoundCloud progressive + HLS streaming: playlist parsing, DRM/encryption rejection, byte-range slicing, prefetch order, mid-stream errors, cache | `libs/soundcloud-rs/src/hls/tests/`, `src/client/stream.rs` |
| Protocol fixtures | SoundCloud transcoding selection/classification, YouTube initial-data/playlist parsing, SSH helpers, sync merge plan, API error mapping | module `#[cfg(test)]` in `src/` |
| Frontend shell | Audio engine pending seek/stop, player error/playlist logic, search request races, settings save/sync/diagnostics flow, WebSocket reconnect/stream, download dialog 409/validation | `frontend/src/**/*.spec.ts` |
| Structural guard | 250-line file limit | `tests/file_length.rs`, ESLint `max-lines`, `clippy.toml` |

## Commands

```bash
just test            # backend (root + soundcloud-rs lib) + frontend tests
just lint            # clippy + file-length guard + ESLint
cd frontend && yarn test --watch=false
cargo test
cargo test --manifest-path libs/soundcloud-rs/Cargo.toml --lib
```

`just test` runs in CI (`verify-release.yml`) before build.

## Deliberately removed

- `tests/project_integrity/` source/HTML/route scraping tests.
- Unit tests for stream-cache eviction internals, scanner helpers and library index sorting (covered by E2E library flow).
- Frontend specs for app-shell rendering, sidebar links, icons, notification timers, loading/retry interceptors, form validators, playlist URL util, waveform utils/services, wss scheme, proxy-checker dialog internals and ADB list click wiring.
