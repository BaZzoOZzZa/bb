# Spike встроенного JS-рантайма (deno_runtime)

| | |
|---|---|
| **Рубрика** | `port-servera` |
| **Обновлена** | 10 октября 2026 |
| **Источники** | [spike-deno-runtime](../raw/20261010-spike-deno-runtime.md), [server-rs-plan-v1](../raw/20261010-server-rs-plan-v1.md), [server-rs-plan-v2](../raw/20261010-server-rs-plan-v2.md), [server-rs-plan-v3](../raw/20261010-server-rs-plan-v3.md), [решения пользователя](../raw/20261010-resheniya-polzovatelya.md) |

## Суть

Spike проверял, смогут ли плагины bb без изменений работать внутри
Rust-бинарника со встроенным `deno_runtime` 0.267 (V8 150, Node compat).
Вердикт — **GO**: загрузились все 41 серверный бандл и все 7 host-артефактов.
Цена — бинарник 139 МБ, примерно 250 МБ RSS на все плагины и чистая сборка
4 минуты при 5.2 ГБ target. На spike стоял план v1. Позже в тот же день план v2
от JS-рантайма отказался, и spike в текущем плане не используется. Код spike
лежит на ветке `server-rs` (коммит `f97dd9ea4`, `apps/server-rs/spikes/plugin-host`).

## Что говорят источники

### Зачем

Пользователь выбрал для плагинов «Встроенный JS-рантайм» и одобрил анализ и
spike ([решения](../raw/20261010-resheniya-polzovatelya.md)).

### Как устроен

По отчёту spike ([spike](../raw/20261010-spike-deno-runtime.md)):

- `MainWorker` с Node compat, свой загрузчик модулей и Rust-расширение с ops
  plugin host.
- Вход — готовые `.bundled-runtime/dist/server.js` и `host.js`. Node нужен
  только на этапе сборки бандлов.
- Заглушка plugin API: JS-слой поверх Rust ops. Она покрывает KV, plugin SQLite,
  settings, RPC, CLI, events, background services, providers, logger и прокси
  `bb.sdk`.
- `better-sqlite3` (native addon) заменён JS-шимом поверх `rusqlite`.
- Код склейки занимает около 1.6k строк: JS 634, Rust 941.

Ключевые файлы spike перечислены в конце [отчёта](../raw/20261010-spike-deno-runtime.md).
Сам код здесь не пересказывается, он лежит в
`apps/server-rs/spikes/plugin-host/` на ветке `server-rs`.

### Что заработало

- 41 из 41 серверного бандла загружается, 7 host-артефактов импортируются,
  включая bridge-и acp, codex и pi. Шесть ранних падений объяснялись дырами в
  заглушке API, рантайм был ни при чём.
- Плагины thread-list, automations (миграции в WAL, фоновый сервис с abort),
  secrets, серверная часть provider-claude-code. Сервисы workflows (QuickJS/wasm),
  push-notifications (undici) и github (запускает `gh`).
- Bridge провайдера под штатным worker entry SDK: `initialize`,
  `provider/installation/status` (запускает `claude --version`), `model/list`
  через `query()` Claude Agent SDK. Настоящий ход агента не запускался.
- Node API, которые используют бандлы, работают. Проблем ESM/CJS нет. Native
  addons не нужны, кроме зашимленного `better-sqlite3`.

([spike](../raw/20261010-spike-deno-runtime.md))

### Замеры

32 ядра, release, prebuilt V8 ([spike](../raw/20261010-spike-deno-runtime.md)):

| | Без snapshot | Со snapshot |
|---|---|---|
| Бинарник (stripped, с ICU) | 139 МБ | 139 МБ |
| Старт до первого eval | 165 мс | 43 мс |
| RSS при старте | 68 МБ | 60 МБ |
| RSS, 4 плагина | 147 МБ | 147 МБ |
| RSS, 41 плагин + 7 host-артефактов | — | 253 МБ |

- Чистая сборка со snapshot идёт 236 с и даёт 5.2 ГБ target, `deno_runtime`
  компилируется дважды. Инкрементальная сборка — 56–64 с.
- Первый ответ bridge: 297 мс во встроенном рантайме против 240 мс под Node.
  Около 200 мс уходит на разбор 2 МБ `host.js`.
- Если урезать расширения вручную, бинарник по оценке будет около 90–110 МБ.

### Что сломалось или не проверено

- Заглушке SDK не хватает методов (`sdk.subscribe`, `theme.catalog`,
  `threads.list`).
- Необработанный rejection одного плагина «протекает» в следующий вызов.
  Помогает глобальный обработчик `unhandledrejection`.
- Особенности snapshot: lazy TS-исходники нужно транспилировать в `build.rs`.
  Без явного `--target` сборки V8 для host и target одновременно пишут
  `librusty_v8.a` и портят его.
