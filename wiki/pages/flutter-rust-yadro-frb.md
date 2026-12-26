# Rust-ядро Flutter-клиента через flutter_rust_bridge

| | |
|---|---|
| **Рубрика** | `flutter-klient` |
| **Обновлена** | 10 октября 2026 |
| **Источники** | [20261010-server-rs-plan-v3.md](../raw/20261010-server-rs-plan-v3.md), [20261010-server-rs-plan-v2.md](../raw/20261010-server-rs-plan-v2.md), [20261010-resheniya-polzovatelya.md](../raw/20261010-resheniya-polzovatelya.md) |

## Суть

Логика Flutter-клиента живёт в Rust и переиспользует крейты TUI (`bb-wire`,
`bb-client`, `bb-store`, `bb-view`) плюс новые `bb-app-core` и `bb-rt`; Dart
связан с ними через flutter_rust_bridge v2 (FRB) и отдельный крейт-фасад
`bb_core`. Для мобилки нужно ≈1.5–2.5 нед. правок крейтов, для Web ещё
≈2.5–3.5 нед. План v3 рекомендует Rust-ядро на всех платформах, а на Web —
однопоточный режим FRB, чтобы не требовать COOP/COEP и HTTPS; решение по Web
принимается по итогам wasm-spike на 3–5 дней. Чистый Dart на Web — последний
запасной вариант.

## Что говорят источники

### Решение пользователя

Ядро клиента → «Rust-ядро через FRB», платформы первой версии — Android, iOS,
Web ([20261010-resheniya-polzovatelya.md](../raw/20261010-resheniya-polzovatelya.md),
10 октября 2026).

### Принципы (план v3, §1)

По [20261010-server-rs-plan-v3.md](../raw/20261010-server-rs-plan-v3.md):
- один контракт `bb-wire` для сервера, TUI и Flutter — дрейф ловится компиляцией
  и schema-тестами;
- логика клиента в Rust один раз: группировка сайдбара, дефолты нового треда,
  модели запросов, ранжирование упоминаний, правила send (queue/steer),
  инвалидация и merge таймлайна;
- через FFI не передаётся `StoreSnapshot`: Rust отдаёт проекции под экран
  (строки со стабильными id) и диффы; крупный текст (markdown, патчи) — за
  opaque-хэндлами с ленивой подгрузкой;
- FRB-клей в отдельном крейте `bb_core`, на который не действует workspace-lint
  `unsafe_code = "forbid"`; ядро остаётся без зависимости от FRB.

### Состояние крейтов (план v3, §3.1)

| Крейт | Строк | Android/iOS | wasm32 |
|---|---|---|---|
| bb-wire | 7.4k | ок | ок |
| bb-view | 6.5k | ок | ок (убрать неиспользуемый `chrono`) |
| bb-store | 3.0k | ок | блок: `tokio::spawn`, `sleep_until`, `tokio::time::Instant`, Send-границы в `Backend` и `SubscriptionGuard` |
| bb-client | 4.3k | почти ок | блок: tokio-tungstenite/`TcpStream`, actor-ы на `tokio::spawn`/`interval`, `.timeout()`/redirect в reqwest, ручной `Cookie`, `SystemTime::now()` (connect.rs:129 паникует), `std::fs`/`dirs` |

Устройство самих крейтов TUI — на [[tui-arhitektura]] и в
[apps/tui/README.md](../../apps/tui/README.md).

### Что менять для мобилки (план v3, §3.2; ≈1.5–2.5 нед. с FRB-скаффолдом)

- Пути (`discovery.rs`, `profiles.rs`) за фичей `native-desktop`, которую
  включает только TUI; app-data путь передаётся из Dart.
- TLS: `webpki-roots` вместо `rustls-tls-native-roots` (или
  `rustls-platform-verifier-android`), иначе WSS/HTTPS на Android падают в
  рантайме.
- `keyring` выключен, секреты — flutter_secure_storage.
- `Auth::Bearer(token)` рядом с `None` и `Connect`, общий для TUI и Flutter.
- Новый крейт `bb-app-core`: вынос 6–8k строк UI-free логики из bb-tui
  (`sidebar.rs` + `thread_list.rs`, `creation.rs` + `execution.rs`,
  `interaction.rs`, `mentions.rs` + `fuzzy.rs` с UTF-16 offsets, `drafts.rs`,
  правила уведомлений, правила send/queue/steer из `compose.rs` — последние
  переплетены с vi и keymap). ≈2–3 нед., TUI переходит на новый крейт в том же
  PR.
- `bb_core`: `watch_*(…, sink: StreamSink<Vm>)` держит `Interest` и проецирует
  снапшот в VM экрана; явный `RustOpaque<WatchHandle>::dispose()` из `dispose()`
  виджета, потому что отмену Dart-подписки Rust видит только на следующем
  `add()`. Мутации — обычные `async fn`.

### Что менять для Web (план v3, §3.2; +2.5–3.5 нед.)

- Крейт `bb-rt`: `spawn` (tokio или `wasm_bindgen_futures::spawn_local`),
  таймеры (tokio::time или wasmtimer/gloo-timers), `Instant` из `web-time`.
- Маркер-трейты `MaybeSend`/`MaybeSync` для `Backend`, `RealtimeSubscriber`,
  `SubscriptionGuard` и футур actor-ов.
- Трейты `HttpTransport` и `WsTransport` со своим `WsMsg`; нативная реализация
  остаётся байт-в-байт, web — reqwest-wasm или gloo-net.
