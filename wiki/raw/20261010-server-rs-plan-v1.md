| | |
|---|---|
| **Откуда** | /home/bazzoozza/.bb/thread-storage/server-rs-plan.md (bb thread thr_s5c5qm3src) |
| **Получен** | 2026-10-10 |
| **Кем опубликован** | агент-архитектор workflow Claude Code |
| **Редакция** | v1: сервер+демон, плагины в deno_runtime |
| **Язык** | отчёты агентов — английский, планы — русский |

# План переноса сервера и host-демона bb на Rust

Ветка: `server-rs`. Цель: один бинарник `bb` без Node в рантайме. Внутри него сервер (`apps/server`, `packages/db`, `domain`, `server-contract`) и host-демон (`apps/host-daemon`, `packages/host-*`, `agent-runtime`, `provider-bridge-*`). Плагины (`plugins/*`) работают без изменений во встроенном `deno_runtime`. Фронтенд `apps/app` остаётся на TS и раздаётся как готовая статика.

Исходные данные: семь карт подсистем (routes, realtime, daemon-protocol, db, plugins-host, services, packaging) и отчёт spike `f97dd9ea4` (`apps/server-rs/spikes/plugin-host`).

---

## 1. Итог spike: встроенный JS-рантайм

### Вердикт: **GO** (с оговорками)

Плагины останутся в процессе внутри встроенного `deno_runtime` 0.267 (V8 150, Node compat). Node-sidecar для хоста плагинов не нужен.

Что доказано:
- **Все 41 серверный бандл** плагинов (`.bundled-runtime/dist/server.js`) загружаются без изменений. **Все 7 host-артефактов** импортируются, включая bridge-ы acp, codex, pi и claude-code (2 МБ).
- Работают Node API, которые реально используют бандлы: `fs`, `child_process` (`spawn`, `execFile`), `crypto`, `os`, `path`, `util`, `stream`, `string_decoder`, `createRequire`, `Buffer`, `fetch`, таймеры, `AbortController`. Проблем ESM/CJS нет. Native addons не нужны: единственный, `better-sqlite3`, заменён шимом на `rusqlite`.
- Provider bridge под штатным worker entry SDK говорит JSON-RPC по stdio:
  - `initialize` отвечает;
  - `provider/installation/status` запускает `claude --version`;
  - `model/list` через `query()` из Claude Agent SDK запускает CLI `claude` и стримит.
- Реальная работа плагинов:
  - automations: миграции в WAL, CLI, обработчик `thread.deleted`, фоновый сервис с abort;
  - thread-list: KV и zod-ошибки;
  - workflows (QuickJS/wasm), push-notifications (undici), github (запускает `gh`).

### Цифры (32 ядра, release, prebuilt V8)

| Метрика | Без snapshot | Со snapshot |
|---|---|---|
| Бинарник (stripped, с ICU) | 139 МБ | 139 МБ |
| Старт до первого eval | 165 мс | 43 мс |
| RSS при старте | 68 МБ | 60 МБ |
| RSS, 4 плагина | 147 МБ | 147 МБ |
| RSS, все 41 плагин + 7 host-артефактов | — | 253 МБ |

- Первый ответ bridge (`initialize`): 297 мс во встроенном рантайме против 240 мс под Node. Около 200 мс уходит на парсинг и компиляцию 2 МБ `host.js`; это лечится V8 code cache.
- Сборка: чистая со snapshot 236 с и 5.2 ГБ target, инкрементальная 56–64 с. `deno_runtime` компилируется дважды (host и target).
- Нижняя граница размера после ручного урезания расширений (webgpu, ffi, kv, canvas): примерно **90–110 МБ**.
- Размер glue в spike: около 1.6k строк (JS 634, Rust 941).

### Что не работает или не проверено, и обходные пути

| Проблема | Статус | Обходной путь |
|---|---|---|
| Необработанные rejection одного плагина «протекают» в следующий вызов | воспроизведено | глобальный `unhandledrejection` handler с атрибуцией плагину (аналог `handleUncaughtException` + AsyncLocalStorage) |
| SQLite-шим: нет `Database.function/aggregate`, `bind`, BigInt/`safeIntegers`, Buffer-блобы приходят массивом чисел; `.pluck/.raw/.iterate` частично | известно | дописать шим (около 1–2k строк) и прогнать на нём harness-тесты 11 плагинов с `storage.database()`; `node:sqlite` (`DatabaseSync`, нужен provider-bridge-acp) направить на тот же шим или на штатный модуль deno |
| Hot reload: module map не выгружает модули | известно | версионированные URL `?bbPluginLoad=` (loader срезает query), как в Node сейчас; позже, по желанию, по воркеру на плагин (около 60 МБ RSS каждый) |
| `node:http2` / gRPC (environment-modal-sandbox) | **не проверено** | отдельный spike в волне 3; если сломано: патч в deno ext/node или Rust op-транспорт для gRPC. Худший случай: плагин временно помечен unsupported |
| `ws` поверх кастомного `tls.connect` + `@bb/tunnel-client` (connect) | **не проверено** | spike в волне 3; запасной путь: туннель connect через Rust-реализацию tunnel-client (она всё равно нужна демону), плагину отдать op |
| undici `EnvHttpProxyAgent` (account-pool, push-notifications) | работает частично (сервис push-notifications жил) | прогнать с прокси-переменными |
| Реальные ходы агента, HTTP route bridging (Hono `Context`) | не проверено | E2E со scripted-echo provider; Hono встраивается в JS-бутстрап (он уже в бандле SDK runtime) |
| Toolchain установки плагинов (npm 11.16, esbuild, tailwind oxide) | вне spike | v1: только prebuilt `.bundled-runtime` (marketplace/npm-tarball). Сборка из git/path позже: npm CLI под deno compat плюс скачиваемый бинарник esbuild |
| Snapshot: TS-исходники lazy-модулей надо транспилировать в `build.rs`; без явного `--target` host и target портят `librusty_v8.a` | обойдено | зафиксировать в build-скриптах и CI |