- Остаточные риски: дыры в SQLite-шиме, hot reload (module map не выгружает
  модули). Не проверены `node:http2`/gRPC, туннель `ws` в connect, настоящие ходы
  агента и проброс HTTP-маршрутов.

([spike](../raw/20261010-spike-deno-runtime.md))

### Рекомендация spike по мосту plugin API

Оставить TS-слой plugin API (около 10.7k строк TS) и настоящий SDK-клиент внутри
рантайма и дать им 30–40 Rust ops. Оценка — 2–3k строк Rust и 1–2k строк правок
TS. Альтернатива — переписать plugin API на Rust: около 6–8k строк и высокий
риск расхождения поведения
([spike](../raw/20261010-spike-deno-runtime.md)).

### Окружение во время spike

Диск был заполнен: на корне оставалось 323 МБ. `node_modules/.pnpm` (4.4 ГБ)
перенесён в tmpfs `/tmp/claude-1000/nm/.pnpm` и подключён симлинком, который
сломается после перезагрузки. `CARGO_HOME` и target лежали в `/tmp`
([spike](../raw/20261010-spike-deno-runtime.md)). План v1 требует исправить это до
начала работ ([v1](../raw/20261010-server-rs-plan-v1.md) §1). Тема диска —
[[disk-i-kesh-sborok]].

### Судьба spike в планах

- v1 строит на spike всю архитектуру плагинов: крейты `bb-plugin-host` и
  `bb-js-runtime`, волну 3 «Хост плагинов на сервере» и запасные варианты
  (Node-sidecar, гибрид) на случай no-go в волне 3
  ([v1](../raw/20261010-server-rs-plan-v1.md) §1, §2.1, §4).
- v2: «deno_runtime не нужен», «v1-spike не используется». Ради примерно 10
  тонких обязательных плагинов встраивать V8 нерационально
  ([v2](../raw/20261010-server-rs-plan-v2.md) §5, §7 п. 4).
- v3 сохраняет решение v2 «нет JS-рантайма»
  ([v3](../raw/20261010-server-rs-plan-v3.md) §8 п. 14).

## Что из этого следует

- Технически spike снял главный риск v1: Node compat достаточен. Отказ в v2
  объясняется не провалом spike, а тем, что сжался охват. Без web UI и
  сторонних плагинов цена V8 (размер, сборка, кросс-компиляция) перестала
  окупаться. Вывод сделан по [v2](../raw/20261010-server-rs-plan-v2.md) §5 и
  [spike](../raw/20261010-spike-deno-runtime.md).
- Сравнение по редакциям — в [[port-servera-evolyuciya-planov]]. Риски, которые
  ушли вместе с рантаймом, — в [[port-servera-riski]].
- Замеры spike остаются ориентиром, если вопрос о сторонних плагинах или
  публичном plugin API вернётся (v2 §7 п. 2 откладывает его, но не исключает).

## Расхождения

**Расхождение: GO против «не нужен».** Spike (10 октября) дал вердикт GO, и v1
(10 октября) на него опирается
([spike](../raw/20261010-spike-deno-runtime.md),
[v1](../raw/20261010-server-rs-plan-v1.md) §1). v2 (10 октября) отказывается от
`deno_runtime` полностью, пользователь соглашается, v3 подтверждает
([v2](../raw/20261010-server-rs-plan-v2.md) §5;
[решения](../raw/20261010-resheniya-polzovatelya.md);
[v3](../raw/20261010-server-rs-plan-v3.md) §8 п. 14). Результат spike верен, но в
текущем плане не применяется.

**Расхождение: ops и их число.** Spike рекомендует 30–40 Rust ops и оценивает их
в 2–3k строк Rust ([spike](../raw/20261010-spike-deno-runtime.md)). v1 закладывает
около 35 ops, а на хост плагинов и JS-бутстрап — 6–9k строк Rust и 3–5k JS, то
есть заметно больше оценки spike
([v1](../raw/20261010-server-rs-plan-v1.md) §2.1, §5). Вероятно, в оценку v1
вошли жизненный цикл плагинов, полный SQLite-шим и HTTP/WS bridge, но прямо
источник этого не говорит.

**Расхождение: переписывать на Rust.** Spike называет перенос plugin API на Rust
рискованной альтернативой (6–8k строк, дрейф поведения)
([spike](../raw/20261010-spike-deno-runtime.md)). v2 идёт дальше и переписывает
на Rust не API, а сами обязательные плагины
([v2](../raw/20261010-server-rs-plan-v2.md) §3, §5). Риск дрейфа он снимает тем,
что отказывается от совместимости с внешними плагинами: публичного plugin API в
первой версии нет.

## Открытое

- Нет источника о том, исправлено ли окружение после spike: симлинк
  `node_modules/.pnpm` в tmpfs, `CARGO_HOME` в `/tmp`. Возможно, это есть в
  журнале инфраструктуры, см. [[disk-i-kesh-sborok]].
- Не сказано, остаётся ли код spike на ветке `server-rs` или будет удалён.
