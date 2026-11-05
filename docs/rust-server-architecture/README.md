# Rust-сервер: границы и стратегия миграции (BB-1)

Статус: предложение на ревью пользователя, не принято.
База: `server-rs` @ `a7bb17401bdf64dbc8bccd01e7db8b861f96a26d`, проверено 2026-11-05.
Задача jiraia: `BB-1`. Production-код не меняется.

## 1. Решение кратко

1. **Поэтапная миграция по шаблону Strangler Fig, без замены сервера целиком.**
   TypeScript-сервер (`apps/server`) остаётся фронтом: владеет портом, guard-ами, WS, плагинами, миграциями и daemon-протоколом. Rust-сервер (`apps/server-rs`) запускается как sidecar на loopback, и TS проксирует в него отдельные маршруты по флагу.
2. **Первый поддерживаемый сценарий: `GET /api/v1/prompt-history`** (`bb prompt-history list`, SDK `promptHistory`). Это read-only маршрут, который читает только БД. Сравнение с TS и критерии go/no-go описаны в §6.
3. **Граница server policy / host-daemon primitives не меняется.** Rust заменяет только серверную часть. Wire-протокол daemon не меняется до BB-7, поэтому `HOST_DAEMON_PROTOCOL_VERSION` не повышается.
4. **Плагинам доверие сохраняется полное, как сейчас**: это доверенный локальный код. Миграция не обещает песочницу. Плагины выполняются в Node до решения BB-4 по embedded Deno/V8.
5. **У `bb.db` один писатель на фазу.** Пока сервер-владелец hub уведомлений — TS, Rust только читает. Миграции схемы остаются за TS `migrate()`. Rust проверяет совместимость по fingerprint схемы, сформированному на стороне TS (§5.2), и отказывается работать при расхождении.

## 2. Текущая архитектура: факты

| Область | Факт | Источник |
|---|---|---|
| Процесс | Один Node-процесс на Hono, `createApp()` монтирует HTTP, `/api/v1`, `/internal`, три WS-эндпоинта | `apps/server/src/server.ts:476` |
| Bind | По умолчанию loopback (`DEFAULT_BB_SERVER_BIND_HOST = BB_LOOPBACK_HOST`) | `packages/config/src/env-vars.ts:422` |
| Запуск | `bb-app` launcher запускает `serverEntry` дочерним Node-процессом | `packages/bb-app/src/launcher.ts:1373`, `:2867` |
| Состояние | Источник истины — SQLite. В памяти процесса: hub подписок, pending interactions, plugin registry, кеши | `docs/system-overview.md`, `apps/server/src/ws/hub.ts` |
| Уведомления | Изменения БД доходят до клиентов только через in-process `DbNotifier`/hub и `afterCommit` | `packages/db/src/notifier.ts`, `packages/db/src/connection.ts:54` |
| Rust сейчас | Только `apps/server-rs/spikes/plugin-host` (Deno/V8 spike), HTTP/WS-сервера нет | `apps/server-rs/spikes/plugin-host/src/main.rs` |

Вывод: сервер не stateless в смысле процесса. Второй процесс, который пишет в `bb.db`, обойдёт hub, и клиенты получат устаревшие данные без `changed`-уведомлений. Это главное техническое ограничение порядка миграции.

## 3. Реестр контрактов

Ручная инвентаризация маршрутов не ведётся. Ниже перечислены классы контрактов с источником истины и командой, которая воспроизводит количество. Числа зафиксированы на базовом SHA; при расхождении верна команда.

### 3.1 Сводка