Проблемы окружения из spike, исправить до начала работ:
- `node_modules/.pnpm` перенесён в tmpfs `/tmp/claude-1000/nm/.pnpm` и подключён симлинком, после перезагрузки ссылки сломаются;
- `CARGO_HOME` и target лежат в `/tmp`;
- на диске около 2.5 ГБ свободно, а чистая сборка занимает 5+ ГБ.

### Запасные варианты (если в волне 3 вскроется no-go)

1. **Node-sidecar как хост плагинов.** Rust-сервер запускает `node plugin-host.mjs` с тем же набором ~35 ops по JSON-RPC через unix socket. Теряем цель «без Node», но не теряем остальной порт. Разрешено только как временная мера.
2. **Гибрид:** проблемные плагины (connect, modal-sandbox) переписать на Rust-ops или пометить unsupported, остальные остаются в deno.
3. Переписывать ключевые плагины (providers) на Rust **не рекомендуется**: это около 40k строк провайдерного кода, который активно меняется upstream.

---

## 2. Целевая архитектура

### 2.1 Cargo-workspace `apps/server-rs`

```
apps/server-rs/
  Cargo.toml                      # workspace; bb-wire подключается path-зависимостью ../tui/crates/bb-wire
  crates/
    bb-contract/       # serde-типы публичного API сверх bb-wire: hosts, files, desktop-browsers,
                       #   server-move, plugin catalog, skills-registry, error envelope
    bb-daemon-contract/# host-daemon-contract: ServerWsMessage/DaemonWsMessage, HostRpcCommand (73 варианта,
                       #   макро-таблица: transport/retryable/flushEventsBeforeResult/envLane),
                       #   HostDaemonInternalSchema, PROTOCOL_VERSION=230
    bb-bridge-protocol/# provider-bridge JSON-RPC (PROVIDER_BRIDGE_PROTOCOL_VERSION=2, delta grammar v2/v3),
                       #   DeltaAssembler
    bb-domain/         # доменные правила: ids, host-path (Windows-ключи), change-kinds, валидация
    bb-db/             # rusqlite: connection (PRAGMA + bb_host_path_key/contains), drizzle-совместимый
                       #   мигратор + bb migrate()-хуки, data-слой 44 таблиц, events, FTS5, maintenance, backup
    bb-thread-view/    # проекция таймлайна (порт packages/thread-view + services/threads/timeline*)
    bb-secrets/        # 0600-файлы, AES-256-GCM machine-environment (iv‖tag‖ct, AAD v1/v2), auth-secret
    bb-auth/           # совместимая с better-auth проверка и выпуск ключей bbde_/bbdh_ на таблицах user/apikey
    bb-realtime/       # NotificationHub-актор, DbNotifier-трейт, коалесинг thread-list, watch-interests,
                       #   terminal backpressure/flow-control, daemon-сессии и RPC-waiters
    bb-core/           # AppDeps-трейты (ThreadService, PluginHooks, EnvProviderRegistry, MachineProviderRegistry,
                       #   HostRpc, Notifier); разрывают циклы threads↔plugins↔machines↔hosts, threads↔environments
    bb-services/       # домены (по модулю на каталог services/*): hosts, machines, environments, projects,
                       #   terminals, interactions, providers, skills, system, ai, threads, server-move, plugin-catalog, install
    bb-server/         # axum: middleware (host guard, CORS, compression, error envelope, freeze, origin guard),
                       #   /api/v1, /internal, /ws, /ws/terminals, статика, installers
    bb-plugin-host/    # deno_runtime: ModuleLoader + import map, ~35 ops, жизненный цикл плагинов,
                       #   time-box (terminate_execution), better-sqlite3-шим, HTTP/WS bridge
    bb-js-runtime/     # общий билдер MainWorker + snapshot (используют plugin-host и js-worker)
    bb-agent-runtime/  # порт packages/agent-runtime: state machine thread/turn/steer, процесс провайдера
    bb-workspace/      # host-workspace: git/gh через CLI, provisioning, checkout-lock
    bb-watcher/        # notify + debouncer вместо @parcel/watcher и его Node-subprocess
    bb-terminal/       # portable-pty, scrollback 4 МиБ, flow control 1 МиБ/512 КиБ, DA-ответы
    bb-tunnel/         # tunnel-contract + tunnel-client (для connect-tunnel демона)
    bb-daemon/         # host-daemon: enroll, server-connection (WS + backoff), command router, runtime manager,
                       #   event-sink, plugin-host-manager, local-api, machine-auth-proxy, server-move агент
    bb-launcher/       # supervisor (бывший launcher.ts): runtime-файл, moved mode, app-update, config/env.json
    bb-config/         # env-vars.ts, runtime.ts (порты 38886/38887, ~/.bb, BB_DATA_DIR), managed config
  bin/bb/              # единственный бинарник: dispatch подкоманд
  js/                  # JS-бутстрап для snapshot: port plugin-api.ts/plugin-registration.ts, Hono, sqlite-фасад
  tests/differential/  # дифференциальный harness (см. §3)
```

Решение по `bb-wire`: на первом этапе подключаем path-зависимостью из `apps/tui`. Когда серверу понадобится строгая сериализация (`deny_unknown_fields`, пропуск `id` у system-сообщений), выносим его в `crates/shared/bb-wire` на уровне репозитория. TUI и сервер должны иметь **одну** копию типов.

### 2.2 Один бинарник: подкоманды

