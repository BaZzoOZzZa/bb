# Охват переноса сервера: что остаётся и что выброшено

| | |
|---|---|
| **Рубрика** | `port-servera` |
| **Обновлена** | 10 октября 2026 |
| **Источники** | [server-rs-plan-v1](../raw/20261010-server-rs-plan-v1.md), [server-rs-plan-v2](../raw/20261010-server-rs-plan-v2.md), [server-rs-plan-v3](../raw/20261010-server-rs-plan-v3.md), [решения пользователя](../raw/20261010-resheniya-polzovatelya.md) |

## Суть

Сейчас действует охват v2 с правками v3. Rust-сервер в одном процессе с
хостовым ядром обслуживает только TUI и Flutter-клиент. JS-рантайма нет.
Плагины — небольшой набор встроенных Rust-модулей с прежними id. Провайдер один,
claude-code. Работа на одной машине, удалённый доступ с телефона идёт по
Tailscale или LAN с pairing устройства. Выброшены web UI, Electron, маркетплейс,
server-move, мульти-машина, транспорт сервер↔демон и большая часть плагинов (из примерно 41 остаётся около 15). Всё
это либо удалено, либо отложено. В порт идёт примерно 70–75k строк TS из
примерно 115k.

## Что говорят источники

### v1: переносится всё

v1 переносит сервер (`apps/server`, `packages/db`, `domain`, `server-contract`) и
host-демон (`apps/host-daemon`, `packages/host-*`, `agent-runtime`,
`provider-bridge-*`). Все плагины работают без изменений в `deno_runtime`, а
`apps/app` раздаётся как статика
([v1](../raw/20261010-server-rs-plan-v1.md), вступление, §2). В охват входят
Electron, инсталляторы, server-move, plugin-catalog и cross-compile на пять
таргетов, включая Windows ([v1](../raw/20261010-server-rs-plan-v1.md) §4, волна 7).

### v2: что выброшено

По таблице [v2](../raw/20261010-server-rs-plan-v2.md) §2 (строки — non-test TS):

| Подсистема | Судьба | Почему |
|---|---|---|
| Web UI как продукт: статика `apps/app`, ассеты UI плагинов, `/plugins/:id/http/*`, `/files/*`, tabs, outline, themes, voice-transcription и др. | выброшено | вариант B: потребителя нет |
| `packages/mobile-bridge`, `native-shell` | выброшено | нужны только ради WebView |
| desktop-browsers и browser-automation | выброшено | Electron |
| Electron app-update, telemetry, mobile-app-releases | выброшено | Electron нет |
| server-move (4.8k + 3.9k) | выброшено | клиенты только следуют 410 |
| Маркетплейс, install/update jobs | выброшено | сторонних плагинов нет |
| Прокси skills-registry | выброшено | web-настройки |
| Мульти-машина: machine providers, enrollment, install.sh, self-update демона | **отложено** | первая версия на одной машине |
| Транспорт сервер↔демон: `/internal/*`, daemon-protocol, better-auth ключи | выброшено | один процесс |
| Туннель connect для шаринга портов | выброшено | нужен только `bb connect expose` |
| `deno_runtime`, JS-бутстрап, ops, SQLite-шим | выброшено | плагины на Rust, провайдеры нативные |
| Около 19 плагинов: monaco-editor, docs, tasks, workflows, github, memory, account-pool, environment-modal-sandbox и др. (~45k) | выброшено | web UI, dev-инструменты, ниша |
| Команды демона только для web UI (write_file, skills install, project.clone и др.) | **отложено** | — |

Итог v2: в порт идёт около 70–75k TS из примерно 115k. Из примерно 41 плагина
остаются около 15, и все переписываются на Rust
([v2](../raw/20261010-server-rs-plan-v2.md) §2).

### v2: что остаётся

([v2](../raw/20261010-server-rs-plan-v2.md) §3)

- **Маршруты (около 80).** 71 маршрут `/api/v1`, которые вызывает TUI,
  `/health`, `/ws` с шестью targets, `/ws/terminals/:id`, push RPC для мобилки,
  `thread-open`, envelope `410 server_moved`. Ещё около 10 маршрутов ради
  мобилки: edit-message, retry, fork, compact, thread-sections, `GET /projects`.
- **Домены:** db (мигратор drizzle, совместимый с `bb.db`), threads, проекция
  таймлайна без `outline`, interactions, projects и environments (провайдеры
  personal-workspace, project-checkout и git-worktree встроены в ядро), hosts
  (одна primary-строка), providers, локальная часть skills, system, terminals.
- **Хостовое ядро:** 42 команды как методы трейта `HostRpc`, RuntimeManager,
  TerminalManager (portable-pty), WatchManager (notify), git/gh через CLI.
- **Встроенные плагины:** thread-list, automations, push-notifications,
  ask-user-question, secrets, drafts, concurrency-limit, provider-retry,
  custom-instructions, keep-awake. Отложены connect + bb-account и bb-ai.
- **Публичного plugin API нет.** Внутри — трейт `BuiltinPlugin` с rpc, cli,
  settings, kv, SQLite, events, dispatch hooks, realtime, agent tools и
  background service.
- **Провайдеры** по плану v2: claude-code и codex нативно, acp и pi отложены
  ([v2](../raw/20261010-server-rs-plan-v2.md) §5).

### v3: правки охвата

