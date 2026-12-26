| | |
|---|---|
| **Откуда** | /home/bazzoozza/.bb/thread-storage/server-rs-plan-v2.md (bb thread thr_s5c5qm3src) |
| **Получен** | 2026-10-10 |
| **Кем опубликован** | агент-архитектор workflow Claude Code |
| **Редакция** | v2: клиенты только TUI+мобилка, без JS-рантайма |
| **Язык** | отчёты агентов — английский, планы — русский |

# План переноса bb на Rust, v2: только TUI и мобилка

Ветка `server-rs`. Заменяет охват `server-rs-plan.md` (v1). Новое условие пользователя: веб-платформа как продукт не нужна. Работать должны два клиента:

- Rust TUI (`apps/tui`). Набор маршрутов, которые он вызывает, точно известен из `bb-wire`/`bb-client`.
- Мобилка (`apps/mobile`).

Цель та же: один бинарник `bb` без Node в рантайме. Всё, что не нужно этим двум клиентам, выбрасывается или откладывается.

Источники: v1-план, spike `f97dd9ea4` и пять карт (mobile, tui-usage, server-scope, plugins-scope, daemon-scope).

---

## 1. Ключевая развилка: мобильное приложение

**Факт (проверено).** `apps/mobile` — это оболочка над WebView. `app/index.tsx` перенаправляет на `/webview`, а `ProfileWebViewScreen.tsx` грузит `${serverUrl}/<path>`, то есть полный SPA `apps/app`, который раздаёт сервер. Внутри страницы работают треды, таймлайн, композер, approvals, список тредов, проекты, плагины и настройки.

Нативный код занимает около 10k строк значимой логики:
- pairing (Direct URL и bb connect);
- список серверов и настройки устройства;
- push, deep links, share intent, quick actions;
- баннер соединения.

Сам по себе нативный код вызывает немного:
- `GET /health`;
- `GET /api/v1/system/config`;
- `GET /api/v1/threads/:id`;
- RPC `push-notifications` `pushSubscriptions.add|list|remove`;
- `/ws` с target `system` и сигналом `thread-open`.

