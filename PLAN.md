# План устранения boilerplate и найденных проблем (аудит 2026-12-31)

Состав: **Frontend — 50 (F1–F50), Rust backend — 76 (B1–B76), тесты — 46 (T1–T46), конфиги/CI/Nix — 35 (C1–C35)**.  
`libs/yt-audio-downloader-rs` не трогаем. Коммиты и пуш — только по отдельной команде.

## Принципы выполнения

- Один пакет работ = один субагент и один логический набор файлов; пересекающиеся файлы не редактируются параллельно.
- Поведение, HTTP/JSON-контракты и API не меняем, кроме явно согласованных спорных пунктов.
- Файлы ≤250 строк; при превышении — делим по ответственности, а не сжимаем.
- Новые типы/enum/хелперы — в `models/`/`utils/` модуля или `shared/models`/`shared/utils`.
- После каждого пакета: `git diff --check`, линтеры/тесты/сборка затронутой части.
- `libs/soundcloud-rs` — отдельный submodule: изменения там оформляются отдельно.

---

## Этап 0. Подготовка и спорные решения

1. **Учесть незакоммиченные изменения waveform**: сейчас в рабочем дереве лежат `waveform.service.ts`, `waveform-api.service.ts` и их spec-файлы. Решить: закоммитить их отдельным baseline-коммитом до рефакторингов или включить в пакет работ.
2. **Сначала закрыть C19** (`typecheck` — no-op): перевести на реальную проверку `tsconfig.app.json` (+ spec), прогнать и зафиксировать реальные ошибки до основных правок.
3. **Согласовать спорные пункты** (рекомендации по умолчанию):
   - **T38** — оставить оба spec, но разнести ответственность: `waveform-api.service.spec` — HTTP-контракт/URL/метод/`BACKGROUND_REQUEST`; `waveform.service.spec` — только кэш; обновить `TESTING.md`.
   - **T37, T39, T40** — убрать тривиальные/дублирующие тесты (`normalize_waveform`, CSS-тест `list-view-shell`), shuffle-тест заменить на 3+ трека.
   - **T42** — live-network `libs/soundcloud-rs/tests/client.rs` перевести на mock/фикстуры или `#[ignore]`/manual-режим, разбить файл; не тащить сеть в `just test`.
   - **F1** — оставить в `PlayerService` только методы, реально используемые компонентами; убрать внутренние сквозные прокси.
   - **F17** — удалить алиасы моделей настроек (внутренние типы).
   - **B42/B47** — API-схемы/публичный API библиотеки не ломать; объединять DTO только если имена OpenAPI и публичные типы сохраняются.
   - **B60** — `MessageLevel::Warn` оставить, если это часть сериализуемого контракта; удалять только после проверки фронта/OpenAPI.
   - **B61** — удалить мёртвый `expected_size`/`SizeMismatch` без изменения поведения; реальную передачу размера не добавлять в эту задачу.
   - **B63/B64/B65** — `Client.proxy_url`, `Client::new()` и поля `SoundcloudSettings` не удалять без проверки публичного API/контракта фронта.
   - **B69** — подмену `permalink_url` проверить отдельно; если она нужна только для стрима — заменить отдельным полем и покрыть тестом.
   - **C31** — nix-алиасы оставить как compatibility layer и задокументировать.
   - **C34/C35** — триггеры/проверки release-workflow решить как процессный вопрос: не смешивать с boilerplate-чисткой.
4. **Базовый прогон**: `frontend lint/test/build/typecheck`, `cargo fmt --check`, `cargo clippy --all-targets --offline`, `cargo test --offline`, `soundcloud-rs --lib`, `file_length`, `git diff --check`.

---

## Этап 1. Frontend — код, шаблоны, стили

