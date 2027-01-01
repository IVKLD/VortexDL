# VortexDL Developer Guide

This document provides a concise technical overview of the VortexDL architecture, database, pipelines, and frontend.

---

## 1. Project Structure

VortexDL is split into a **Rust Backend** and an **Angular Frontend**, compiled into a single self-contained binary at release time.

```
├── Cargo.toml                  # Backend dependencies
├── build.rs                    # Builds Angular frontend for release builds or when frontend/dist is missing
├── Justfile                    # Developer task runner (install, backend, frontend, dist)
├── src/                        # Rust backend
│   ├── main.rs                 # Minimal entry point (Args parse -> app::run)
│   ├── app/                    # Application lifecycle, AppState, bootstrap & background tasks
│   ├── api/                    # REST API, WebSocket & Swagger UI handlers
│   ├── cli/                    # CLI commands & argument handling
│   ├── downloader/             # Download queue, worker pool, cancellation & finalization
│   ├── events/                 # ServerEvent, operation progress, download items & OperationEmitter
│   ├── providers/              # SoundCloud/YouTube: search, playlists, stream URL resolution
│   ├── stream/                 # Playback HTTP proxy: Range/206, local files, YouTube, HLS, waveform, TTL cache
│   ├── search/                 # Track/playlist search, playlist resolution and search cache
│   ├── library/                # Catalog scanner, ID3 metadata, in-memory index and git/ADB library sync
│   ├── devices/                # Device registry, ADB transport & incremental sync engine
│   ├── backup/                 # Settings backup & snapshot management (Local, URL, WebDAV)
│   ├── settings/               # User settings model & reactive SettingsManager
│   ├── infra/                  # Infrastructure (redb storage, HTTP client & proxy pool, logging)
│   ├── domain/                 # Core domain entities (Track, AudioFormat, Platform)
│   ├── */error.rs              # Domain error enums per module (thiserror), mapped to ApiError in api/
│   └── terminal/               # Terminal spinners & multi-progress bars
├── libs/                       # Standalone crates (git submodules + local workspace members)
│   ├── soundcloud-rs/          # SoundCloud API client, stream resolution and HLS streaming
│   └── yt-audio-downloader-rs/ # YouTube search/stream/download client with chunked audio pipeline
└── frontend/                   # Angular 22 SPA (standalone components + signals, zoneless)
```

---

## 2. Backend Architecture

The backend follows a layered architecture where dependencies flow strictly downward:
Adapters (`api`, `cli`) → Application (`app`) → Domain Services (`stream`, `search`, `library`, `downloader`, `devices`, `backup`, `settings`) → Integrations (`providers`, `libs/soundcloud-rs`, `libs/yt-audio-downloader-rs`) → Infrastructure (`infra`) → Pure Leaf Types (`domain`, `terminal`).

`providers` only resolves remote metadata and stream URLs. HTTP transport belongs to `stream`; SoundCloud HLS parsing and byte-range streaming live in `libs/soundcloud-rs`, while YouTube extraction and chunked streaming live in `libs/yt-audio-downloader-rs`. The `events/` module defines `ServerEvent`, operation progress and download item payloads plus `OperationEmitter` over the infra event bus.

Error handling: each backend domain owns an `error.rs` with typed errors, mapped to HTTP responses through `ApiError` in `api/errors`. Background failures are logged with `tracing` and published to clients via `ServerEvent::Error`.

When SoundCloud returns `HlsStreamExpired` or `UpstreamStatus(401 | 403)`, `stream` evicts the cached stream, invalidates the SoundCloud HLS cache and retries resolution once.