| Подкоманда | Заменяет | Назначение |
|---|---|---|
| `bb app` (или без аргументов из Electron) | `bb-app` launcher | supervisor: поднимает server и daemon, следит за `/health`, перезапускает, moved mode (410) |
| `bb server` | `bb-server` | только сервер |
| `bb host-daemon [join]` | `bb-host-daemon` | только демон (удалённые хосты) |
| `bb __plugin-host-worker <artifact> <pluginId> <gen> <dataDir> <tmpDir>` | `fork(bb-plugin-host-worker.mjs)` | deno-воркер host-entry плагина; IPC по JSON lines через `NODE_CHANNEL_FD` (deno его поддерживает) или по stdio |
| `bb __provider-bridge-worker <artifact> <pluginId> <dataDir>` | `node bb-provider-bridge-worker.mjs` | deno-воркер bridge-а, JSONL по stdio (контракт не меняется) |
| `bb <cli…>` | `host-daemon/dist/bb` (Node) | CLI, см. решение 6.2 |

- Supervisor запускает сервер и демон **отдельными процессами** через `current_exe()`. Так сохраняются изоляция падений, независимый рестарт, moved mode и сценарий «на удалённом хосте только демон». Режим «одним процессом» (два tokio-runtime) оставить как опцию для разработки и тестов.
- Воркеры плагинов и bridge-ей — отдельные процессы того же бинарника. Изоляция крашей и stdin/stdout сохраняются, а `agent-runtime` портируется без изменения протокола.
- Локальный хост общается с сервером по тому же реальному HTTP+WS `/internal` через loopback. Short-circuit по in-process каналам — только оптимизация, без неё всё должно работать.
- Демон кладёт в `BB_CLI_DIR` симлинк или копию `bb` (на Windows `bb.cmd` → `bb.exe`), чтобы агенты продолжали вызывать `bb …`.

### 2.3 Статика

- `apps/app/dist` вместе с `.br`/`.gz` встраивается в бинарник через `rust-embed`/`include_dir`. Переопределение с диска: `BB_APP_DIST_DIR`.
- Правила те же, что в `registerStaticAppRoutes`:
  - `/` отдаёт `index.html`;
  - защита от traversal;
  - выбор precompressed-варианта по q-значениям `Accept-Encoding`, только для сжимаемых типов;
  - `/assets/*`: `public, max-age=31536000, immutable`, неизвестный `/assets/*` даёт 404;
  - `*.html`: `no-cache`, weak sha256 ETag, 304;
  - остальное: `max-age=86400`;
  - SPA-fallback на `index.html`.
- Ассеты плагинов (`/api/v1/plugins/:id/assets/*`, `/plugin-app-assets/:hash/*`) отдаются отдельно, без сжатия JSON-компрессором.

### 2.4 Конфиг и данные (совместимость с `~/.bb`)

- Каталог данных, порты и env-переменные не меняются: `~/.bb` (dev `~/.bb-dev/<id>`, `BB_DATA_DIR`), порты 38886/38887, все `BB_*` с теми же правилами парсинга (булевы `true/1/yes/y`, bind host только `127.0.0.1|0.0.0.0`).
- Байт-совместимо читаем и пишем:
  - `bb.db` (+wal/shm), `host-id`, `auth.json`, `auth-secret`, `machine-environment-key`, `telemetry-id`;
  - `config.json`, `env.json`, `bb-app-runtime.json` (`entryPath` указывает на бинарник);
  - `server-moved.json`, `server-import.json`, состояние app-update, `daemon.lock`, `desktop-browser-broker.json`;
  - каталоги `attachments/`, `thread-storage/`, `plugins/<id>/{data.db,secrets,host-data,bridge-data,logs}`, `plugin-host-artifacts/`, `skills*/`, `logs/` (имена лог-файлов `server-stdio.log`, `host-daemon-stdio.log` сохраняются; `tracing-appender` вместо pino-roll).
- `install-cache/` переходит на бинарные артефакты. Старые tgz продолжаем раздавать в переходный период (см. §3.4).

---

## 3. Совместимость и проверка

### 3.1 Существующая БД и миграции drizzle

1. Каталог `packages/db/drizzle` (142 `.sql` и `meta/_journal.json`) встраивается **байт-в-байт** через `include_dir!`. В CI тест сверяет sha256 каждого файла с исходником; `.gitattributes -text` для `*.sql` защищает от CRLF.
2. Свой drizzle-совместимый runner (refinery/sqlx-migrate не подходят):
   - `__drizzle_migrations (id SERIAL, hash, created_at numeric)`;
   - сравнение по `MAX(created_at)` с `when`;
   - разбиение по `--> statement-breakpoint`;
   - одна транзакция;
   - INSERT `(sha256(file), when)`.
3. Обёртка bb `migrate()` портируется точно:
   - TEMP-таблицы `bb_migration_existing_installation` и `bb_migration_local_host` (их читают 0117 и 0134);
   - `PRAGMA foreign_keys=OFF` **вне** транзакции;
   - legacy-хуки 0015–0018, 0029–0032, 0033–0035, staging колонок для 0065 и 0120;
   - post-шаги `group_with_next` и keep-awake seed;
   - `validateAppliedMigrationHistory` с allowlist из `migration-history.ts`;
   - `validatePendingInteractionsSchema`.
4. Те же PRAGMA (incremental auto_vacuum, WAL, FK, NORMAL, cache −262144, mmap 1 ГиБ, busy 5000) и функции `bb_host_path_key`/`bb_host_path_contains`. `rusqlite` с `bundled` (SQLite ≥3.35, FTS5, JSON1), `functions`, `backup`.
5. **Политика схемы на время порта:** TS остаётся источником истины. Новые миграции пишутся только через drizzle-kit в `packages/db` и автоматически попадают в Rust через `include_dir`. Rust **отказывается стартовать**, если в БД есть миграция новее его журнала (как `warnAboutFutureAppliedMigrations`, только жёстко). После полного cutover — ручной SQL в том же формате журнала с `when > 1791414564985`.
6. Проверка:
   - golden-фикстуры из `test/migrate.test.ts` (5.2k строк);
   - прогон на копиях реальных БД (`~/.bb/bb.db` пользователя, 81 МБ) и diff `sqlite_master` и `__drizzle_migrations` между TS и Rust;
   - туда-обратно: Rust мигрировал → TS открывает и наоборот.