Нативный UI тредов существовал. Коммит `15e87df42` (2026-08-26, #2515) удалил около 79k строк non-test, из них около 42k относятся к сценарию работы с тредами. Тот код был построен на `@bb/client-core`, `@bb/thread-view`, `@bb/core-ui` и `@bb/sdk`, и эти пакеты живы.

### Вариант A: оставить WebView

**Что должен сервер:**
- Раздавать собранный `apps/app/dist`. Node нужен только на этапе сборки, статика встраивается в бинарник (v1 §2.3).
- Поддерживать практически всю публичную поверхность web UI:
  - web UI вызывает не меньше 120 различных методов SDK: threads 305 вызовов, system 212, hosts 139, projects и environments по 60;
  - ассеты UI плагинов (`/plugin-app-assets/*`, `/plugins/:id/assets/*`);
  - `/plugins/:id/http/*`;
  - `/files/*`, `tabs`, `pane-action`, `conversation-outline`, `preferences/ui`;
  - appearance и themes, управление skills, voice-transcription;
  - `/ws/terminals`, все сигналы realtime;
  - 12 дополнительных команд демона (запись файлов, skills, clone и т.п.).
- Сайдбар web UI — это UI плагина `thread-list`, поэтому его app.js и RPC нужны обязательно.

**Объём:** к минимальному серверу добавляется около 130–180 маршрутов. Это примерно +25–35% работы над сервером, то есть **+4–6 инж.-мес.**

Главная цена — **постоянная**. Каждый синк с upstream меняет web UI, и Rust-сервер должен догонять все его вызовы. Две поверхности (TUI и веб) приходится держать совместимыми одновременно.

**Мобилка:** 0 работы.

### Вариант B: нативная мобилка для тредов и чата

**Что должен сервер:** только набор маршрутов TUI плюс push RPC, `/health`, `system/config`, сигнал `thread-open`, envelope `410 server_moved` и заголовки gate. Web UI, статика, ассеты UI плагинов, `/plugins/:id/http`, `/files/*`, `tabs`/`outline`/`ui-prefs`, а также `packages/mobile-bridge` и `apps/app/src/lib/native-shell` выбрасываются целиком.

**Мобилка:** восстановить нативный UI тредов из `15e87df42^` и обновить его под текущие контракты (дрейф за 1,546 коммитов). Около 25–35k строк TS, **1.5–3 инж.-мес.** вместе с Maestro e2e. Писать с нуля на `client-core` — 3–5 инж.-мес.

Нативная оболочка (pairing, connect-сессия, push, серверы) остаётся. `ProfileWebViewScreen` и bridge заменяются нативными стеками: список тредов, тред, новый тред.

**Что теряется в мобилке v1:** файловый браузер, diff, терминалы, UI плагинов и серверные настройки. В старом коде всё это было, поэтому возвращать можно поштучно позже.

**Важное свойство варианта B.** Нативная мобилка ходит в тот же HTTP API, что и сегодняшний TS-сервер. Поэтому её можно делать **параллельно** с портом сервера, против TS-сервера, без взаимных блокировок.

### Рекомендация: **B**

- Она согласуется с решением «веб не нужен».
- На сервере экономит больше, чем стоит мобилка: 4–6 против 1.5–3 инж.-мес.
- Главное — убирает постоянную гонку за web UI: у сервера остаётся один контракт (`bb-wire`) для двух клиентов, которые мы контролируем.

Если мобилка должна работать против Rust-сервера до готовности нативного UI, есть временная мера A′: раздать `apps/app/dist` и мириться с тем, что часть экранов web UI падает на отсутствующих маршрутах. Делать это только по необходимости.

---

## 2. Что выбрасываем

Строки — non-test TS. «Отложено» означает, что подсистема не входит в v1, но архитектура её не исключает.

| Подсистема / маршруты / плагины | TS, строк | Почему не нужно |
|---|---|---|
| Web UI как продукт: статика `apps/app`, ассеты UI плагинов, `/plugins/:id/http/*` + plugin WS, `/files/*` (8) + file-previews, `tabs`, `pane-action`, `conversation-outline`, `events`/`events/wait`, `preferences/ui` (3), appearance, experiments, themes CRUD, voice-transcription, ai-services | ~3–4k сервер + часть thread-view | вариант B: потребителя нет |
| `packages/mobile-bridge`, `apps/app/src/lib/native-shell` | ~0.8k | существуют только ради WebView |
| desktop-browsers: маршруты (11), сервис, broker демона, плагин browser-automation | 0.7k + 0.34k + 3.9k | Electron и браузерная автоматизация |
| Electron app-update, launcher-channel, `/system/app-update*`, mobile-app-releases, telemetry, legacy-automations-export | ~1.1k | нет Electron; одноразовая миграция |
| server-move: сервисы, маршруты, internal, агент демона, freeze middleware, 6 команд | 4.8k + 3.9k | клиенты только следуют 410; перенос сервера не нужен |
| Маркетплейс: plugin-catalog, marketplaces, install/update jobs | 3.6k | сторонних плагинов в v1 нет (решение 2) |
| Прокси и установка skills-registry | 1.5k | web-настройки |
| Мульти-машина: machine providers (modal и др.), bootstrap, reconnect, manual enrollment, install.sh/ps1/bb-app.tgz, join-codes, удалённые маршруты hosts (~15), self-update демона, node-artifact-cache | ~2.5k + 0.55k | v1 работает на одной машине (§4); **отложено** |
| Транспорт сервер↔демон: `/internal/*`, `/internal/ws`, daemon-protocol, online-rpc, live-command(-wait), file-stream, enroll, auth-state, event-sink-транспорт, server-connection/client, better-auth ключи `bbde_`/`bbdh_` | ~3k демон + ~3.5k сервер | один процесс (§4) |
| Туннель connect для шаринга портов (демон) + host-shared-ports | 0.85k + tunnel-client/contract 0.9k | только `bb connect expose` |
| `local-api` демона, machine-auth-proxy, `host.pick_folder` | 0.7k | desktop/localhost; удалённые хосты |
| deno_runtime, JS-бутстрап, ~35 ops plugin API, шим better-sqlite3, Hono bridge, hot reload, spike-и http2/undici/ws+tls | v1: 6–9k Rust + 3–5k JS | плагины переносятся на Rust, провайдеры нативные (§5) |
| Плагины: monaco-editor, pdf-preview, theme-preview, inline-vis, agent-annotations, plugin-api-docs/tester, side-chat, docs, tasks, workflows, prompt-library, account-pool, environment-modal-sandbox, storage-retention, scheduled-send, github, memory, bb--provider-usage | ~45k сервер+UI | веб-UI, dev-инструменты, ниша |
| Команды демона, нужные только web UI: write_file/mkdir/move/remove, write/delete/install skills, project.clone, provider.installation.run, discover_repos | ~1.1k | **отложено**; `remove_path` для очистки orphan-ов оставить внутренним вызовом |

**Итог.** Из примерно 115k TS сервера и демона в порт идёт около **70–75k**. Из ~41 плагина остаются около 15, все переписываются на Rust.

---

## 3. Что остаётся: минимальный сервер+демон

### Маршруты (≈80)

- **71 маршрут `/api/v1`, которые использует TUI.** Полный список — в карте tui-usage:
  - system 8;
  - projects 9 (включая `sidebar-bootstrap`);
  - threads 20, queued-messages 6, interactions 4;
  - environments 8, hosts 4, terminals 3;
  - plugins 9.
- `GET /health`, `/ws` (targets thread-list, project-list, environment-list, host-list, system, thread-detail; сообщения `changed`, `pong`, `plugin-signal`, `thread-open`), `/ws/terminals/:id` (ack и visibility flow control).
- Для мобилки:
  - RPC `push-notifications` (3 метода);
  - сигнал `thread-open`;
  - `410 server_moved` (только формат envelope);
  - приём `x-bb-app-surface`.
- **Дёшево и полезно для нативной мобилки** (решение 9). Методы уже определены в `bb-wire`, но TUI их не вызывает: `edit-message`, `retry`, `fork`, `compact`, `thread-sections` (4), `GET /projects`. Это ещё около 10 маршрутов.
- `GET /plugins/contributions`, settings, enable/disable — над **статическим реестром встроенных** Rust-плагинов. Формат ответа сохраняется, чтобы TUI не менялся.

### Домены

- **db:** мигратор drizzle с совместимостью с существующим `bb.db`; data-слой только для используемых таблиц.
- **threads:** жизненный цикл, queue/dispatch, retry, placement, parent/child, titles, storage.
- **Проекция таймлайна:** `timeline` и `turn-summary-details`; `outline` не нужен.
- **interactions:** pending lifecycle.
- **projects и environments:** провайдеры personal-workspace, project-checkout и git-worktree **встраиваются в ядро**, вместе с lifecycle-скриптами.
- **hosts:** одна строка primary host, permission ceiling, provider-clis/status.
- **providers:** каталог моделей, execution-options.
- **skills:** только локальная часть, injected skills.
- **system:** config, settings/general, attention, periodic sweeps, pruning.
- **terminals.**

### Хостовое ядро (бывший демон)

- **42 команды** из карты daemon-scope становятся методами трейта `HostRpc`. В их числе thread.*, turn.submit, interactive.resolve, environment.attach, workspace.*, file reads, list_commands/skills/branch_options, project.inspect, browse_directory, provider.*.
- **Подсистемы:** RuntimeManager и agent-runtime, TerminalManager (portable-pty), WatchManager (notify), bb-workspace (git/gh CLI), runtime-shell-env (`BB_CLI` и др.), command discovery.

### Плагины: встроенные Rust-модули

У модулей сохраняются те же id, имена RPC-методов, каналы realtime и CLI-контрибуции. Строки — TS → Rust.

| Плагин | TS → Rust | Кому нужен |
|---|---|---|
| thread-list | 0.6k → 0.5k | TUI: `listPreferences`, `setPreference`, канал `preferences` |
| automations | 6k → 5–6k | TUI (9 RPC, сигналы); собственный `data.db` |
| push-notifications | 1.3k → 1.2k | мобилка (Expo push через reqwest), сигнал `notification` для TUI |
| ask-user-question, secrets | 1.1k → 0.9k | рендереры interactions в TUI |
| drafts, concurrency-limit, provider-retry, custom-instructions, keep-awake | 1.8k → 1.5k | поведение ядра (dispatch hooks) |
| Отложено: connect + bb-account | 6.1k → 4–5k | удалённый доступ без VPN |
| Отложено: bb-ai | 0.55k → 0.4k | облачные заголовки |

### Подмножество Plugin API

Публичного plugin API в v1 **нет**. Внутри — трейт `BuiltinPlugin` со следующими возможностями:
- `rpc`, `cli`, `settings`, `kv`, собственный SQLite;
- `events.on` (`thread.idle`, `thread.failed`, `thread.deleted`, `turn.failed`, `interaction.pending`);
- `hooks.message.dispatch`, `realtime.publish`, `ui.requestInput`;
- `agents.registerTool` и `agents.contributeInstructions`;
- `background.service`;
- доступ к сервисам ядра напрямую, вместо `sdk.*`.

`http.route`, mention providers, machines, contributeEnv, `background.schedule` и hot reload не нужны.

---

## 4. Однопроцессный режим как первая цель

**Да, делать первой целью.** `bb server` поднимает HTTP/WS и хостовое ядро как tokio-задачи. Хост — локальный, через `HostRpc::InProcess`. События идут через mpsc-канал в бывший `internal/events` (side effects и 409-guard остаются, retry и debounce уходят).

**Что экономит:**
- около 6–7k TS, или 8–12k строк Rust с тестами;
- 1–1.5 инж.-мес.;
- исчезают главные риски v1:
  - заморозка протокола v230 и zod-паритет `session.ts` (972 строки);
  - реимплементация хеширования better-auth;
  - матрица {TS,Rust}×{TS,Rust};
  - enroll, скачивание артефактов, reconnect- и reconcile-штормы.
- Терминалы и чтение файлов работают без релея.
- Изоляция падений почти не страдает: провайдерские CLI (`claude`, `codex`) и так отдельные процессы.

**Что теряем:**
- **Поэтапный cutover C1–C3** (Rust-сервер против TS-демона). Его заменяют:
  1. shadow read-only на копии БД: GET-маршруты TUI сравниваются с TS-сервером;
  2. TUI e2e против Rust с провайдером scripted-echo;
  3. полное переключение на копии `~/.bb` с откатом на TS.
- Удалённые машины в v1.

**Удалённые машины: отложить.** В БД остаётся таблица hosts с одной primary-строкой. Позже добавится `HostRpc::Remote` и **новый Rust↔Rust протокол** без совместимости с v230: обе стороны будут нашими, TS-демонов в поле не будет.

`bb host-daemon` — тот же бинарник, у которого хостовое ядро подключено к удалённому серверу. Добавляется отдельной волной по запросу.

---

## 5. Пересмотр JS-рантайма: deno_runtime не нужен

### Плагины

После §2–3 обязательных плагинов около 10, все тонкие: ~11k TS превращаются в ~10–11k Rust, это 1.5–2 инж.-мес.

Встраивать ради них V8 нерационально:
- 2–2.5 инж.-мес. на plugin host и bridge;
- шим SQLite;
- бинарник 90–139 МБ;
- сборка 4 мин / 5 ГБ;
- кросс-компиляция V8.

### Провайдеры

Все четыре — это обёртки над внешними CLI-процессами. Ни одному не нужен JS **внутри bb**.

| Провайдер | Протокол | Порт на Rust | Оценка |
|---|---|---|---|
| **codex** | JSON-RPC по stdio с `codex app-server`; типы в TS уже сгенерированы (`src/generated/codex-app-server`) | регенерировать типы из JSON Schema (`typify`), клиент на tokio | M–L, 6–9k; **наименьший риск** |
| **claude-code** | `@anthropic-ai/claude-agent-sdk` `query()` — тонкая обёртка над `claude --input-format stream-json --output-format stream-json` с control-протоколом: `initialize` (hooks, SDK MCP servers), `can_use_tool`, `hook_callback`, `mcp_message` (in-process MCP для tool proxy), `interrupt`, `set_permission_mode`, `set_model`, context usage, resume/sessionId | своя реализация control-протокола; MCP через `rmcp` или ручной JSON-RPC внутри `mcp_message`. Агентный цикл остаётся в CLI `claude` | L, 7–10k; **риск дрейфа upstream**: протокол не документирован официально, сверять с JS-SDK на каждом релизе, записывать conformance-транскрипты, фиксировать диапазон версий CLI |
| acp | JSON-RPC (Agent Client Protocol) с внешними агентами; код целиком собственный | официальный crate `agent-client-protocol` | M, 5–7k; отложено |
| pi | `pi --mode rpc` + `bb-pi-extension.ts`, который исполняется **внутри pi** (своим рантаймом pi) и поставляется как файл-ассет | JSON-RPC клиент; extension остаётся TS-файлом | M, 4–6k; отложено |

### Упрощение архитектуры

Провайдер в Rust реализует трейт `ProviderSession` и выдаёт доменные `ThreadEvent` напрямую в agent-runtime.

Уходят:
- промежуточный слой provider-bridge-protocol (JSON-RPC worker, DeltaAssembler, grammar v2/v3; 7.6k TS);
- процессы `__provider-bridge-worker`.

Логику трансляции (6k TS у claude-code, 7k у codex) всё равно нужно перенести, но в Rust она становится плоским маппингом протокол → события.

### Вывод: **убрать JS-рантайм целиком**

- Бинарник ≈15–25 МБ.
- Чистая сборка — минуты без V8.
- Тривиальная кросс-компиляция, включая Windows.

Цена — постоянный трекинг upstream claude-code: это около 1–2 инж.-недель на крупный релиз SDK. Смягчение: conformance-тесты на записанных транскриптах и CI-прогон против свежего `claude`.

**Запасной путь, только на время разработки.** Если нативный claude-code отстаёт, Rust может спаунить существующий `bb-provider-bridge-worker.mjs` под системным `node` через тот же трейт. Это dev-only адаптер, в релиз не входит.

---

## 6. Новые волны и объём

| # | Волна | Содержание | Rust, строк | Инж.-мес. | Веха |
|---|---|---|---|---|---|
| 0 | Фундамент | workspace, CI, постоянный cargo cache; `bb-wire` → общий crate (одна копия типов для TUI и сервера); schema-тесты из zod; harness против TS-сервера; scripted-echo провайдер | 4–6k | 1 | — |
| 1 | Данные | bb-db: drizzle-мигратор (включая legacy-хуки), PRAGMA, data-слой нужных таблиц, events, FTS5, DbNotifier; secrets (AES-GCM machine env); domain | 14–20k | 2–2.5 | миграция реальной `bb.db`, diff схемы = 0 |
| 2 | HTTP + realtime | axum, guard/CORS/compression/envelope, `/health`, `/ws` hub (6 targets, коалесинг), read-маршруты TUI | 6–9k | 1–1.5 | **M1:** TUI read-only против Rust на копии БД, GET-дифф = 0 |
| 3 | Хостовое ядро | трейт `HostRpc` (InProcess), bb-workspace (git/gh), notify-watcher, file reads, list_commands/skills/branches, browse_directory, terminals (portable-pty + `/ws/terminals`), провайдеры окружений в ядре, lifecycle-скрипты, injected skills, runtime-shell-env | 14–18k | 2–2.5 | терминалы и diff в TUI |
| 4 | Agent runtime + провайдеры | state machine thread/turn/steer, recovery (interrupted on start), `ProviderSession`; **codex app-server**, затем **claude-code stream-json**; модели и каталог | 16–22k | 2.5–3.5 | реальный ход claude и codex |
| 5 | Threads | проекция таймлайна (golden на реальной БД), жизненный цикл, queue/dispatch, interactions, retry, placement, titles (через провайдера) | 22–30k | 3.5–4.5 | **M2:** полный сценарий TUI на одной машине |
| 6 | Встроенные плагины | реестр `BuiltinPlugin`, `/plugins*` (9 маршрутов), thread-list, automations, push-notifications, ask-user-question, secrets, dispatch-hooks | 10–12k | 1.5–2 | **M3:** TUI 100%, push |
| 7 | CLI + упаковка + cutover | нативный `bb` CLI (подмножество для агентов поверх `bb-client`), тонкий supervisor/autostart, `~/.bb`-конфиг, релизы linux/macOS (Windows — решение 10), переключение с откатом | 6–9k | 1–1.5 | **M4:** один бинарник у пользователя |
| M | Нативная мобилка (TS, параллельно с 0–6) | восстановление `15e87df42^` (список тредов, тред, композер, approvals, новый тред), push, удаление WebView и bridge, Maestro e2e | 25–35k TS | 1.5–3 | мобилка против TS-сервера, затем против Rust |
| 8 | Отложено | connect + bb-account (туннель Rust, gate headers), acp, pi, удалённые хосты (новый протокол), bb-ai, diff/терминал в мобилке | 15–25k | 3–4 | по запросу |

**Сравнение:**

| | v1 | v2 (волны 0–7 + M) |
|---|---|---|
| Rust | ≈150–200k | **≈92–126k** |
| JS glue | 3–5k | 0 |
| Волн | 9 | 8 + параллельный мобильный трек |
| Инж.-мес. | 22–30 | **15–19** Rust + 1.5–3 мобилка ≈ **17–22** |
| Бинарник | 90–139 МБ | ≈15–25 МБ |
| Node/V8 в рантайме | V8 встроен | нет |

**Что съедает экономию.** Нативные провайдеры добавляют примерно 3 инж.-мес. по сравнению с v1, где провайдеры оставались в JS. Ядро — threads, проекция и db — почти не сжимается: это около 45% объёма при любом охвате.

**Кратчайший путь к пользе — M2 (волны 0–5, ≈12–15 инж.-мес.).** Это TUI с claude и codex на одной машине без плагинов: thread-list и automations временно отвечают пустыми данными.

**Главные риски v2:**
- дрейф control-протокола claude-code;
- точность проекции таймлайна на старых событиях (golden на реальной БД);
- legacy-хуки миграций;
- нативная мобилка отстаёт от контракта (ловят schema-тесты общего `bb-wire`).

---

## 7. Решения, нужные от пользователя

1. **Мобилка:** B — нативный UI тредов из `15e87df42^`, WebView выбрасывается — или A — WebView и вся web-поверхность на сервере. **Рекомендация: B**, делать параллельно против TS-сервера.
2. **Сторонние плагины и публичный plugin API:** отказаться в v1, оставить только встроенные Rust-модули с прежними id, RPC и CLI. **Рекомендация: да.**
3. **Провайдеры в v1:** claude-code и codex нативно, acp и pi позже. **Рекомендация: да.** Подтвердить, что acp и pi действительно не нужны с первого дня.
4. **JS-рантайм:** убрать deno_runtime полностью (v1-spike не используется). **Рекомендация: да.** Временный node-адаптер для bridge — только в dev.
5. **Процессная модель:** один процесс на одной машине; удалённые хосты отложены и в будущем пойдут по новому протоколу без совместимости с v230. **Рекомендация: да.**
6. **Удалённый доступ вне LAN:** в v1 только Direct URL/Tailscale, connect/getbb.app — в волне 8. **Рекомендация: да**, если Tailscale устраивает.
7. **Данные и upstream:** читать существующий `~/.bb/bb.db` (миграции drizzle, включая legacy-хуки). После cutover — жёсткий форк: схема принадлежит Rust, upstream синкается выборочно (контракты для TUI и миграции). **Рекомендация: да.** Альтернатива — постоянный трекинг upstream, но без web UI и TS-плагинов он теряет смысл.
8. **CLI `bb` для агентов:** нативное подмножество на `bb-client` (thread/spawn/send, plugin CLI через `POST /plugins/:id/cli`, skills). Нужен список команд, которые реально вызывают агенты и скиллы. **Рекомендация:** снять его из `apps/cli` и из скиллов в волне 0.
9. **Маршруты сверх набора TUI** (edit-message, retry, fork, compact, thread-sections): включить в v1 ради мобилки. **Рекомендация: да** (около 1 инж.-нед.).
10. **Платформы:** linux x64 + macOS arm64 в первом релизе, Windows позже. Без V8 Windows дешевле, но остаются PTY и process groups.
11. **Заголовки тредов и голос:** заголовки — одноразовым вызовом провайдера (codex или claude), голосовой ввод в мобилке не делать, bb-ai отложить. **Рекомендация: да.**