### 1.1. Мёртвый код, алиасы, дубли конфигурации компонентов
**F17–F26, F36–F37, F46–F50**
- F17 — удалить алиасы `UserSettingsRdo`, `UserSettingsDto`, `WebDavProviderPayload`.
- F18–F19 — убрать `HeaderService`, мёртвые `title` и `HeaderFeature.Sort`, почистить route data.
- F20 — удалить мёртвые Material-провайдеры и `_snack-bar.scss`/`_overrides.scss`.
- F21–F23 — удалить неиспользуемые `runtimeRestrictions`, `export` у `scrollStrategyProviders`, мёртвые `scroll-lock-active`/`--scroll-offset`.
- F24–F26 — заменить алиасы `MusicTracks`/`CustomRoutes`, удалить одночленный enum и мёртвые ассеты.
- F36–F37 — убрать двойное скрытие `active-downloads` и лишний выход `autoClose`.
- F46–F50 — удалить `isDevMode()`, мёртвую chunk-ветку, недостижимые ветки фильтра/диалога, лишнее условие `isDownloaded()`.

### 1.2. Дубли разметки и стилей
**F27–F35**
- F27 — общий компонент строки прогресса операции + единый поиск операции в `DownloadTrackingService`.
- F28 — переиспользовать `app-status-badge` в `proxy-checker-dialog`, вынести обновление статусов.
- F29 — общий шаблон элемента поиска, объединить ветки `playlist-view`, одна константа высоты строки.
- F30 — вынести общие SCSS-паттерны карточек, цветов платформ, заголовков диалогов и раскрытия плеера.
- F31 — общий компонент/директива поля пароля с кнопкой.
- F32 — `ng-template`/дочерний компонент для Local/Remote в диалоге конфликтов.
- F33 — объединить placeholder в `player-info`.
- F34 — статичный skeleton без shimmer-анимаций, общая геометрия карточки.
- F35 — общий компонент отображения ошибки signal-form поля.

### 1.3. Дублирование логики
**F3–F16**
- F3 — вынести общий сценарий sync `plan → resolveConflicts → apply` для Git/ADB.
- F4 — общий метод поиска трека для `getNextTrack`/`getPreviousTrack`.
- F5 — единое определение платформы/хоста через общие URL-хелперы.
- F6 — единый валидатор прокси; зафиксировать решение по `socks4`.
- F7 — убрать дублирование сброса/подписок/проверки `searchId` в `search-view.state`.
- F8 — использовать `isTrackLocal()` вместо локального `downloadedIds`.
- F9 — убрать ручное копирование `MusicTrack` из `DownloadItem`.
- F10 — общий util браузерного скачивания + единый `buildTrackStreamUrl`.
- F11–F12 — pointer/общий finish-drag в `player-dial`/`player-waveform`, константа `276.46`.
- F13 — общий helper copy-on-write для `Set`.
- F14–F15 — единый resolve restriction и helper tooltip для `null`.
- F16 — централизовать постановку загрузки/синхронизации в сервисе действий.

### 1.4. Прокси и границы ответственности
**F1–F2, F38–F45**
- F1 — убрать сквозные прокси `PlayerService`.
- F2 — заменить пустые наследники `BaseStorageHistoryService` фабрикой/настраиваемым сервисом.
- F38 — перенести открытие диалога конфликтов из `LibrarySyncService` в `LibrarySyncDialogsService`.
- F39 — вынести бизнес-оркестрацию sync/pull из `AdbDeviceListComponent` в state/сервис.
- F40 — развязать `TrackActionsService` с page-модулями и DOM.
- F41 — `Header` делегирует sync/настройки профильному сервису.
- F42 — разделить `SettingsService` и `SettingsTestingService` по файлам.
- F43 — перенести `withNotification` из `shared` в `app`.
- F44 — убрать мутацию `MusicTracksViewState` из `DownloadTrackingService`.
- F45 — убрать DOM-навигацию из `MusicTracksService.downloadDirect` (совместно с F10).

---

## Этап 2. Rust backend

