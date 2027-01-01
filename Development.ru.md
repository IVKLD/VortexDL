# Руководство по разработке VortexDL

Технический обзор архитектуры бэкенда, базы данных, пайплайнов загрузки и фронтенда VortexDL.

---

## 1. Структура проекта

VortexDL разделен на **Rust Бэкенд** и **Angular Фронтенд**, которые при финальной сборке упаковываются в один исполняемый файл.

```
├── Cargo.toml                  # Зависимости бэкенда
├── build.rs                    # Собирает Angular-фронтенд для release или при отсутствии frontend/dist
├── Justfile                    # Список команд разработки (install, backend, frontend, dist)
├── src/                        # Исходный код бэкенда на Rust
│   ├── main.rs                 # Минимальная точка входа (Args parse -> app::run)
│   ├── app/                    # Жизненный цикл приложения, AppState, bootstrap и фоновые задачи
│   ├── api/                    # REST API, WebSocket и Swagger UI обработчики
│   ├── cli/                    # Команды и аргументы терминального режима
│   ├── downloader/             # Очередь загрузок, пул воркеров, отмена и финализация
│   ├── events/                 # ServerEvent, прогресс операций, элементы загрузки и OperationEmitter
│   ├── providers/              # SoundCloud/YouTube: поиск, плейлисты, резолв URL потоков
│   ├── stream/                 # HTTP-прокси воспроизведения: Range/206, локальные файлы, YouTube, HLS, waveform, TTL-кэш
│   ├── search/                 # Поиск треков/плейлистов, resolve плейлистов и кэш поиска
│   ├── library/                # Сканер каталога, ID3-метаданные, индекс и git/ADB-синхронизация библиотеки
│   ├── devices/                # Реестр устройств, транспорт ADB и инкрементальная синхронизация
│   ├── backup/                 # Резервное копирование и снимки настроек (Local, URL, WebDAV)
│   ├── settings/               # Модели настроек и реактивный SettingsManager
│   ├── infra/                  # Инфраструктура (хранилище redb, HTTP-клиент, пул прокси, логирование)
│   ├── domain/                 # Доменные сущности (Track, AudioFormat, Platform)
│   ├── */error.rs              # Доменные ошибки модулей (thiserror), маппятся в ApiError в api/
│   └── terminal/               # Спиннеры и прогресс-бары в консоли
├── libs/                       # Отдельные крейты (git submodules + локальные workspace members)
│   ├── soundcloud-rs/          # Клиент SoundCloud API, резолв потоков и HLS-стриминг
│   └── yt-audio-downloader-rs/ # Клиент поиска/стрима/загрузки YouTube с чанковым аудио-пайплайном
└── frontend/                   # Одностраничное приложение на Angular 22 (standalone, signals, zoneless)
```

---

## 2. Архитектура бэкенда

Бэкенд организован по слоистой архитектуре с направлением зависимостей строго сверху вниз:
Адаптеры (`api`, `cli`) → Приложение (`app`) → Доменные сервисы (`stream`, `search`, `library`, `downloader`, `devices`, `backup`, `settings`) → Интеграции (`providers`, `libs/soundcloud-rs`, `libs/yt-audio-downloader-rs`) → Инфраструктура (`infra`) → Чистые типы (`domain`, `terminal`).

`providers` отвечает только за получение метаданных и резолв URL потоков. HTTP-транспорт находится в `stream`; парсинг SoundCloud HLS и byte-range стриминг живут в `libs/soundcloud-rs`, а извлечение и чанковый стриминг YouTube — в `libs/yt-audio-downloader-rs`. Модуль `events/` определяет `ServerEvent`, прогресс операций, элементы загрузки и `OperationEmitter` поверх инфраструктурной шины событий.

Обработка ошибок: у каждого доменного модуля есть `error.rs` с типизированными ошибками, которые маппятся в HTTP-ответы через `ApiError` в `api/errors`. Фоновые ошибки логируются через `tracing` и публикуются клиентам через `ServerEvent::Error`.

При ответах SoundCloud `HlsStreamExpired` или `UpstreamStatus(401 | 403)` сервис `stream` сбрасывает кэш потока, инвалидирует HLS-кэш SoundCloud и однократно повторяет резолв.