- tokio без `features = ["full"]`, на wasm только `sync` и `macros`.
- Auth на Web — HttpOnly-cookie, которую браузер носит сам, включая WS-upgrade.
- Регрессия TUI: тесты bb-store с paused time должны проходить через bb-rt без
  изменений.

### Однопоточный и многопоточный FRB на Web (план v3, §3.3–3.4)

- Многопоточный FRB v2 web требует cross-origin isolation:
  `Cross-Origin-Opener-Policy: same-origin` и
  `Cross-Origin-Embedder-Policy: require-corp` (Safari не принимает
  `credentialless`); вероятно, nightly и `-Z build-std` — не подтверждено,
  проверить в spike.
- Isolation, service worker и Web Push работают только в secure context
  (`localhost` или HTTPS); по `http://192.168.x.x` или Tailscale IP
  многопоточный FRB не заработает в принципе.
- `require-corp` ломает CDN Flutter (CanvasKit, Roboto с gstatic) и popup-флоу,
  поэтому `flutter build web --no-web-resources-cdn` и шрифты в бандле.
- Размер: Flutter web ≈2 МБ+ и Rust wasm 2–4 МБ до сжатия; холодный старт в
  мобильном браузере заметен.

Рекомендация v3: Rust-ядро везде, на Web однопоточный FRB
(`default_dart_async: false`). Довод: работа ядра — лёгкий JSON-merge,
блокировка UI-потока скорее всего незаметна; однопоточный режим снимает
COOP/COEP, SharedArrayBuffer, nightly и HTTPS, Web работает по Tailscale IP и в
LAN. Многопоточный режим включается позже флагом сервера (`BB_WEB_ISOLATION`,
§4.2), когда есть HTTPS через Tailscale Serve.

### Сравнение с чистым Dart на Web (план v3, §3.4)

| | Rust-ядро на wasm | Чистый Dart на Web |
|---|---|---|
| Работа | 2.5–3.5 нед. поверх мобилки | 4–6 нед. порта (DTO через codegen, WS-клиент, инвалидация, merge таймлайна, часть bb-view) |
| Поддержка | одна реализация логики для TUI, мобилки и Web | две реализации тонкой логики (stale cursor, epochs, deferred content), golden-фикстуры в Rust и Dart |
| Эксплуатация | wasm, размер бандла, возможно nightly и headers | проще: нативные fetch, WS, cookies |

### Гейт F1 (план v3, §3.4, §7)

wasm-spike на 3–5 дней в начале трека F: `bb-wire` + `bb-view` + урезанный
`bb-store` + WS через `bb-rt`, однопоточный FRB, замер блокировок на реальном
треде. Критерий провала — FRB без потоков нестабилен или jank > 16 мс на
типичной дельте. Запасной путь — Dart-транспорт на Web при Rust-логике без
tokio; чистый Dart — последний вариант.

### Риски (план v3, §7)

wasm и FRB на Web (однопоточный режим, размер бандла, Safari); рефактор
bb-client/bb-store задевает TUI; вынос логики из bb-tui конфликтует с
параллельной работой над TUI (делать одним заходом в F2); lifecycle StreamSink
при pause/resume и hot restart может утекать tokio-задачами — нужны явные
`dispose` и pause/resume API в bb-store; TLS-корни на Android — webpki-roots с
F0.

## Что из этого следует

- Вывод из §3.2: Flutter-трек меняет рантайм-путь TUI (`bb-rt`, транспорты,
  `bb-app-core`), поэтому его стоит согласовывать с волнами TUI —
  [[tui-volny-i-epiki]], [[tui-arhitektura]].
- Вывод из §3.3 и §4.2: выбор однопоточного FRB определяет и требования к
  серверу (флаг isolation, MIME `.wasm`, кэш) — см. [[port-servera-ohvat]], и
  к push в браузере, которому HTTPS нужен в любом случае —
  [[flutter-push-unifiedpush]].
- Экраны и оценки трека F — на [[flutter-klient-obzor]]; сборка `bb_core` и
  сверка сгенерированного кода — на [[flutter-tuling-i-dostavka]].

## Расхождения

**Расхождение: Rust-логика против TS-клиента.** План v2
([20261010-server-rs-plan-v2.md](../raw/20261010-server-rs-plan-v2.md), 10 октября
2026, §1) строил мобильного клиента на TS-пакетах `@bb/client-core`,
`@bb/thread-view`, `@bb/core-ui`, `@bb/sdk`, так что у контракта было две
поверхности — `bb-wire` для TUI и TS-клиенты для мобилки (таблица сравнения v3,
§7). План v3 (10 октября 2026) переносит клиентскую логику в общие Rust-крейты,
и `bb-wire` становится единственной поверхностью контракта.

Внутренних противоречий по FRB в v3 нет; есть неподтверждённое — нужны ли
nightly и `-Z build-std` для многопоточного web (§3.3) — оно вынесено в spike.

## Открытое

Решения раздела 8 плана v3; на 10 октября 2026 пользователь их не дал
([20261010-resheniya-polzovatelya.md](../raw/20261010-resheniya-polzovatelya.md)):

- **Решение 1, Web с первого дня на Rust-ядре** в однопоточном FRB с гейтом F1.
  Рекомендация: да. Альтернатива — Web после Android/iOS, экономит ≈3 нед. в
  начале.
- **Решение 2, многопоточный FRB и COOP/COEP** только при HTTPS и под флагом
  сервера, по умолчанию isolation выключен. Рекомендация: да.
- **Решение 9, вынос `bb-app-core`** из bb-tui одним заходом до экранов v1.
  Рекомендация: да.
- Результаты wasm-spike (стабильность однопоточного FRB, jank, размер бандла,
  Safari) — spike не проводился: реализация остановлена.