### 2.1. Тонкие обёртки, мёртвый код, build
**B1–B4, B6–B14, B62–B64, B71–B73, B75–B76**
- B1–B2 — убрать тонкие `FileService`-обёртки в app и `soundcloud-rs`, оставить реальную логику.
- B3–B4 — удалить `AppState::events()` и лишний `library_service()`-прокси.
- B6–B9 — убрать провайдерные/сервисные pass-through и мёртвую фабрику `PlayerScanner`/`GenericMediaScanner`.
- B10 — вынести общий ADB shell-handshake helper, переиспользовать в `cayin.rs`.
- B11 — упростить `OperationProgress`/`ServerEvent::operation` (короткие конструкторы).
- B12–B14 — один набор конструкторов `ApiError`, убрать OpenAPI-алиасы, сделать `progress` не-async.
- B62–B64 — удалить неиспользуемый `Display`, проверить/убрать `Client.proxy_url` и `Client::new()` (с учётом публичного API).
- B71, B73 — почистить `[profile.dist]` и `build.rs` (проверка dist/поведение debug-сборки — отдельно согласовать).
- B72 — вынести `run_yarn` helper в `build.rs`, убрать лишний `rerun-if-changed`.
- B75–B76 — helper шага bootstrap-спиннера, почистить лишние `pub use`-реэкспорты.

### 2.2. Дублирование инфраструктуры и провайдеров
**B15–B22, B28–B30, B39–B50, B53–B54**
- B15 — общий helper fallback-через-прокси для SoundCloud/YouTube.
- B16 — убрать дублирование `ClientBuilder`/прокси-обвязки.
- B17 — `stream_source_from_track` в `soundcloud-rs`.
- B18 — единая классификация/политика транскодингов и DRM между app и библиотекой.
- B19 — один `ByteRange` в `soundcloud-rs` вместо копии в `src/stream/range.rs`.
- B20 — единые константы UA/таймаутов/кэша.
- B21–B22 — убрать лишние `#[serde(default)]` на `Option`/полях `UserSettings`.
- B28–B30 — общие хелперы хоста, SSH-порта и POSIX-экранирования.
- B39 — один helper `(size, mtime)`.
- B40 — один маппинг YouTube → доменный DTO.
- B41 — общий DTO/конструктор `ResolvedPlaylist`.
- B42 — проверить возможность общего базового DTO для `PlaylistSummary`/`PlaylistDetails` без изменения OpenAPI (спорно).
- B43 — типизировать platform через `SourcePlatform`/единый helper.
- B44 — общий обход протоколов и классификация в SoundCloud-модуле.
- B45 — общий timeout/status-mapping для backup-бэкендов и фабрика `WebDavBackend`.
- B46 — общий парсер known_hosts/ssh-keyscan/ключей.
- B47 — общие query-поля в `soundcloud-rs`, проверить алиасы (спорно).
- B48 — макрос/сокращение `From<...> for Identifier`.
- B49 — использовать `get_tag` вместо прямого `Tag::read_from_path`.
- B50 — единые `infra::now_*` helpers.
- B53 — helper «заполнить пустое из текущих настроек».
- B54 — упростить избыточные host-проверки в `soundcloud-rs`.

### 2.3. Sync/library/DB
**B23–B27, B31–B38, B51–B52, B66–B68**
- B23–B24 — generic-хелперы redb JSON-таблиц, один `apply_json_changes`.
- B25–B26 — переиспользовать `PendingStateChanges`/`flush_state_changes` и `local_base()` в reconcile/status.
- B27 — вынести общую часть применения плана sync для ADB/Git.
- B31 — единый `resolve_remote_music_dir`.
- B32 — единый `list_devices_sorted`.
- B33–B34 — общие helpers автозапуска git-sync и reindex-событий.
- B35 — общий оркестратор ADB-синхронизации и типизированный/константный статус.
- B36 — общий helper фонового запуска загрузки.
- B37 — helper update/publish для `DownloadQueue`.
- B38 — общий helper temp/atomic-write.
- B51–B52 — helpers ключа локального трека и множества ключей часов.
- B66 — перенести `verify_audio_file` в `TrackDownloader`, убрать из провайдеров.
- B67 — вынести настройки/проверку custom path из `DeviceService::get_device_storages` в storage-модуль.
- B68 — перенести device-sync handlers в `handlers/devices`.