### A. Infrastructure & Storage (`src/infra/`)
Powered by [redb](https://github.com/cberner/redb), a pure-Rust embedded key-value store. It persists user configurations and cached track file metadata. Also provides connection/proxy pools and structured logging.

### B. Library Catalog (`src/library/`)
Recursively scans music directories, parses ID3 tags and audio metadata, caches indexed files in redb, and maintains an in-memory `Library` index.

### C. Downloader Pipeline (`src/downloader/`)
Coordinates multi-stage downloads with concurrency limits, cancellation channels, and WebSocket progress events: `queue.rs` holds queue state, `service.rs` runs workers, `track.rs` resolves remote tracks via `providers`, and `types.rs` defines events/requests. Finished downloads are written with ID3 tags, added to the library index/cache and trigger device sync.

### D. Device Sync (`src/devices/`)
Monitors connected Android players/devices via ADB daemon sockets (`host:track-devices`):
1.  Scans external storage and SD card music directories.
2.  Computes diff against local library: pushes new tracks (`Artist/Track.mp3`) and removes deleted ones.
3.  Triggers Android media scanner broadcasts so tracks appear instantly in media players.

---

## 3. Frontend Architecture (`frontend/`)

Built with **Angular 22** using standalone components, Angular Signals and zoneless change detection (`provideZonelessChangeDetection`).

### A. Core Folders
*   `src/app/pages/`: Page components representing application views:
    *   `dashboard-view/`: Statistics dashboard, activity graphs and format breakdown.
    *   `search-view/`: SoundCloud/YouTube tracks and playlists search with filters and history.
    *   `playlist-view/`: Playlist details and tracks; route params are validated by a guard.
    *   `music-tracks-view/`: Catalog view of indexed local music with search, filter, sorting and bulk actions.
    *   `settings-view/`: Settings, ADB devices, network/proxy and library sync configuration.
*   `src/app/services/`: Domain-grouped business logic services:
    *   `downloads/`: `download-tracking.service.ts` (WebSocket download/operation state), `download-snapshot-sync.ts` (initial queue/syncing snapshot), `soundcloud-sync.service.ts`.
    *   `library/`: `music-library.state.ts` (reactive library state), tracks/actions/selection/search services.
    *   `library-sync/`: Git library sync status, planning and runner services.
    *   `notifications/`: `notification.service.ts` and `withNotification` operator for HTTP errors/success toasts.
    *   `player/`: `player.service.ts` (facade for state, queue and playlist), `player-playback.service.ts` (audio playback engine, errors, DRM handling, generation guards), `audio-engine.service.ts` (HTMLAudioElement wrapper), `player-queue.service.ts` (queue/shuffle).
    *   `playlist/`: `last-playlist.service.ts` (persisted last playlist), `playlist-cache.service.ts` (playlist cache).
    *   `restrictions/`: restricted/DRM track state.
*   `src/shared/services/`: `websocket.service.ts` (reconnecting WebSocket client) and `loading.service.ts` (global loading state).

### B. State Management (Signals)
All reactive states (such as active downloads queue, local library listing, search terms, and current playing tracks) are managed using Angular Signals (`signal()`, `computed()`), providing lightweight, zone-less state updates.

### C. Real-Time Communication (WebSocket)
`DownloadTrackingService` connects to the backend WebSocket endpoint `/api/download/events` through `WebSocketService`, which handles reconnects with exponential backoff. It processes `TrackUpdate`, `OperationProgress`, `SyncStarted`, `SyncFinished`, `Message` and `Error` events, updating UI progress bars/operations or pushing newly completed tracks into the local tracks signal. `DownloadSnapshotSync` seeds the current queue and syncing state over HTTP on startup.

### D. Playlist Resolution & Cache
The backend exposes `GET /api/playlists/resolve?url=...` and `GET /api/playlists/by-id?platform=soundcloud|youtube&id=...`. The frontend `/playlist` route is protected by a guard: invalid or missing params redirect to `/search`. `PlaylistViewState` uses a stale-while-revalidate cache (`PlaylistCacheService`): cached playlist details are shown immediately while fresh data is fetched and stored. The sidebar remembers the last/active playlist (`LastPlaylistService`, persisted in localStorage) and updates it only when a track is actually started.

### E. Error Handling & Loading
HTTP requests pass through `api`, `retry` and `loading` interceptors. `LoadingService` holds middleware-style loading state; requests marked with the `BACKGROUND_REQUEST` HTTP context token skip the global loading indicator (and retries). Frontend HTTP errors are surfaced via `withNotification` in services; subscriptions use observer objects with explicit `next`/`error` handlers and `logError('context')`. Uncaught runtime errors go through `GlobalErrorHandler`.

---

## 4. Source Size Limit

Every production/test source file (Rust, TypeScript, HTML, SCSS/CSS) is limited to 250 lines. This is enforced by `tests/file_length.rs`, `clippy::too_many_lines` (`clippy.toml`), and ESLint `max-lines` + SCSS/CSS check in `frontend/eslint.config.mjs`.

## 5. Developer Commands Cheatsheet

VortexDL relies on a `Justfile` to coordinate commands:

```bash
# Install dependencies for both Rust and Angular and enable git hooks
just install

# Enable git hooks only (runs \`just lint\` before every push)
just install-hooks

# Start backend in watch-reload mode (REST API on http://localhost:3200)
just backend

# Start frontend development server (with hot reload on http://localhost:4200)
just frontend

# Format backend and frontend files
just fmt

# Run backend tests: root crate + soundcloud-rs (see TESTING.md)
just test

# Frontend checks (lint + typecheck + production build)
cd frontend && yarn lint && yarn typecheck && yarn build

# Lint codebases: clippy + file-length guard + ESLint
just lint

# Build production executable with embedded frontend (located in target/release/vortex-dl)
just dist
```

The `.githooks/pre-push` hook runs `just lint` before every push; enable it locally with `just install-hooks`.

Releases are performed automatically when `dev` is merged into `main`.