### 3.2 Дифференциальные и контрактные тесты

**Слой А. Схемы.**
- Turbo-задача генерирует JSON Schema из zod-схем `server-contract` и `host-daemon-contract` (генерируемый модуль gitignored, с явными inputs/outputs по правилам AGENTS.md).
- Rust-тесты проверяют, что каждый serde-тип bb-wire/bb-contract/bb-daemon-contract сериализуется в документ, валидный по схеме, и разбирает все примеры.
- Так ловится дрейф типов при синке upstream.

**Слой Б. Дифференциальный harness (`tests/differential`).**
- Один и тот же сценарий (последовательность HTTP-запросов и WS-сообщений) выполняется против TS-сервера и против Rust-сервера, у каждого своя копия одной и той же исходной БД.
- Ответы нормализуются: id, timestamps, ETag, порядок полей в `serde_json::Value`; затем diff статуса, заголовков (Content-Type, Cache-Control, Vary, envelope ошибок) и тела.
- Для WS сравниваются последовательности `changed`-сообщений с допуском на коалесинг 1000 мс.
- Источники сценариев:
  1. `tests/integration/helpers/api.ts` и `assertions.ts` (HTTP-only), к которым дописывается spawn-режим harness (около 500–800 строк);
  2. ~12 тестов на `startTestServer`, переключённых на `BB_TEST_SERVER_URL`;
  3. ~150 тестов на `app.request` через fetch-шим. Сидирование переносится на публичные API или на test-only seed endpoint (только в debug-сборке);
  4. **запись реального трафика:** tower-прокси перед TS-сервером в dev пишет пары запрос/ответ, потом они воспроизводятся против Rust (read-only GET безопасны всегда).
- Демон в E2E: **scripted-echo provider** (детерминированный bridge с директивами `delay:`, `approve:`, `call_tool:`…) с JSONL-записью.

**Слой В. Протокол демона.**
- Матрица {TS-сервер, Rust-сервер} × {TS-демон v230, Rust-демон v230}: session/open, events, tool-call, interactive-request, host-rpc по всем 73 командам, терминалы.
- Записанные транскрипты WS и `/internal/session/*` воспроизводятся против Rust с побайтовым сравнением JSON после нормализации.
- Conformance-наборы `provider-bridge-protocol/src/{testing,conformance}` (записанные транскрипты) прогоняются против `bb-bridge-protocol` и `bb-agent-runtime`.

**Слой Г. Плагины.**
- Harness-тесты 41 плагина прогоняются внутри встроенного рантайма против настоящих Rust-ops.
- Smoke `smoke-boot.mjs` (8 builtin-плагинов в состоянии running) и `smoke-tarball.mjs` адаптируются под бинарник.

**Слой Д. Безопасность.**
- Отдельная таблица тестов для `browser-request-guard`: Host, X-Forwarded-Host, Origin, порты приложения.
- Заголовки gate `x-bb-gate-auth`/`x-bb-gate-machine-id`: где TS их выставляет и вычищает — найти до волны 2. Поведение Rust должно совпадать один в один, тест идёт в дифференциальном harness.

### 3.3 Совместимость протокола демона

- Пока идёт порт, `HOST_DAEMON_PROTOCOL_VERSION` (230) **заморожен** на обеих сторонах. Rust говорит ровно v230. Подпротокол `bb-host-daemon.v1`, Bearer host key, `?sessionId`.
- Каждый bump протокола в upstream TS при синке делается одновременно в `bb-daemon-contract` (тест сверяет константу с `protocol.ts`).
- Ключи хостов: `bb-auth` повторяет алгоритм хеширования и хранения `@better-auth/api-key` (конфиги `daemon-enroll`/`daemon-host`, префиксы `bbde_`/`bbdh_`, поля таблицы `apikey`). Точный алгоритм надо снять с установленной версии better-auth и закрепить тестом: ключ, выпущенный TS, проверяет Rust, и наоборот.
- Self-update старого TS-демона: Rust-сервер в переходный период продолжает отдавать `/install/bb-app.tgz` (npm-пакет TS-хоста той же версии протокола). Новые демоны получают `/install/bb-<target>`. Демон v230-TS при несовпадении протокола обновится через tgz. Обновление «tgz → бинарь» делает отдельный одноразовый шаг install-скрипта.

### 3.4 Поэтапный cutover

Переключатель в TS-launcher: `BB_SERVER_IMPL=ts|rs` и `BB_DAEMON_IMPL=ts|rs`. Launcher запускает Rust-бинарник вместо `server/dist/index.js` или `daemon-bundle.mjs`. БД и файлы общие, поэтому откат — смена флага (новые миграции до cutover появляются только в TS, см. 3.1).

| Этап | Сервер | Демон | Плагины | Что включено |
|---|---|---|---|---|
| C0 | TS | TS | Node | baseline, запись трафика |
| C1 | Rust **shadow read-only** | TS | Node (TS) | Rust на соседнем порту на снапшоте БД; дифф GET-ответов |
| C2 | Rust | TS v230 | deno в Rust-сервере | ежедневное использование в dev; TS-сервер — откат |
| C3 | Rust | Rust (local), TS (remote) | deno + `__*-worker` | одиночный бинарник на локальной машине, удалённые хосты на старом демоне |
| C4 | Rust | Rust везде | — | новые install-скрипты, бинарные артефакты, Electron спаунит бинарник |
| C5 | — | — | — | удаление TS server/daemon из сборки форка; launcher и CLI на Rust |

---

## 4. Эпики

Объём: S ≤ 1.5k строк Rust / до 1 нед.; M 1.5–5k / 1–3 нед.; L 5–15k / 3–8 нед.; XL > 15k / > 8 нед.

### Волна 0. Фундамент