### 2.4. Ошибки, API, async, контракты
**B5, B55–B61, B65, B69–B70, B74**
- B5 — хранить готовые сервисы в `AppState`, убрать повторную сборку (включая `DeviceService` в downloader).
- B55 — убрать дублирующий путь `SearchError::SoundCloud`/`ProviderError::SoundCloud`.
- B56 — одна таксономия `LibraryError`/`MetadataError`.
- B57 — убрать дублирующий `ProviderError::UpstreamStatus`/ручной маппинг.
- B58 — убрать строковую обёртку `DeviceError::LibrarySyncFailed`.
- B59 — один маппинг DRM/encryption-ошибок в API.
- B60–B61 — решение по `MessageLevel::Warn` и чистка мёртвого `expected_size`/`SizeMismatch`.
- B65 — не удалять неиспользуемые backend-поля `SoundcloudSettings` без согласования фронт-контракта.
- B69 — проверить и убрать подмену `permalink_url` URL'ом стрима.
- B70 — заменить блокирующие `std::fs`/`Command` в async-путях на `tokio`/`spawn_blocking`.
- B74 — оставить ручной OpenAPI-список как есть или задокументировать порядок обновления (низкий приоритет).

---

## Этап 3. Тесты

### 3.1. Player-тесты
**T1–T5, T14**
- Вынести общий `AudioEngineMock`, `createPlayerTestBed`, фикстуры `makeTrack`/`makePlaylist`, моки notification/probe, единый `flushPromises/settle`; свернуть повторяющийся DRM-arrange.

### 3.2. Settings/WebSocket/search/download-тесты
**T6–T12, T38–T41, T45**
- T6 — общий `fake-websocket` helper.
- T7–T9 — общая настройка HTTP/TestBed, matcher-хелперы, `makeSettings(overrides)`, убрать лишние `structuredClone`.
- T10 — фикстуры `library-sync-section` и полный reset моков.
- T11–T12 — `render(track)` без побочных `detectChanges`, минимальный harness `download-dialog`.
- T38–T41 — разделить/почистить waveform, list-view-shell, shuffle и websocket/settings дубли (по решениям этапа 0).
- T45 — разделить `settings.flow.harness.ts` на фикстуры/fake WS/async/настройку.

### 3.3. Rust e2e/library_sync-хелперы
**T13, T16–T25**
- T13 — убрать локальную `put` в `library.rs`.
- T16–T17 — один `reindex`, общий `test_client` в `tests/common`.
- T18–T19 — общие `get_json`/`post_json`/`get_settings`/`update_settings`.
- T20 — фикстура probe-track + константа `PROBE_TRACK_ID`.
- T21–T23 — общие фикстуры laptop/conflict, `append_bytes`, read/write/bump manifest.
- T24 — общий `assert_device_error_body`.
- T25 — общий `assert_expected_settings`.

### 3.4. Rust unit/libs test support
**T15, T26–T37**
- T15 — убрать/заменить тонкие тестовые обёртки.
- T26 — один тест `parses_byte_ranges` после B19.
- T27–T29 — table-driven фикстуры протоколов/DRM/транскодингов.
- T30–T32 — helpers для sync-plan, auth, API-errors-тестов.
- T33–T35 — общие MP4/HTTP mock-хелперы, вынести `hls/tests/support.rs`.
- T36–T37 — убрать тесты приватного кэша/тривиальный `normalize_waveform` (по решению).

### 3.5. Live-тесты и структурные guard'ы
**T42–T44, T46**
- T42 — `soundcloud-rs/tests/client.rs`: убрать live-сеть/тавтологии, mock/fixtures, разбить <250.
- T43 — расширить `tests/file_length.rs` (libs-тесты, `frontend/*.mjs`).
- T44 — убрать общий `#![allow(dead_code)]` в `tests/common`.
- T46 — разбить монолитные тесты/подготовить место под вынесенные хелперы.

---

## Этап 4. Конфиги, скрипты, CI, Nix

### 4.1. Frontend-конфиги
**C3–C7, C11–C19, C23, C25**
- C3–C5 — почистить tsconfig/angular.json (лишние опции, мёртвые алиасы, дубли `sourceMap`/`namedChunks`, `newProjectRoot`, `packageManager`).
- C6–C7 — общая константа опций `no-multiple-empty-lines`, общий helper для ESLint-правил.
- C11 — не запускать линт дважды в build/CI.
- C12–C15 — убрать избыточный `no-explicit-any`, placeholder-компоненты, legacy `getSourceCode()`, мёртвую `@Input`-ветку.
- C16–C18 — проверить/убрать `@angular/language-server`, `@types/node`, скрипт `"ng": "ng"`.
- C19 — починить `typecheck` (выполняется в этапе 0 как блокирующий).
- C23, C25 — почистить `tsconfig.spec.json`, переименовать проект `voltexdl` → `vortex-dl` (если согласовано).

