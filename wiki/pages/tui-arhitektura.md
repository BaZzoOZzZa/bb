# Архитектура Rust TUI

| | |
|---|---|
| **Рубрика** | `tui` |
| **Обновлена** | 10 октября 2026 |
| **Источники** | [20261009-tui-plan.md](../raw/20261009-tui-plan.md), [20261009-tui-maps.json](../raw/20261009-tui-maps.json), [20261009-tui-volna-1-otchety.md](../raw/20261009-tui-volna-1-otchety.md), [20261009-tui-volna-2-otchety.md](../raw/20261009-tui-volna-2-otchety.md), [20261010-tui-volna-3-otchety.md](../raw/20261010-tui-volna-3-otchety.md), [20261010-tui-evil-otchety.md](../raw/20261010-tui-evil-otchety.md), [20261010-tui-organizaciya-sajdbara-otchety.md](../raw/20261010-tui-organizaciya-sajdbara-otchety.md), [20261010-resheniya-polzovatelya.md](../raw/20261010-resheniya-polzovatelya.md), [20261010-infrastruktura-zhurnal.md](../raw/20261010-infrastruktura-zhurnal.md) |

## Суть

TUI — чисто клиентское Rust-приложение в `apps/tui`: cargo-workspace из пяти
крейтов (`bb-wire` — типы контракта, `bb-client` — HTTP/WS-транспорт и bb
connect, `bb-store` — кэш и инвалидация, `bb-view` — порт `thread-view`,
`bb-tui` — ratatui-приложение). Оно говорит с сервером bb напрямую по
публичному `/api/v1`, `/ws` и `/ws/terminals/:id`, сервер под него не меняется.
Realtime-канал несёт только инвалидации, поэтому `bb-store` после каждого
`changed` перезапрашивает данные по REST. Внутри — модель в стиле Elm/TEA:
`update()` меняет состояние и возвращает эффекты, отрисовка никогда не ждёт
сеть. Сборка, запуск и флаги описаны в [`apps/tui/README.md`](../../apps/tui/README.md).

## Что говорят источники

**Решения пользователя (2026-10-09).** TUI общается с bb «напрямую HTTP/WS»,
код лежит в `apps/tui` этого репозитория, сервер под TUI не меняется («Нет,
только клиент»), работа идёт в своём форке, bb connect нужен «сразу»
([решения](../raw/20261010-resheniya-polzovatelya.md)).

**Карты подсистем (2026-10-09)** описывают то, во что TUI встраивается
([карты](../raw/20261009-tui-maps.json)):
- сервер — Hono на Node, по умолчанию `127.0.0.1:38886`, около 209 типизированных
  маршрутов под `/api/v1`; схемы запросов на zod, а у большинства ответов есть
  только TypeScript-типы, OpenAPI нет (карта `transport`);
- `/ws` шлёт только сообщения `changed` без данных, токенного стрима нет;
  ассистентский текст «растёт» как строка таймлайна, которую клиент перезапрашивает
  с `afterSequence` и применяет дельту (карты `thread-view`, `transport`);
- таймлайн строит сервер (`buildThreadTimelineFromEvents`), клиент только
  перегруппировывает строки; `formatThreadTimelineText` из CLI назван лучшим
  референсом для Rust TUI (карта `thread-view`);
- локальный API без авторизации: только привязка к loopback и проверка
  Host/Origin; удалённо через bb connect — заголовок `x-bb-connect-machine` для
  REST и cookie desktop-session для обоих WebSocket (карты `transport`,
  `runtime-infra`);
- терминал — base64-кадры с seq, replay и опциональным ack; без ack вывод
  встаёт (карта `runtime-infra`);
- React-половина плагинов (около 22 видов слотов) в терминале не исполнима, а
  сайдбар тредов сам является плагином (карта `plugins-ui`), см.
  [[tui-sajdbar-organizaciya]].

**План (2026-10-09)** задал архитектуру ([план](../raw/20261009-tui-plan.md)):
- раскладка крейтов, `apps/tui` как пакет `@bb/tui` в pnpm/turbo, чтобы
  работало `pnpm exec turbo run build --filter=@bb/tui`;
- генерация Rust-типов: turbo-задача `@bb/server-contract#generate:json-schema`
  из zod, затем `typify` в `build.rs`, сгенерированное не коммитится;
- порядок поиска сервера: `--server-url` → `BB_SERVER_URL` →
  `~/.bb/bb-app-runtime.json` с проверкой pid → `http://127.0.0.1:38886`, затем
  `/health` и `/api/v1/system/version` с мягкой проверкой версии;
- HTTP-клиент без `Origin`, с `x-bb-app-surface: api`, JSON-типом на всех
  мутациях (включая DELETE с телом), таймаутом 75 s и переключением URL по
  `410 server_moved`;
- одно соединение `/ws`: ping около 20 s, реконнект 1 s ×1.5 до 30 s, подписки с
  подсчётом ссылок; таблица «change → перезапрос» и debounce около 50–100 мс для
  таймлайна;