([v3](../raw/20261010-server-rs-plan-v3.md) §4)

- **Только claude-code:** codex уходит из волны 4.
- **Добавлено:** `POST /api/v1/pair`, таблица `devices`, `bb pair` и
  `bb devices`, токен устройства (Bearer, для Web HttpOnly-cookie) при
  non-loopback bind. В TS клиентской аутентификации нет вообще.
- **Добавлено:** раздача Flutter web (rust-embed, MIME `.wasm`, флаг
  `BB_WEB_ISOLATION`), `BB_ALLOWED_HOSTS`, dev CORS, лимит multipart около 50 МБ.
- **Изменено:** push вместо Expo идёт через Web Push/VAPID (UnifiedPush/ntfy), id
  плагина `push-notifications` сохраняется. Подробнее —
  [[flutter-push-unifiedpush]].
- **Удаляются** `apps/mobile`, `apps/app` и связанные с ними workflow (mobile EAS,
  e2e, deploy-web). Когда именно — решение 11 v3.
- Новых top-level маршрутов нет: набор TUI и решение 9 v2 покрывают Flutter v1.

### Что выбрал пользователь

«мне функционал web платформы не нужен нужны только tui на компьютере и мобильное
приложение остальное лишнее». Провайдеры — «claude-code», удалённый доступ —
«Tailscale/LAN», остальные рекомендации v2 — «Согласен». Позже — Flutter на
Rust-ядре для Android, iOS и Web
([решения](../raw/20261010-resheniya-polzovatelya.md)).

## Что из этого следует

- Сервер больше не держит контракт web UI. Остаётся один контракт, `bb-wire`, для
  клиентов, которые мы контролируем: TUI и Flutter. Это главный аргумент v2 за
  вариант B, и v3 его усиливает
  ([v2](../raw/20261010-server-rs-plan-v2.md) §1;
  [v3](../raw/20261010-server-rs-plan-v3.md) §1). Как TUI использует этот
  контракт — [[tui-arhitektura]].
- Из выброшенного часть помечена «отложено» (мульти-машина, connect, acp, pi,
  bb-ai), и для неё есть волна 8 «по запросу». Объёмы — в
  [[port-servera-volny-i-ocenki]].
- Как менялся охват и почему — [[port-servera-evolyuciya-planov]].

## Расхождения

**Расхождение: плагины без изменений против переписывания на Rust.** v1
(10 октября): все 41 плагин работают без изменений в `deno_runtime`
([v1](../raw/20261010-server-rs-plan-v1.md), вступление). v2 (10 октября):
JS-рантайма нет, остающиеся плагины переписываются на Rust как встроенные модули
([v2](../raw/20261010-server-rs-plan-v2.md) §3, §5). v3 подтверждает v2.

**Расхождение: сколько плагинов остаётся (внутри v2).** В итоге §2 v2 сказано
«около 15» ([v2](../raw/20261010-server-rs-plan-v2.md) §2). В §5 того же плана —
«обязательных плагинов около 10». В таблице §3 перечислено 10 встроенных модулей
и ещё 3 отложенных (connect, bb-account, bb-ai)
([v2](../raw/20261010-server-rs-plan-v2.md) §3, §5). Вероятно, «около 15» считает
и отложенные, но источник этого не уточняет.

**Расхождение: провайдеры.** v1 оставляет всех провайдеров в JS
([v1](../raw/20261010-server-rs-plan-v1.md) §1). v2 переносит claude-code и codex
нативно ([v2](../raw/20261010-server-rs-plan-v2.md) §5). Пользователь выбрал
только «claude-code» ([решения](../raw/20261010-resheniya-polzovatelya.md)). v3
оставляет только claude-code ([v3](../raw/20261010-server-rs-plan-v3.md) §4.5).

**Расхождение: Windows.** v1 включает windows x64 в cross-compile и
спрашивает, нужен ли он в первом релизе
([v1](../raw/20261010-server-rs-plan-v1.md) §4, §6 п. 8). v2: сначала linux x64 и
macOS arm64, Windows позже. Пользователь согласился
([v2](../raw/20261010-server-rs-plan-v2.md) §7 п. 10;
[решения](../raw/20261010-resheniya-polzovatelya.md)).

**Расхождение: аутентификация клиентов.** v1 и v2 переносят текущую модель
безопасности TS (host-guard, origin-guard, gate-заголовки), клиентской
аутентификации в ней нет ([v1](../raw/20261010-server-rs-plan-v1.md) §3.2 слой Д;
[v2](../raw/20261010-server-rs-plan-v2.md) §3). v3 называет это дырой: при
non-loopback bind любой в LAN или tailnet может выполнить код через агентов. v3
добавляет device pairing ([v3](../raw/20261010-server-rs-plan-v3.md) §4.3).

## Открытое

- Список команд `bb` CLI, которые реально вызывают агенты и скиллы, ещё не
  снят. v2 §7 п. 8 предлагает снять его в волне 0.
- Не решено, когда удалять `apps/mobile` и `apps/app`: v3 §8 п. 11, ответа
  пользователя нет ([решения](../raw/20261010-resheniya-polzovatelya.md)).
- Нет источника, по которому сверено, что 71 маршрута TUI хватает экранам
  Flutter v1. v3 утверждает это без перечня
  ([v3](../raw/20261010-server-rs-plan-v3.md) §4.1).