### 4.2. Root/build/scripts
**C1, C2, C8, C9, C20–C22, C24, C26–C27**
- C1 — удалить дубли `.gitignore`.
- C2 — убрать дублирующий release-профиль из `.cargo/config.toml`, решить судьбу `mold`.
- C8 — объединить/алиасить `build` и `dist`, обновить документацию/CI.
- C9, C26–C27 — единый механизм бампа версии/обновления `Cargo.lock`/`nix/package.nix`; убрать `|| true`; синхронизировать nix на 0.5.1.
- C20 — починить/удалить `shell.nix`.
- C21 — удалить или начать использовать cargo-dist (`dist-workspace.toml`, `profile.dist`, ignore-записи); согласовать с B71.
- C22 — удалить/обобщить `scripts/sync-submodule.sh`.
- C24 — привести README/rust-toolchain/CI к одной версии Rust.

### 4.3. Nix-модули
**C28–C33**
- C28–C30 — вынести общие опции/service-конфигурацию home-manager/NixOS, убрать дублирующий PATH/android-tools (udev оставить).
- C31 — оставить/задокументировать compatibility-алиасы.
- C32 — обновить описание flake.
- C33 — проверить/убрать ручной `PKG_CONFIG_PATH` в devshell.

### 4.4. CI/workflow
**C10, C34–C35**
- C10 — при желании общий composite action для setup-шагов.
- C34 — определить один основной путь триггера релиза/защиту от двойного запуска.
- C35 — решить, проверять ли `main`/теги так же, как `dev`.

---

## Этап 5. Порядок выполнения и зависимости

1. **Волна 0:** спорные решения + C19 (реальный `typecheck`) + базовый прогон.
2. **Волна 1 (параллельно):**
   - Frontend 1.1 (мёртвый код/алиасы);
   - Rust 2.1 (тонкие обёртки/мёртвый код/build);
   - безопасные конфиги 4.1 (кроме C25, если влияет на маршруты/сборку).
3. **Волна 2 (параллельно):**
   - Frontend 1.2 (разметка/стили);
   - Rust 2.2 (инфраструктура/провайдеры);
   - Rust 2.3 (sync/library/DB) — последовательно с 2.2, если пересекаются файлы `library/sync`.
4. **Волна 3 (параллельно):**
   - Frontend 1.3–1.4 (логика/границы);
   - Rust 2.4 (ошибки/API/async) — после 2.2–2.3, где есть зависимости.
5. **Волна 4:** тесты 3.1–3.5 — после соответствующих production-пакетов:
   - FE-тесты после 1.1–1.4;
   - Rust-тесты после 2.1–2.4 (T26 строго после B19, T27–T29 после B18/B44);
   - структурные guard'ы после разбиения файлов.
6. **Волна 5:** конфиги 4.2–4.4; пересекающиеся C2/B71, C8/C11/C24, C9/C26/C27, C10/C34/C35 объединять в один пакет с одним владельцем.
7. **Финал:** `TESTING.md`, README, проверка лимитов, полный набор проверок, финальный отчёт.

### Обязательные проверки после каждого пакета

- Frontend: `yarn lint`, `yarn test --watch=false`, `yarn build`, `yarn typecheck` (уже реальный), `git diff --check`, `wc -l` ≤250.
- Rust: `cargo fmt --all -- --check`, `cargo clippy --all-targets --offline -- -D warnings`, `cargo test --offline`, `cargo test --manifest-path libs/soundcloud-rs/Cargo.toml --lib`, `cargo test --test file_length`; при необходимости e2e без ADB.
- Финально: `just lint`, `just test`, `git diff --check`, проверка отсутствия lazy loading и несогласованных изменений контрактов.

Коммиты/пуш — только после отдельного подтверждения. Перед стартом нужно твоё «ок» по плану и решения по спорным пунктам этапа 0.