### А. Инфраструктура и база данных (`src/infra/`)
Работает на чисто Rust встраиваемой СУБД [redb](https://github.com/cberner/redb). Сохраняет конфигурацию пользователя и кэшированные метаданные аудиофайлов. Предоставляет сетевые клиенты, пул fallback-прокси и структурированное логирование.

### Б. Каталог библиотеки (`src/library/`)
Рекурсивно сканирует директорию с аудиофайлами, считывает ID3-теги и аудиометаданные, кэширует результаты в redb и поддерживает оперативный индекс `Library` в памяти.

### В. Пайплайн загрузки треков (`src/downloader/`)
Координирует многоэтапную загрузку с контролем параллелизма, каналами отмены и WebSocket-событиями прогресса: `queue.rs` хранит состояние очереди, `service.rs` запускает воркеры, `track.rs` резолвит треки через `providers`, `types.rs` описывает события/запросы. После загрузки пишутся ID3-теги, обновляются кэш и индекс библиотеки, запускается синхронизация с устройствами.

### Г. Синхронизация с устройствами (`src/devices/`)
Отслеживает подключенные плееры и смартфоны через сокеты ADB-демона (`host:track-devices`):
1.  Сканирует внутреннюю память и SD-карты на устройстве.
2.  Вычисляет дифференциал с локальной библиотекой: передает новые треки (`Артист/Трек.mp3`) и удаляет удаленные локально.
3.  Отправляет Android-команду `media scan` для мгновенного обновления библиотек в музыкальных плеерах.

---

## 3. Архитектура фронтенда (`frontend/`)

Написан на **Angular 22** с использованием самостоятельных компонентов (standalone components), сигналов (Angular Signals) и zoneless-обнаружения изменений (`provideZonelessChangeDetection`).

### А. Структура исходного кода
*   `src/app/pages/`: Компоненты страниц:
    *   `dashboard-view/`: Дашборд статистики, графики активности и разбивка по форматам.
    *   `search-view/`: Поиск треков и плейлистов SoundCloud/YouTube с фильтрами и историей.
    *   `playlist-view/`: Детали и треки плейлиста; параметры маршрута проверяет guard.
    *   `music-tracks-view/`: Каталог локальных треков с поиском, фильтрацией, сортировкой и массовыми действиями.
    *   `settings-view/`: Настройки, ADB-устройства, сеть/прокси и синхронизация библиотеки.
*   `src/app/services/`: Сервисы бизнес-логики, сгруппированные по доменам:
    *   `downloads/`: `download-tracking.service.ts` (WebSocket-состояние загрузок/операций), `download-snapshot-sync.ts` (начальный снапшот очереди/синхронизации), `soundcloud-sync.service.ts`.
    *   `library/`: `music-library.state.ts` (реактивное состояние библиотеки), сервисы треков/действий/выделения/поиска.
    *   `library-sync/`: статус, планирование и запуск Git-синхронизации библиотеки.
    *   `notifications/`: `notification.service.ts` и оператор `withNotification` для HTTP-ошибок и уведомлений.
    *   `player/`: `player.service.ts` (фасад состояния, очереди и плейлиста), `player-playback.service.ts` (аудио-движок, ошибки, DRM, generation-защита), `audio-engine.service.ts` (обёртка над HTMLAudioElement), `player-queue.service.ts` (очередь/перемешивание).
    *   `playlist/`: `last-playlist.service.ts` (последний плейлист в localStorage), `playlist-cache.service.ts` (кэш плейлистов).
    *   `restrictions/`: состояние ограниченных/DRM-треков.
*   `src/shared/services/`: `websocket.service.ts` (WebSocket-клиент с переподключением) и `loading.service.ts` (глобальное состояние загрузки).

### Б. Управление состоянием (Angular Signals)
Все реактивные переменные (активные прогресс-бары, список треков, поисковые запросы) реализованы через легковесные Angular Signals (`signal()`, `computed()`), что минимизирует лишние перерисовки интерфейса и отказ от громоздкого RxJS там, где это оправдано.

### В. Поток событий реального времени (WebSocket)
Сервис `DownloadTrackingService` подключается к WebSocket-эндпоинту бэкенда `/api/download/events` через `WebSocketService`, который переподключается с экспоненциальной задержкой. Он обрабатывает события `TrackUpdate`, `OperationProgress`, `SyncStarted`, `SyncFinished`, `Message` и `Error`, обновляет прогресс-бары/операции в UI и добавляет завершённые треки в реактивный список без перезагрузки страницы. `DownloadSnapshotSync` при старте загружает текущую очередь и состояние синхронизации по HTTP.

### Г. Резолв плейлистов и кэш
Бэкенд предоставляет `GET /api/playlists/resolve?url=...` и `GET /api/playlists/by-id?platform=soundcloud|youtube&id=...`. Маршрут фронтенда `/playlist` защищён guard: невалидные или отсутствующие параметры перенаправляют на `/search`. `PlaylistViewState` использует stale-while-revalidate кэш (`PlaylistCacheService`): закэшированные детали показываются сразу, свежие данные загружаются и сохраняются. Сайдбар помнит последний/активный плейлист (`LastPlaylistService`, localStorage) и обновляет его только при реальном запуске трека.

### Д. Ошибки и загрузка
HTTP-запросы проходят через интерцепторы `api`, `retry` и `loading`. `LoadingService` хранит middleware-состояние загрузки; запросы с HTTP-контекстом `BACKGROUND_REQUEST` пропускают глобальный индикатор загрузки (и ретраи). Ошибки HTTP во фронтенде показываются через `withNotification` в сервисах; подписки используют observer-object с явными `next`/`error` и `logError('контекст')`. Необработанные ошибки рантайма логирует `GlobalErrorHandler`.

---

## 4. Лимит размера файлов

Каждый файл исходников/тестов (Rust, TypeScript, HTML, SCSS/CSS) ограничен 250 строками. Проверяется `tests/file_length.rs`, `clippy::too_many_lines` (`clippy.toml`), ESLint `max-lines` и проверкой SCSS/CSS в `frontend/eslint.config.mjs`.

## 5. Быстрые команды для разработчика

Управление процессами разработки осуществляется через `Justfile`:

```bash
# Установить зависимости бэкенда и фронтенда и включить git-хуки
just install

# Включить только git-хуки (перед каждым push запускается `just lint`)
just install-hooks

# Запустить бэкенд в режиме автоматической перезагрузки при изменении кода (API на порту 3200)
just backend

# Запустить фронтенд-сервер Angular (с горячей перезагрузкой на порту 4200)
just frontend

# Отформатировать исходный код бэкенда и фронтенда
just fmt

# Запустить тесты бэкенда: root-крейт + soundcloud-rs (см. TESTING.md)
just test

# Проверки фронтенда (lint + typecheck + production build)
cd frontend && yarn lint && yarn typecheck && yarn build

# Запустить линтеры кода: clippy + file-length guard + ESLint
just lint

# Собрать готовый оптимизированный релизный бинарник со встроенной веб-панелью
just dist
```

Хук `.githooks/pre-push` запускает `just lint` перед каждым push; включить локально — `just install-hooks`.

Релизы создаются автоматически при merge `dev` → `main`.
