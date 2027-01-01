# Testing Strategy

VortexDL is a local application: a Rust binary (HTTP API, CLI, SQLite/redb state, filesystem library, ADB/Git sync) with an Angular UI shell embedded into it. Tests must protect real local workflows, not implementation trivia.

## Principles

- Test behavior through the real binary, filesystem, redb database, HTTP/WebSocket API and local mock servers. No network access in tests.
- Angular is a GUI shell: frontend is verified by lint, TypeScript typecheck and production build. Do not test helper functions, CSS, interceptors, icons, or component rendering trivia.
- Do not parse source files in tests (no "project integrity" string/HTML scans).
- Do not keep unit tests for private cache/helper details when the same behavior is covered by an integration scenario.
- Every fixed regression gets a test at the highest practical level: E2E for local workflows, library tests for parsers/streaming protocols; frontend changes are covered by lint, typecheck and production build.

## Layers

| Layer | What is covered | Where |
|---|---|---|
| System E2E | Real server process: settings CRUD + persistence across restart, backups (local/WebDAV/URL), library scan/cache/reindex/delete, local file streaming with Range/206/416, API errors, search validation, playlist resolve validation (url/by-id), download queue, devices, OpenAPI | `tests/e2e/` |
| Library sync E2E | Git library merge/conflict flow; ADB library sync via fake adb CLI + mock ADB server | `tests/library_sync/` |
| Streaming library | SoundCloud progressive + HLS streaming: playlist parsing, DRM/encryption rejection, byte-range slicing, prefetch order, mid-stream errors, cache | `libs/soundcloud-rs/src/hls/tests/`, `src/client/stream.rs` |
| Protocol fixtures | SoundCloud transcoding selection/classification, YouTube initial-data/playlist parsing, SSH helpers, sync merge plan, API error mapping | module `#[cfg(test)]` in `src/` |
| Frontend checks | ESLint, TypeScript typecheck and production Angular build | `cd frontend && yarn lint && yarn typecheck && yarn build` |
| Structural guard | 250-line file limit | `tests/file_length.rs`, ESLint `max-lines`, `clippy.toml` |

## Commands

```bash
just test            # backend (root + soundcloud-rs lib)
just lint            # clippy + file-length guard + ESLint
cd frontend && yarn lint && yarn typecheck && yarn build
cargo test
cargo test --manifest-path libs/soundcloud-rs/Cargo.toml --lib
```

CI (`verify-release.yml`) runs `just lint`, `just test` and `just dist` before release.

## Deliberately removed

- `tests/project_integrity/` source/HTML/route scraping tests.
- Unit tests for stream-cache eviction internals, scanner helpers and library index sorting (covered by E2E library flow).
- Frontend Vitest specs (removed) for app-shell rendering, sidebar links, icons, notification timers, loading/retry interceptors, form validators, playlist URL util, waveform utils, wss scheme, proxy-checker dialog internals and ADB list click wiring.