- TEA: `AppState` + `Action` + `update()`, асинхронные задачи шлют `Action` в
  mpsc; раскладка «сайдбар | таймлайн + композер | правая панель»; кеймап от
  `APP_COMMAND_IDS` с пользовательскими переопределениями с сервера.

**Как это построено (волна 1, 2026-10-09)**
([волна 1](../raw/20261009-tui-volna-1-otchety.md)):
- E0: edition 2024, Rust 1.88+, зависимости объявлены заранее в
  `[workspace.dependencies]` (tokio, reqwest 0.13, tokio-tungstenite 0.30,
  ratatui 0.30, crossterm 0.29, pulldown-cmark, syntect, nucleo-matcher, vt100,
  keyring, notify-rust, clap). Пакетный `apps/tui/turbo.json` отключает кэш turbo;
  в `pnpm-lock.yaml` добавлена строка `apps/tui: {}`, без которой падает
  `pnpm install --frozen-lockfile`. reqwest 0.13 использует rustls с бэкендом
  aws-lc-rs.
- E1 (`bb-wire`): ручные serde-типы по zod-схемам. У строковых enum есть
  `Unknown`, у tagged-union — последний вариант `Unknown(serde_json::Value)`,
  сохраняющий исходный JSON; структуры с `#[serde(default)]`; частичные
  обновления различают «не трогать», «очистить», «задать»; время — `i64`
  миллисекунд; пути строит модуль `routes.rs`.
- E2/E16 (`bb-client`): поиск сервера как в плане (каталог данных —
  `$BB_DATA_DIR`, по умолчанию `~/.bb`), проба с предупреждениями, в том числе
  для версии старше 0.45.0; realtime с ping 20 s и реконнектом при отсутствии
  pong 10 s, broadcast на 1024 события (отставший потребитель получает `Lagged`
  и должен перезапросить всё); терминальный транспорт с replay, авто-ack,
  очередью ввода до 1 MiB и heartbeat 15/45 s; bb connect (redeem кода,
  desktop-session с обновлением за 5 минут, секреты в логах как `<redacted>`);
  профили серверов в `~/.config/bb-tui/servers.json`, креденшлы в keyring ОС или
  в `credentials.json` с правами 0600.
- E3 (`bb-store`): один tokio-таск, публикует `watch::Receiver<Arc<StoreSnapshot>>`;
  строки таймлайна как `Arc<TimelineRow>`, так что проверка «тот же объект» из TS
  становится сравнением указателей; debounce 50 мс с потолком 200 мс,
  `turn/completed` сбрасывается сразу; одна выборка на ресурс одновременно;
  ненаблюдаемые данные только помечаются устаревшими.

**Волна 2 (2026-10-09)** ([волна 2](../raw/20261009-tui-volna-2-otchety.md)):
- `bb-view` — чистый крейт без ratatui, порт `timeline-view.ts`,
  `timeline-row-title.ts`, `formatThreadTimelineText` и соседних модулей.
  Golden-проверка: вывод TS-форматтера и Rust совпал байт в байт на синтетическом
  таймлайне из 31 строки и на 5 живых тредах (около 31 тыс. строк).
- E4: цикл, в котором `update()` возвращает работу (мутации, наблюдение за
  тредом, обновления), а один tokio-цикл сливает клавиши, обновления store,
  завершённые мутации и тик 200 мс. Мутации идут через трейт `Api`, который в
  тестах мокается.
- E5 добавил `--read-only` / `BB_TUI_READ_ONLY`; ревью волны подтвердило, что
  блокировка сделана в одном месте `update()` и отбрасывает все мутации и
  создание тредов. Ревью же включило `preserve_order` у serde_json, чтобы
  аргументы инструментов шли в исходном порядке.

**Волна 3 и после (2026-10-10).** Появились файл настроек
`~/.config/bb-tui/config.toml` (разбирается `toml_edit`, потому что `toml` нет в
офлайн-кэше), `bb-tui doctor`, мышь и цветовые схемы
([волна 3](../raw/20261010-tui-volna-3-otchety.md)). Evil-раскладка добавила
модули `bindings`, `evil`, `vi`, `edit`, `ex`, `window`, `which_key` и общий
движок read-only буферов `rbuf.rs` для шести видов
([evil](../raw/20261010-tui-evil-otchety.md)), см. [[tui-evil-raskladka]].
Организация сайдбара добавила `bb-wire/src/thread_list.rs` и чтение настроек
плагина thread-list через его RPC `listPreferences`
([сайдбар](../raw/20261010-tui-organizaciya-sajdbara-otchety.md)).

**Среда сборки.** Cargo в песочнице агента работает с
`CARGO_HOME=$TMPDIR/cargo-home` и, как правило, `--offline`: crates.io через
прокси недоступен ([инфра-журнал](../raw/20261010-infrastruktura-zhurnal.md);
то же отмечают отчёты E1–E3 в [волне 1](../raw/20261009-tui-volna-1-otchety.md)).
Подробнее — [[pesochnica-agenta]].