| # | Класс | Источник истины | Объём на базе | Пример |
|---|---|---|---|---|
| C1 | Публичный HTTP, типизированный | `publicApiRoutes` в `packages/server-contract/src/public-api.ts` | 215 маршрутов: GET 84, POST 93, PATCH 15, PUT 10, DELETE 13 | `promptHistory.list` → `/prompt-history` |
| C2 | Публичный HTTP, нетипизированный | `app.<method>("…")` в `apps/server/src/routes/{plugins,plugin-catalog,skills-registry,plugin-install-jobs,plugin-update-jobs}.ts` | 47 обработчиков (27 + 9 + 6 + 3 + 2) | `/plugins/:id/rpc/:method`, `/plugins/:id/http/*` |
| C3 | Не-API HTTP | `server.ts` | `/health`, `/install.sh`, `/install.ps1`, `/install/version`, `/install/bb-app.tgz`, static shell `GET *`, `/` | `server.ts:576–738` |
| C4 | Клиентский WS | `/ws`, `clientMessageSchema`/`changedMessageSchema` в `packages/domain/src/change-kinds.ts` | Сообщения клиента: `subscribe`, `unsubscribe`, `ping`, `visibility`; сервер шлёт `changed` по сущностям | `apps/server/src/ws/client-protocol.ts` |
| C5 | Терминальный WS | `/ws/terminals/:terminalId`, `apps/server/src/ws/terminal-protocol.ts` | `sinceSeq`, `outputAcks`, сжатие отключено | `server.ts` (`terminalWebSocketQuerySchema`) |
| C6 | Plugin wire | `/api/v1/plugins/:id/http/*` (HTTP и WS upgrade), минует origin guard (`PLUGIN_WIRE_HTTP_PATH`) | Динамический набор маршрутов плагинов | `routes/plugins.ts:892–945`, `server.ts:133` |
| C7 | Daemon → server HTTP | `HostDaemonInternalSchema` в `packages/host-daemon-contract/src/session.ts:1031` + `internal/server-move.ts` | 11 типизированных путей + 3 server-move | `/session/open`, `/session/events`, `/hosts/enroll` |
| C8 | Daemon WS | `/internal/ws`, `hostDaemonDaemonWsMessageSchema` / `hostDaemonServerWsMessageSchema` | Online RPC, heartbeat, терминалы, environment changes; host RPC-команды в `commands.ts` — оценка ~29 по `z.literal`, не точный реестр | `session.ts:723`, `:908` |
| C9 | Версия протокола daemon | `HOST_DAEMON_PROTOCOL_VERSION = 260`, совместимы только точно равные версии | `packages/host-daemon-contract/src/protocol.ts` | `isCompatibleHostDaemonProtocolVersion` |
| C10 | Auth и доверие | См. §3.2 | — | `internal/auth.ts`, `browser-request-guard.ts`, `services/connect-next/tunnel-ingress.ts` |
| C11 | БД и миграции | `packages/db`: better-sqlite3, 44 таблицы, 152 SQL-миграции + TS-шаги staging/repair | WAL, `foreign_keys=ON`, `synchronous=NORMAL`, `busy_timeout` | `connection.ts:313–325`, `migrate.ts:1412` |
| C12 | Plugin SDK (сервер) | `BbPluginApi` в `packages/plugin-sdk/src/backend-contract.ts:2245` | 25 членов (24 поверхности + `internal_DO_NOT_USE_recordPluginUse`), включая `storage.database()` — сырой better-sqlite3 handle | См. §5 |
| C13 | Server move | `/api/v1` routes + `/internal/server-move/*` + freeze middleware | Глобальный write-freeze для API и daemon | `server.ts` (`serverMoveFreezeMiddleware`) |
| C14 | Ошибки | `ApiError` → `{code, message, retryable?}` + HTTP status | Единый конверт для C1/C2/C7 | `apps/server/src/errors.ts` |

### 3.2 Модель auth на базе

| Поверхность | Механизм | Rust-эквивалент обязателен до переноса |
|---|---|---|
| `/api/v1`, `/ws`, `/ws/terminals` | Учётных данных пользователя нет. Защита: loopback bind, `requestHostProblem` (Host — localhost, IP или `BB_APP_URL`), `browserRequestProblem` (Origin из allowlist), CORS | Те же guard-ы, включая защиту от DNS rebinding |
| Удалённый доступ | `connect-next` tunnel ingress проверяет gate-токен по audience и проксирует на loopback-origin | Ingress остаётся в TS до фазы 6 |
| `/internal/*` | `Bearer` host key daemon (`verifyDaemonHostKey`). Исключения: `enroll`, `enroll-key`, `/internal/ws` (свой handshake), `server-move/pending` | Тот же формат ключей и та же таблица исключений |
| `/install.*` | Одноразовый enrollment credential в `X-BB-Enrollment` | Перенос в последнюю очередь |
| Plugin HTTP | Плагин сам решает авторизацию, origin guard ядра не применяется | Сохранить семантику |

### 3.3 Воспроизведение реестра

Выполнять из корня checkout. Это лёгкие команды без сборки.