| # | Эпик | Цель | Объём | Зависит | Ключевые референсы | Критерий готовности |
|---|---|---|---|---|---|---|
| 0.1 | Workspace, окружение, CI | Скелет `apps/server-rs`, CI-runner (self-hosted, как `tui-ci.yml`), постоянные `CARGO_HOME`/target вне tmpfs, починка `node_modules` после spike, `--target` для V8 | S | — | `apps/tui/Cargo.toml`, `.github/workflows/tui-*.yml`, spike `build.rs` | `cargo build/test` зелёный в CI; чистая сборка воспроизводима |
| 0.2 | Схемы → JSON Schema | Turbo-задача генерации JSON Schema из zod (`server-contract`, `host-daemon-contract`) и schema-тесты в Rust | S | 0.1 | `packages/server-contract/src/public-api.ts`, `packages/host-daemon-contract/src/{commands,session}.ts` | тест валидирует все типы bb-wire; падает при дрейфе |
| 0.3 | Дифференциальный harness | Раннер сценариев против двух серверов, нормализатор, запись трафика tower-прокси, spawn-режим `tests/integration` | M | 0.1 | `tests/integration/helpers/{api,assertions,harness}.ts`, `apps/server/test/helpers/test-app.ts` | TS-vs-TS прогон даёт 0 диффов; 12 HTTP-тестов идут по URL |

### Волна 1. Данные и контракты

| # | Эпик | Цель | Объём | Зависит | Референсы | Готовность |
|---|---|---|---|---|---|---|
| 1.1 | bb-contract + bb-daemon-contract | Доописать публичные типы (hosts, files, desktop-browsers, server-move, catalog, skills-registry); весь host-daemon-contract (73 команды, WS-сообщения) | L | 0.2 | `apps/tui/crates/bb-wire`, `host-daemon-contract/src/*` | 100% schema-тестов; round-trip записанных WS-транскриптов |
| 1.2 | bb-db: connection + мигратор | PRAGMA, custom-функции, drizzle-runner, bb `migrate()` с legacy-хуками, валидация истории | M | 0.1 | `packages/db/src/{connection,migrate,migration-history}.ts`, `drizzle/` | golden из `migrate.test.ts`; реальная БД пользователя: diff `sqlite_master` = 0; TS↔Rust туда-обратно |
| 1.3 | bb-db: data-слой | 44 таблицы, events (`MAX+1` в BEGIN IMMEDIATE, INSERT OR IGNORE, rewrite generation, suffix delete), FTS5, retained outputs, pruning, maintenance, backup; DbNotifier после commit | XL | 1.2 | `packages/db/src/data/*` (21.5k), `notifier.ts` | порт ключевых тестов `packages/db/test`; equality-тесты TS/Rust на одной БД |
| 1.4 | bb-secrets + bb-auth | 0600-файлы, AES-GCM machine env (AAD v1/v2), better-auth-совместимые api-ключи | S | 1.2 | `secret-storage`, `machines/environment-storage.ts`, `machine-auth.ts` | ключ TS проверяется в Rust и наоборот; расшифровка существующих env |
| 1.5 | bb-domain | ids, host-path, change-kinds, доменная валидация | M | 1.1 | `packages/domain/src` | unit-паритет на фикстурах |

### Волна 2. HTTP-оболочка, realtime, `/internal`: Rust-сервер против TS-демона

| # | Эпик | Цель | Объём | Зависит | Референсы | Готовность |
|---|---|---|---|---|---|---|
| 2.1 | bb-server shell | axum, 11 middleware в порядке Hono, envelope ошибок, кастомный JSON-компрессор (br q4, ≥1 КиБ), статика, `/health`, `/install/version`, 404 envelope | M | 1.1 | `server.ts`, `browser-request-guard.ts`, `errors.ts`, `api-response-compression.ts`, `asset-content-encoding.ts` | security-таблица guard-ов, дифф статики и ошибок = 0 |
| 2.2 | bb-realtime | Hub-актор, `/ws` (9 targets, коалесинг 1 с, broadcast-сигналы), daemon-сессии, RPC-waiters, liveness 5 с, grace 30 с, watch-interests, shared ports | L | 2.1, 1.3 | `ws/*.ts`, `change-kinds.ts` | дифф WS-последовательностей; тесты правил `notifyThread` |
| 2.3 | `/internal` + протокол демона | enroll/enroll-key, session/open, **events** (1182 строки, side effects, 409-guard), tool-call (стрим), interactive-request, skills tree, plugin host artifacts, `/internal/ws` | L | 2.2, 1.4 | `internal/*.ts`, `ws/daemon-protocol.ts` | TS-демон v230 подключается к Rust, шлёт события; транскрипты совпадают |
| 2.4 | Терминалы | `/ws/terminals/:id`, replay 512 КиБ, byte-counted backpressure (1/32 МиБ, 1013), flow control с ack-stall 3 с, resize ownership, lifecycle | L | 2.3 | `terminal-session-lifecycle.ts`, `terminal-output-flow-control.ts`, `terminal-protocol.ts` | E2E: терминал через TS-демон в Rust-сервере, тесты медленного клиента |
| 2.5 | Read-only shadow (C1) | GET-маршруты threads/projects/environments/hosts/system на Rust поверх 1.3 | M | 2.1, 1.3 | `routes/*` | записанный трафик GET: 0 диффов |

### Волна 3. Хост плагинов на сервере