## Что из этого следует

- Вывод (из карт и решения «только клиент»): вся продуктовая логика, которую web
  держит на клиенте, портируется в Rust — правила создания треда
  (`useThreadCreationOptions` → `creation.rs` в E8), заголовки таймлайна
  (`bb-view`), правила уведомлений плагина push-notifications (E12). Цена —
  постоянная сверка с web; механизм сверки — golden-тесты и read-only
  live-тесты, описанные в [[tui-volny-i-epiki]].
- Вывод: лениентный разбор (`Unknown`-варианты) — ответ на риск дрейфа
  контракта из плана и карт; живые прогоны волны 2 не нашли неизвестных видов
  строк ([волна 2](../raw/20261009-tui-volna-2-otchety.md)).
- Перенос сервера на Rust ([[port-servera-evolyuciya-planov]]) и Flutter-клиент
  на Rust-ядре ([[flutter-rust-yadro-frb]]) опираются на те же крейты; решение о
  выносе логики из `bb-tui` в общее ядро пользователь на 2026-10-10 не принял
  ([решения](../raw/20261010-resheniya-polzovatelya.md)).

## Расхождения

**Генерация типов против ручных типов.** План (2026-10-09) предлагал генерировать
`bb-wire` из zod через JSON Schema и `typify`, а ручные типы оставить только для
MVP ([план](../raw/20261009-tui-plan.md)). Отчёт E1 (2026-10-09) описывает только
ручные типы, написанные по zod-схемам, без генератора; golden-тестов против
dev-сервера в E1 не было — фикстуры синтетические
([волна 1](../raw/20261009-tui-volna-1-otchety.md)). Проверку живыми ответами
позже дали read-only live-тесты волны 2
([волна 2](../raw/20261009-tui-volna-2-otchety.md)). Почему генератор не сделан,
источники прямо не говорят.

**bb connect в MVP.** План вынес удалённый доступ в отдельный эпик «не MVP»
([план](../raw/20261009-tui-plan.md)); пользователь ответил «Сразу»
([решения](../raw/20261010-resheniya-polzovatelya.md)), и E16 сделан вместе с E2
в первой волне ([волна 1](../raw/20261009-tui-volna-1-otchety.md)).

**Изменения сервера.** План предлагал серверные доработки: endpoint
resolved-options для создания треда, опциональный delta-стрим в `/ws`, отдачу
готовых заголовков ([план](../raw/20261009-tui-plan.md)). Решение «только клиент»
([решения](../raw/20261010-resheniya-polzovatelya.md)) их сняло: логика создания
портирована на клиент в E8 ([волна 2](../raw/20261009-tui-volna-2-otchety.md)),
стриминг идёт перезапросами.

**Виджет редактора.** План называл `tui-textarea`; E0 взял `ratatui-textarea`
0.9, потому что `tui-textarea` 0.7 несовместим с ratatui 0.30
([план](../raw/20261009-tui-plan.md), [волна 1](../raw/20261009-tui-volna-1-otchety.md)).

**Debounce.** План — около 50–100 мс для таймлайна; E3 — 50 мс с потолком
ожидания 200 мс ([план](../raw/20261009-tui-plan.md),
[волна 1](../raw/20261009-tui-volna-1-otchety.md)).

**Сознательные отступления store от web** (E3, 2026-10-09): изменение
read-state перезапрашивает сайдбар, а не только помечает; изменения проектов,
хостов и system идут через общий debounce; переписывание истории отбрасывает
загруженные старые страницы; нет 1-секундного throttled-перезапроса списков.
Ревью волны 1 признало их безвредными
([волна 1](../raw/20261009-tui-volna-1-otchety.md)).

**Старое значение permission.** E1 разбирал `"workspace-write"` как `Unknown`;
ревью волны 1 исправило на `accept-edits`, как делает сервер
([волна 1](../raw/20261009-tui-volna-1-otchety.md)).

## Открытое

- Нет вытеснения из кэша store: ненаблюдаемые треды и turn details остаются в
  памяти до завершения ([волна 1](../raw/20261009-tui-volna-1-otchety.md)).
- Сессия bb connect живёт только в памяти, фонового обновления нет; путь keyring
  не проверен на реальном keyring ([волна 1](../raw/20261009-tui-volna-1-otchety.md)).
- Сохранённый «активный» профиль не выбирается при старте автоматически
  ([волна 3](../raw/20261010-tui-volna-3-otchety.md)).
- Вопросы плана о целевых терминалах (kitty/sixel, Windows/conpty) и
  кросс-компиляции под macOS/Windows в источниках не решены; релиз пока только
  linux x86_64 ([план](../raw/20261009-tui-plan.md),
  [инфра-журнал](../raw/20261010-infrastruktura-zhurnal.md)), см. [[relizy-tui]].
- Нужен ли генератор типов из zod, или ручные типы остаются навсегда, — не
  решено.