```sh
rg -c 'path: "/' packages/server-contract/src/public-api.ts
rg -o 'method: "[a-z]+"' packages/server-contract/src/public-api.ts | sort | uniq -c
rg -c '\b(app|api)\.(get|post|put|patch|delete|all)\(' apps/server/src/routes apps/server/src/internal --glob '!*.test.ts'
sed -n '/export type HostDaemonInternalSchema/,$p' packages/host-daemon-contract/src/session.ts | rg -o '"/[^"]+"'
rg -o 'type: z\.literal\("[a-z0-9.\-]+"\)' packages/host-daemon-contract/src/commands.ts | wc -l
rg -n 'HOST_DAEMON_PROTOCOL_VERSION =' packages/host-daemon-contract/src/protocol.ts
ls packages/db/drizzle/*.sql | wc -l
rg -c 'sqliteTable\(' packages/db/src/schema.ts
sed -n '/^export interface BbPluginApi/,/^}/p' packages/plugin-sdk/src/backend-contract.ts | rg -c '^  (readonly )?[a-zA-Z_]+[?]?[:(]'
```

Для BB-5 реестр следует превратить в машинный артефакт: обход `publicApiRoutes` и `HostDaemonInternalSchema` в TS даёт JSON-список `{class, method, path, owner: ts|rust, parity: none|cases|passed}`. Rust-маршрут без строки в этом реестре считается дефектом.

## 4. Сравнение стратегий

| Критерий | A. Замена сервера целиком | B. Rust-фронт, TS за ним | C. TS-фронт, Rust sidecar (выбрано) | D. Rust-ядро + embedded JS-плагины (spike) |
|---|---|---|---|---|
| Первый результат | После паритета всех C1–C14 | Требует сразу guard-ы, WS-прокси, ingress, server-move | Один маршрут за флагом | После go по BB-4 |
| Rollback | Откат версии с риском для схемы БД | Убрать фронт: меняется топология | Снять флаг: топология не меняется | Зависит от формата данных плагинов |
| Риск для daemon | Высокий: весь C7–C9 сразу | Средний: проксирование `/internal/ws` | Нет до фазы 5 | Высокий |
| Риск для плагинов | Высокий: 25 членов `BbPluginApi` + сырой SQLite | Низкий | Нет: плагины остаются в Node | Высокий: shim `bind`/`function` не поддержан (см. spike) |
| Согласованность hub | Решается сразу целиком | TS владеет hub, Rust может только читать | TS владеет hub, Rust только читает | — |
| Когда уместно | Маленький сервис без состояния в процессе | Когда Rust уже владеет большинством маршрутов | Начало миграции | Только после измерений |

Почему C, а не A:

- **Strangler Fig** ([Martin Fowler, StranglerFigApplication](https://martinfowler.com/bliki/StranglerFigApplication.html) — актуальная редакция 2024; исходный текст 2004 — [OriginalStranglerFigApplication](https://martinfowler.com/bliki/OriginalStranglerFigApplication.html)) — стандартный путь замены живой системы: новое растёт вокруг старого маршрут за маршрутом, старое удаляется после паритета. Сервер BB — монолит с 260+ HTTP-маршрутами, тремя WS, in-process плагинами и состоянием в памяти. Замена целиком означает долгую ветку без пользовательских релизов и один большой рискованный переход.
- **Figma** ([Rust in production at Figma](https://www.figma.com/blog/rust-in-production-at-figma/)): multiplayer-сервер не переписывали целиком. TypeScript-сервер сохранил сетевую часть, а каждый документ обрабатывает дочерний Rust-процесс, связь через stdio. Это аналог разделения ответственности варианта C (TS держит I/O, Rust получает изолированную работу), но не доказательство именно схемы с HTTP-sidecar.
- **Discord** ([Why Discord is switching from Go to Rust](https://discord.com/blog/why-discord-is-switching-from-go-to-rust)): переписан один отдельный сервис Read States с чёткими границами, а не вся платформа.
- **Dropbox** ([Rewriting the heart of our sync engine](https://dropbox.tech/infrastructure/rewriting-the-heart-of-our-sync-engine)): переписывание движка синхронизации Nucleus заняло около 4 лет, хотя это один компонент, а не вся платформа. Это иллюстрация цены полной переписи, то есть варианта A.

Почему не B на старте: Rust-фронт с первого дня обязан повторить `requestHostProblem`/`browserRequestProblem`/CORS/компрессию, проксировать три WS и tunnel ingress, а также соблюдать server-move freeze. Ошибка в любом из них ломает весь сервер, а не один маршрут. B становится правильным в фазе 4, когда Rust владеет большинством маршрутов (переход описан в §7).

Почему не D сейчас: spike доказывает загрузку, но не совместимость. В нём `Permissions::allow_all()`, заглушки `op_bb_sdk_call`, нет `Statement.bind`/`Database.function`, runner возвращает успешный exit code при провалах. Решение принимается в BB-4 по метрикам, а не заранее.

## 5. Границы Rust / JS

| Ответственность | Фазы 0–3 | Условие переноса в Rust |
|---|---|---|
| Порт, Host/Origin guard, CORS, компрессия | TS | Фаза 4 (смена фронта) |
| Read-only маршруты без hub и плагинов | Rust по флагу | Паритет по §6 |
| Записывающие маршруты | TS | Rust владеет `DbNotifier` и `/ws` |
| `/ws` hub и `changed` | TS | Вместе с первым записывающим маршрутом |
| `/ws/terminals`, `/internal/*`, `/internal/ws` | TS | Фаза 5, без изменения wire (BB-7) |
| Миграции схемы | TS `migrate()` | Последней; см. §5.2 |
| Plugin runtime | Node in-process | Go по BB-4. Иначе Node out-of-process через RPC |
| Host-local примитивы | daemon | Никогда (граница из `AGENTS.md`) |

### 5.1 Граница server policy / host-daemon primitives

Rust-сервер наследует роль TS-сервера: product policy, defaults, instructions, поведение manager и тредов. Daemon по-прежнему отдаёт сырые host-local данные. В Rust нельзя переносить логику daemon ради «упрощения» и нельзя менять смысл wire-полей без bump `HOST_DAEMON_PROTOCOL_VERSION`. Совместимы только точно равные версии (`HOST_DAEMON_COMPATIBLE_PROTOCOL_VERSIONS`), поэтому любой bump принудительно обновляет все зарегистрированные машины.

### 5.2 БД и миграции

- Rust открывает `bb.db` только в режиме чтения (`SQLITE_OPEN_READONLY` + `PRAGMA query_only=ON`) до фазы 4. WAL допускает параллельных читателей без блокировки писателя TS.
- Rust не выполняет миграции и не воспроизводит проверку истории. Простого сравнения `__drizzle_migrations` с `_journal.json` недостаточно: в БД хранятся `hash`/`created_at`, в журнале — `idx`/`when`/`tag`. Историю дополнительно сопоставляют `compatibleMigrationHashes` и `publishedMigrationWhensByTag` из `packages/db/src/migration-history.ts` (`migrate.ts:592`, `:615`, `validateAppliedMigrationHistory` в `:1341`), а часть состояния создают TS repair-шаги.
- Поэтому совместимость выражается отдельным schema manifest/fingerprint. Его формирует штатный TS-мигратор после успешного `migrate()` или проверенный общий контракт, дающий тот же результат. Rust-сборка декларирует, с каким fingerprint она совместима. Формат, хранение и генерация определяются в BB-5/BB-6; документ фиксирует требование, а не готовую реализацию.
- Проверки только при старте недостаточно: TS может применить миграции, пока sidecar уже работает (обновление или restart TS). Требуемый lifecycle: sidecar — дочерний процесс TS и не переживает его; TS запускает sidecar только после своего `migrate()` и передаёт ожидаемый fingerprint; любой restart или обновление TS перезапускает sidecar; sidecar сверяет fingerprint при старте и повторно во время работы. Механизм дешёвой повторной проверки (например, `PRAGMA schema_version` или запись manifest) выбирается в BB-5. При несовпадении sidecar отказывает, TS выполняет fallback.
- Причина: `migrate()` — это не только SQL-файлы. Это TS-шаги staging/repair (`stageQueuedMessageGroups`, `applyDeferredDestructiveLegacyCleanup`, `seedKeepAwakePluginConfiguration` и др.) и проверки истории. Повторить их в Rust раньше времени значит держать два несогласованных мигратора.
- Схемы меняются по-прежнему через Drizzle с регенерацией миграций (правило `AGENTS.md`). Rust-модели генерируются или проверяются по схеме, а не пишутся вручную без сверки.

### 5.3 Модель доверия плагинам

Факт на базе: серверный плагин загружается через `import()` в процесс сервера (`plugin-runtime.ts:2003`). Он получает сырой better-sqlite3 handle (`storage.database()`), Node builtins и права процесса. Изоляции нет, плагин равен по правам самому серверу.

Решение:

1. Сохранить модель «установленный плагин — доверенный локальный код», явно задокументировав её. Миграция не меняет права плагинов ни в одну сторону.
2. Перенос в Rust не должен создавать иллюзию песочницы. Если embedded Deno (D) пройдёт BB-4, разрешения должны совпадать с текущими (`allow_all`), и это записывается как решение, а не как случайность spike.
3. Ограничение прав плагинов — отдельное продуктовое решение с собственной моделью угроз и путём миграции для существующих плагинов. В объём этой миграции оно не входит.
4. Поверхности `BbPluginApi`, которые вызывают ядро (`hooks` в dispatch pipeline, `environments`, `machines`, `serverAccess`), привязывают соответствующие core-пути к JS. Поэтому записывающие маршруты тредов не переносятся, пока решение по plugin runtime не принято.

## 6. Первый vertical slice: `GET /api/v1/prompt-history`

### 6.1 Почему он

- Контракт типизирован: `publicApiRoutes.promptHistory.list`, query `{limit?, cursor?}`, ответ `{entries, nextCursor}`.
- Маршрут только читает `bb.db` (`listPromptHistoryPage`, `getThread`, `getEnvironment`). Hub, плагины, daemon и состояние в памяти не участвуют (`apps/server/src/services/prompt-history.ts:294`).
- Есть реальные потребители: CLI `bb prompt-history list [--json]` и SDK `promptHistory`. Сценарий проверяется существующими интерфейсами без изменения клиентов.
- Логика нетривиальная, но детерминированная: курсорная пагинация, `limit+1`, ограничение `PROMPT_HISTORY_PAGE_MAX_LIMIT`, разбор сохранённого input, `portablePromptHistoryInput` с host треда. Значит, паритет проверяет реальную работу, а не echo.
- Откат безопасен: GET идемпотентен, TS-реализация остаётся.

Отвергнутые кандидаты: `/health` слишком тривиален и зависит от server-move. `/projects` и `/sidebar-bootstrap` зависят от состояния хостов. Любой WS-маршрут требует hub.

### 6.2 Схема

```
client ──HTTP──▶ TS server (guards, CORS, compression)
                   │ flag on и Rust healthy
                   ├──▶ Rust sidecar 127.0.0.1:<ephemeral> (bb.db read-only)
                   │ flag off / timeout / 5xx / schema mismatch
                   └──▶ существующий TS handler
```

- Sidecar слушает только loopback. Каждый запрос несёт per-launch секрет из env, сгенерированный TS. Запросы с заголовком `Origin` или без секрета sidecar отклоняет. Без этого sidecar стал бы обходом Host/Origin guard и открыл бы DNS rebinding.
- Флаг выключен по умолчанию и работает на уровне отдельного маршрута. Конкретное имя конфигурации утверждается в BB-5 и, как любая пользовательская конфигурация, документируется по `docs/cli-guide-and-skill.md`.
- Fallback на TS для GET автоматический. Для последующих неидемпотентных маршрутов он запрещён.

### 6.3 Go/no-go

Go означает выполнение всех G1–G9. G1–G5, G8 и G9 обязательны без исключений. Пороги G6/G7 — предложение: критерием они становятся только после утверждения пользователем до сравнения (требование BB-8). До утверждения результаты G6/G7 фиксируются как измерения и не дают go.

| # | Критерий | Go |
|---|---|---|
| G1 | Паритет ответа | Для всех contract cases JSON Rust и TS семантически идентичны (канонизация порядка ключей), status и `{code,message}` совпадают |
| G2 | Набор cases | Пустая БД; default limit; `limit=1000` (max); `limit>1000` (усечение до max); `limit=0` и нечисловой (400 `invalid_request`); битый cursor (400); цепочка страниц через ≥3 страницы; тред без environment; `localFile`/`image` в input; запись удалённого треда (`getThread` → null) |
| G3 | Данные | Fresh DB через настоящие миграции и read-only копия migrated БД. Production-БД не используется |
| G4 | Схема | При несовпадении fingerprint (при старте и после миграции TS во время работы sidecar) Rust отказывает, TS отвечает, событие залогировано |
| G5 | Отказоустойчивость | Kill sidecar во время нагрузки: 0 ошибок клиента сверх таймаута fallback, TS продолжает работать |
| G6 | Задержка | p95 через прокси не хуже TS-обработчика более чем на 5 мс при 10k записей и `limit=50` на одной машине (методика сохраняется) |
| G7 | Ресурсы | RSS sidecar в простое ≤ 30 МБ. Время старта ≤ 200 мс до healthy |
| G8 | Клиенты | `bb prompt-history list --json` и SDK дают одинаковый вывод с флагом и без него |
| G9 | Wire | Изменения контрактов C1/C7–C9 отсутствуют |

No-go: не выполнен любой из G1–G5, G8, G9; пороги G6/G7 не утверждены; или утверждённые G6/G7 не выполнены после одной итерации оптимизации. В этом случае флаг остаётся выключенным, а результат и причина фиксируются в jiraia.

Что доказывает первый slice: совместимость контракта, безопасное сосуществование двух процессов над одной БД и работоспособность fallback. Он не доказывает выигрыш производительности или бизнес-эффект полной миграции. G6 лишь ограничивает регрессию, и отсутствие накладных расходов выигрышем не является.

## 7. Порядок переключения и rollback

| Фаза | Содержание | Выход | Rollback |
|---|---|---|---|
| 0 (BB-5) | Каркас Rust, контрактный стенд, машинный реестр §3.3, одни и те же cases против TS и Rust | Стенд зелёный против TS | Не требуется: трафика нет |
| 1 | `prompt-history` за флагом, только dev/QA | G1–G9 | Выключить флаг |
| 2 | Остальные read-only маршруты, которые читают только БД, по одному с cases | Паритет по каждому | Флаг на маршрут |
| 3 (BB-4) | Решение по plugin runtime: embedded или Node out-of-process | Документированный go/no-go | Остаётся Node in-process |
| 4 | Rust становится фронтом (вариант B): guard-ы, CORS, `/ws` hub, `DbNotifier`. TS за ним для остального. Первые записывающие маршруты | Паритет guard-ов, отрицательные auth cases (BB-6) | Launcher снова запускает TS как фронт. Схема БД не менялась |
| 5 (BB-7) | `/internal/*`, `/internal/ws`, терминалы. Wire без изменений | Сценарий thread → daemon → realtime без потерь и дублей при reconnect | Возврат фронта на TS. Daemon не обновляется |
| 6 | Tunnel ingress, enrollment, `/install.*`, server move | Отдельные приёмки | Как в фазе 4 |
| 7 | Владение миграциями и удаление TS-сервера | Полная матрица BB-8, явная приёмка пользователя | Последний TS-релиз с той же схемой |

Инварианты rollback на всех фазах:

- Схема `bb.db` в фазах 0–6 меняется только TS-мигратором и остаётся читаемой предыдущим TS-релизом.
- Ни одна фаза не требует обновления daemon. Bump протокола допустим только как отдельное решение с тестом совместимости.
- Переключение выполняется конфигурацией launcher или флагом, без миграции данных.
- TS-handler маршрута сохраняется, пока маршрут находится в fallback/rollback-окне: на нём держатся автоматический fallback (§6.2) и rollback фаз. Удаление handler — отдельный шаг с явным решением, зафиксированным в jiraia, после выхода из окна и при наличии выпущенного совместимого fallback-релиза.
- Deploy и production-переключение не входят в эти задачи (BB-8 отделяет план от выполнения).

## 8. Риски и пробелы

| Риск | Вероятность / влияние | Митигация |
|---|---|---|
| Rust пишет в БД в обход hub | Высокая при нарушении правила / высокое | Read-only open + `query_only` до фазы 4. Ревью каждого маршрута по реестру |
| Дрейф контрактов между TS и Rust | Средняя / среднее | Машинный реестр и общие cases (BB-5). Rust-маршрут без cases не включается |
| Расхождение схемы после обновления TS | Средняя / среднее | Fingerprint схемы от TS (§5.2), проверка при старте и во время работы, перезапуск sidecar вместе с TS, fallback |
| Sidecar как обход guard-ов | Низкая при секрете / высокое | Loopback, секрет, отказ при `Origin` |
| Плагины с сырым SQLite не переносятся на embedded runtime | Высокая / высокое для D | Решение BB-4. Fallback — Node out-of-process |
| Две реализации на долгий срок | Средняя / среднее | Удалять TS-handler по одному маршруту по мере выхода из fallback/rollback-окна (§7), а не в конце, но не раньше этого выхода |

Не проверено в этой задаче (без сборки, тяжёлый слот не выделялся):

- Запуск сервера, тестов и измерения не выполнялись. Числа реестра получены статически командами из §3.3.
- Число типов host RPC-команд (~29) — оценка по `z.literal`, а не точный реестр. Точный список строится в BB-5 разбором union.
- Пороги G6/G7 — исходные предложения без baseline-измерений. Их нужно уточнить после замера TS в BB-5.
- Первичные источники в §4 проверены менеджером проекта; формулировки приведены в соответствие с ними.