| # | Эпик | Цель | Объём | Зависит | Референсы | Готовность |
|---|---|---|---|---|---|---|
| 3.1 | bb-js-runtime | Продакшн-сборка deno_runtime: урезанные расширения, snapshot, V8 code cache, import map (`@get-bb/plugin-sdk`, `@bb/plugin-sdk`, `zod`, `better-sqlite3`), глобальный rejection handler | M | 0.1 | spike `src/{main,loader}.rs`, `build.rs` | бинарник ≤ 110 МБ; старт < 50 мс |
| 3.2 | Риск-spike-и | `node:http2`/gRPC (modal-sandbox), `ws`+`tls` (connect), undici proxy, HTTP route bridging | S | 3.1 | `plugins/connect/src/tunnel.ts`, `environment-modal-sandbox/providers/modal/client.ts` | для каждого: работает / обход выбран |
| 3.3 | Plugin API bridge | JS-бутстрап (порт `plugin-api.ts` и `plugin-registration.ts` в snapshot) + ~35 ops: log, settings, kv, sqlite-шим, realtime, events, hooks (с time-box), cron, background services, providers/env/machine/serverAccess/aiServices registry, ui.requestInput, mentions, agent tools, host RPC relay, cli | L | 3.1, 2.2 | `services/plugins/*`, `plugin-sdk/src/backend-contract.ts`, `host-policy.ts` | 41 плагин активируется; harness-тесты плагинов зелёные |
| 3.4 | better-sqlite3-шим полный | function/aggregate, bind, BigInt, Buffer, pluck/raw/iterate, транзакции; `node:sqlite` | M | 3.1 | spike `js/host.js`, плагины tasks/workflows/memory | 11 плагинов с `storage.database()` проходят тесты |
| 3.5 | plugin-service | установка из prebuilt-артефактов, активация, reload (версионированные URL), safe mode, settings/secrets, tokens, GC, dispose-порядок, атрибуция падений | L | 3.3 | `plugin-service.ts`, `plugin-runtime.ts`, `managed-plugin-artifacts.ts` | 27 маршрутов `/plugins*` в диффе = 0; reload без утечек |
| 3.6 | HTTP/WS/RPC/CLI плагинов | `/plugins/:id/http/*` (Request/Response в JS, Hono Context), WS upgrade в JS, rpc (local auth), cli с keepalive | M | 3.5 | `routes/plugins.ts` | account-pool, docs, tasks работают через Rust |

### Волна 4. Доменные сервисы (кроме threads)

| # | Эпик | Цель | Объём | Зависит | Референсы | Готовность |
|---|---|---|---|---|---|---|
| 4.1 | hosts + machines | enrollment, lifecycle, primary host, online-rpc, live-command (24 ч), file-stream, permission ceiling, bootstrap, reconnect, git-credentials | L | 2.3, 3.3 | `services/hosts`, `services/machines` | 23 маршрута hosts в диффе = 0 |
| 4.2 | environments + projects | engine, provisioning, hooks, workspace-read-cache, diff/status, PR; projects, sources, attachments (multipart), deletion | L | 4.1 | `services/environments`, `services/projects`, `routes/{environments,projects}.ts` | 48 маршрутов, дифф = 0 |
| 4.3 | files, desktop-browsers, prompt-history, thread-sections, queue | прокси host RPC и простые CRUD | M | 4.1 | `routes/files.ts`, `desktop-browsers.ts` | дифф = 0 |
| 4.4 | providers, skills, interactions, ai | реестр провайдеров, каталог моделей + prewarm, native roots, skills (frontmatter, registry proxy), PendingInteractionLifecycle, ai-registry | L | 3.3, 4.1 | `services/{providers,skills,interactions,ai}` | дифф = 0; тесты pending interactions портированы |
| 4.5 | system | settings, themes, ui-prefs, periodic sweeps (таблица из 19 job-ов), pruning, telemetry, usage limits, app-update API, stall monitor | L | 4.4 | `services/system`, `periodic-sweeps.ts` | 36 маршрутов, дифф = 0; sweeps по расписанию |

### Волна 5. Threads (ядро)

| # | Эпик | Цель | Объём | Зависит | Референсы | Готовность |
|---|---|---|---|---|---|---|
| 5.1 | bb-thread-view (проекция) | порт `packages/thread-view` и `services/threads/timeline*` с кэшами (moka) | XL | 1.3, 1.5 | `packages/thread-view/src`, `timeline.ts` | golden-сравнение timeline/outline на всех тредах реальной БД |
| 5.2 | Жизненный цикл тредов | create/send/fork/edit/archive, queued-message dispatch (wake kinds), dispatch hooks плагинов, retry, placement и provisioning, parent/child, titles, storage и orphan cleanup | XL | 5.1, 4.2, 4.4, 3.3 | `services/threads/*` (24.4k) | 62 маршрута threads: дифф = 0; E2E scripted-echo с TS-демоном |
| 5.3 | Cutover C2 | Rust-сервер + TS-демон в ежедневном использовании | S | 5.2, 3.6 | launcher `BB_SERVER_IMPL` | неделя без отката; все smoke зелёные |

### Волна 6. Демон на Rust

| # | Эпик | Цель | Объём | Зависит | Референсы | Готовность |
|---|---|---|---|---|---|---|
| 6.1 | Каркас демона | enroll, auth.json, lock (fd-lock), server-connection (WS + backoff), session/open с reconcile, event-sink (100 мс debounce, retry 30 с, flushEventsBeforeResult), local-api, machine-auth-proxy, runtime-shell-env | L | 1.1 | `apps/host-daemon/src/{start-host-daemon,server-connection,event-sink,app}.ts` | Rust-демон подключается к TS- и Rust-серверам (матрица) |
| 6.2 | bb-workspace + bb-watcher | git/gh через CLI, provisioning, file-команды (sha256 if-none-match, чанки 1 МиБ), notify-watcher, watch-set | L | 6.1 | `packages/host-workspace`, `host-watcher`, `watch-manager.ts` | онлайн-RPC команды: дифф ответов TS/Rust-демона = 0 |
| 6.3 | bb-terminal | portable-pty, scrollback, батчинг 4 мс, flow control, DA, 32 retained, Windows process groups | M | 6.1 | `terminals/terminal-manager.ts` | тесты флоу-контроля, vttest-подобный smoke |
| 6.4 | Воркеры JS | `bb __provider-bridge-worker` (JSONL stdio), `bb __plugin-host-worker` (протокол call/cancel/dispose/watch-*/lease-*/signal), кэш артефактов по digest, code cache | M | 3.1, 6.1 | `plugin-host-manager.ts`, `plugin-host-worker.ts`, `bridge-worker-entry.ts` | 7 host-артефактов работают; keep-awake и environment-git-worktree через Rust-демон |
| 6.5 | bb-bridge-protocol + bb-agent-runtime | DeltaAssembler, адаптер bridge→ThreadEvent, state machine thread/turn/steer, recovery, процесс провайдера, RuntimeManager | XL | 6.4 | `packages/agent-runtime`, `provider-bridge-protocol` | conformance-транскрипты совпадают; реальный ход claude-code/codex |
| 6.6 | Команды демона | 73 команды: thread.*, turn.submit, environment.attach, project.clone, workspace.*, provider.*, desktop.browser.*, injected skills, lifecycle scripts | L | 6.2, 6.5 | `command-handlers/*`, `command-dispatch.ts` | матрица {TS,Rust}×{TS,Rust} зелёная; C3 |
| 6.7 | connect-tunnel + desktop browser broker | bb-tunnel (tokio-tungstenite + hyper loopback proxy) | M | 6.1 | `connect-tunnel/index.ts`, `packages/tunnel-client` | шаринг портов работает |

### Волна 7. Дистрибуция и упаковка

| # | Эпик | Цель | Объём | Зависит | Референсы | Готовность |
|---|---|---|---|---|---|---|
| 7.1 | bb-launcher + bb-config | supervisor, runtime-файл, moved mode (410, exit 3), stop, env.json/config.json, app-update (in-process канал вместо Node IPC, атомарная замена бинарника в `~/.bb/app-versions`) | L | 5.3 | `packages/bb-app/src/launcher.ts`, `app-update/*`, `packages/config` | smoke-boot на бинарнике; апдейт и откат |
| 7.2 | CLI `bb` | busybox-dispatch; реализация по решению 6.2 | M–L | 3.1 | `apps/cli` | агенты вызывают `bb` без Node; CLI-тесты |
| 7.3 | Инсталляторы и артефакты | POSIX sh и PowerShell без Node, `/install/bb-<target>` + sha256/ETag, параллельная раздача tgz, systemd/launchd с `bb host-daemon`, self-update бинарником | M | 6.6 | `assets/install-machine.sh`, `install-machine-windows.mjs`, `bb-app-artifact.ts`, `protocol-self-update.ts` | enroll чистой VM; миграция npm-хоста на бинарь |
| 7.4 | plugin-catalog, install/update jobs, skills-registry | маркетплейсы (HTTP + git, прокси), иконки, jobs | M | 3.5 | `services/plugin-catalog`, `routes/plugin-*.ts` | 20 маршрутов, дифф = 0 |
| 7.5 | server-move | export/import архива (`@bb/server-archive` совместимо), freeze/fence, connect-hold, switch/retire, агент на демоне (systemd/launchd) | L | 4.*, 6.6 | `services/server-move`, `host-daemon/src/server-move` | перенос сервера TS→Rust и Rust→Rust |
| 7.6 | Electron | `bb-process.ts` спаунит бинарник; убрать `prepare-native-modules.cjs` и бандл bb-app/npm | S | 7.1 | `apps/desktop/src/{bb-process,main}.ts` | сборка dmg/AppImage/NSIS запускается |
| 7.7 | Cross-compile и релизы | linux x64/arm64, macOS arm64/x64, windows x64; кэш V8 | M | 0.1 | `tui-release.yml` | артефакты всех таргетов в релизе |

### Волна 8. Cutover и вывод TS

| # | Эпик | Цель | Объём | Зависит | Готовность |
|---|---|---|---|---|---|
| 8.1 | C4: всё на Rust | новые установки только бинарником | S | 7.* | неделя эксплуатации на всех хостах |
| 8.2 | C5: вывод TS | отключить сборку TS server/daemon в форке, оставить TS-пакеты, нужные плагинам и фронтенду (plugin-sdk, server-contract для schema-тестов) | S | 8.1 | CI без Node-рантайма сервера |

---

## 5. Оценка объёма

| Блок | Строк Rust (оценка) | Инженер-месяцы |
|---|---|---|
| Контракты (bb-contract, daemon-contract, bridge-protocol типы) | 10–14k | 1.5–2 |
| bb-db (мигратор + data-слой + secrets/auth) | 17–27k | 2–3 |
| HTTP-слой + realtime + `/internal` + терминалы | 12–16k | 2–3 |
| Хост плагинов (Rust) + JS-бутстрап | 6–9k Rust + 3–5k JS | 2–2.5 |
| Доменные сервисы (без threads) | 25–35k | 3–4 |
| Threads + проекция таймлайна | 30–40k | 4–5 |
| Демон (каркас, workspace, watcher, terminal, agent-runtime, команды, tunnel) | 30–40k | 4–5 |
| Упаковка (launcher, config, installers, CLI-dispatch, catalog, server-move) | 12–18k (+2k shell/ps1) | 2.5–3.5 |
| Тестовая инфраструктура (harness, golden, матрица) | 5–8k | 1–1.5 |
| **Итого** | **≈150–200k строк Rust** | **≈22–30 инж.-мес.** |

**Волн: 9 (0–8).** Видимые пользователю вехи: C1 после волны 2, C2 после волны 5, C3 после волны 6, C4 после волны 7.

### Риски по волнам

| Волна | Главные риски | Смягчение |
|---|---|---|
| 0 | Нехватка диска и tmpfs ломают окружение; 5+ ГБ target, 4 мин чистая сборка | постоянный cache вне `/tmp`, sccache, prebuilt V8, отдельный диск для runner |
| 1 | Байт-несовпадение миграций → `hash-mismatch`; пропущенные legacy-хуки портят старые БД; FK внутри транзакции → каскадное удаление; better-auth хеширование | include_dir + sha-тест; golden из `migrate.test.ts`; прогон на реальных БД; кросс-тест ключей; опция «минимальная поддерживаемая версия» |
| 2 | Дыры CSRF/DNS-rebinding из-за мелких отличий guard-ов; порядок notify после commit на многопоточном tokio; терминальный backpressure без `bufferedAmount`; конфликты маршрутов matchit (`/threads/count` vs `/threads/:id`, `{.+}`) | таблица security-тестов; hub — однопоточный актор, notify только после commit; byte-counted очереди; тест покрытия всех 278 путей |
| 3 | http2/gRPC и `ws`+`tls` под deno; re-entrancy JS→Rust→JS в hooks; дедлок изолятов сервера (tool-call с демона → плагин на сервере); hot reload без выгрузки; падение плагина валит процесс | spike-и 3.2 в начале волны; time-box через `terminate_execution`; plugin-isolate на выделенном потоке с async-очередью; версионированные URL; глобальный rejection handler; запасной Node-sidecar (§1) |
| 4 | Циклы threads↔plugins↔machines↔hosts; ~180 точек `notify*`; скрытые singleton-таймеры | трейты в bb-core с поздним связыванием; grep-чеклист точек notify; явное владение состоянием |
| 5 | Тонкие state machines (dispatch, retry, placement); проекция 17k строк должна совпадать байт-в-байт на старых событиях; lenient-декодинг старых payload | golden-сравнение на всех тредах реальной БД; запасной вариант — проекция в JS-изоляте (решение 6.1); пофазный порт за флагом |
| 6 | Совместимость portable-pty с node-pty (Windows, process groups); Node compat для claude-agent-sdk, codex, ACP (длинные stdio, сигналы); упорядочивание событий без журнала на диске; размер server-move | conformance-транскрипты; реальные ходы в E2E; матрица версий; server-move — последним |
| 7 | Миграция существующих npm-хостов на бинарь; Node IPC канала app-update; совместимость runtime-файла с Electron (foreign runtime); кросс-компиляция V8 (особенно Windows) | двойная раздача tgz/бинаря; in-process канал; тесты `foreign-runtime`; release-матрица заранее в волне 0/7.7 |
| 8 | Upstream продолжает менять TS (форк с `tui-upstream-sync.yml`); порт гонится за движущейся целью | см. решение 6.1: заморозка базовой версии или постоянный трекинг с schema-тестами как сигнализацией |

Сквозной риск — **движущийся upstream.** `origin/main` получает десятки PR в неделю (#5240–#5245 только за последние дни). Каждая волна должна заканчиваться ребейзом на свежий upstream и прогоном schema- и дифференциальных тестов. Иначе к волне 5 паритет будет потерян.

---

## 6. Решения, которые нужны от пользователя

1. **Стратегия относительно upstream.** (а) зафиксировать базовую версию bb (например, v0.45.x) и портировать её, синхронизируясь редко и крупно; или (б) постоянно трекать upstream: каждый синк порождает задачи на дрейф по schema- и дифф-тестам. Рекомендация: (б) для контрактов и миграций (они автоматизированы), (а) для логики сервисов с синком в конце каждой волны.
2. **Проекция таймлайна** (`thread-view`, ~21k строк TS): портировать на Rust (XL, быстрее и без JS на горячем пути) или сначала выполнять существующий TS в отдельном JS-изоляте и переписать позже. Рекомендация: начать с Rust, держать JS-вариант как запасной для C2.
3. **CLI `bb`:** (а) запускать существующий JS-бандл CLI во встроенном рантайме (`bb <cmd>` → deno, быстро, паритет сразу); (б) нативный Rust CLI на базе `bb-client` из TUI (около 48 команд, `plugin.ts` 2k строк). Рекомендация: (а) в C3–C4, затем (б) постепенно.
4. **Установка плагинов без Node:** v1 только prebuilt-артефакты (marketplace/npm-tarball) или сразу поддержка git/path-исходников со сборкой (npm под deno compat + скачиваемый esbuild + tailwind oxide). Рекомендация: v1 только prebuilt, `bb plugin build` для разработчиков временно требует Node.
5. **Модель изоляции плагинов на сервере:** один общий изолят (как сейчас в Node, ~250 МБ на все 41 плагин) или по воркеру на плагин (изоляция крашей и честный reload, примерно +60 МБ RSS на плагин). Рекомендация: общий изолят + версионированные URL, per-plugin — опция для сторонних плагинов.
6. **Минимальная поддерживаемая версия БД:** портировать все legacy-хуки миграций (0015–0035, 0065, 0120) или требовать сначала обновиться через последний TS-релиз. Рекомендация: портировать (это 1–2 недели), иначе пользователи старых установок застрянут.
7. **Размер бинарника:** допустимы ли 90–110 МБ (139 МБ без урезания)? Нужен ли отдельный «тонкий» бинарник для удалённых хостов (на демоне JS всё равно нужен для host-воркеров и bridge-ей, так что экономия небольшая)?
8. **Целевые платформы и Windows.** Какие таргеты обязательны в первом релизе (linux x64/arm64, macOS arm64/x64, windows x64)? Windows усложняет PTY, process groups, PowerShell-инсталлятор и кросс-сборку V8.
9. **Процессная модель:** сервер и демон — отдельные процессы одного бинарника под supervisor (рекомендация) или один процесс.
10. **Окно совместимости со старыми TS-демонами** (v230, npm `bb-app` на удалённых хостах): сколько релизов параллельно раздавать `/install/bb-app.tgz` и поддерживать автоматическую миграцию хостов на бинарь.
11. **Плагины с высоким риском** (environment-modal-sandbox через gRPC/http2, connect через `ws`+`tls`): допустимо ли временно пометить их unsupported в Rust-сборке, если spike 3.2 покажет проблемы, или они блокируют cutover.
12. **Протокол демона после порта:** оставить v230 навсегда или после C4 разрешить bump и упрощения (например, short-circuit для локального хоста).
13. **Ресурсы окружения:** выделить постоянное место под cargo cache и target (не tmpfs) и, возможно, отдельный диск или машину под self-hosted runner. Сейчас свободно около 2.5 ГБ, а одна чистая сборка занимает больше 5 ГБ.
