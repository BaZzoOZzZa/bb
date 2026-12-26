| | |
|---|---|
| **Откуда** | /home/bazzoozza/.bb/thread-storage/server-rs-plan-v3.md (bb thread thr_s5c5qm3src) |
| **Получен** | 2026-10-10 |
| **Кем опубликован** | агент-архитектор workflow Claude Code |
| **Редакция** | v3: Flutter-клиент на Rust-ядре (FRB) |
| **Язык** | отчёты агентов — английский, планы — русский |

# План переноса bb на Rust, v3: Rust-сервер + Flutter-клиент на общем Rust-ядре

Ветка `server-rs`. Заменяет v2 (`server-rs-plan-v2.md`) в части клиентов. Серверная часть v2 остаётся в силе (один процесс, без JS-рантайма, встроенные Rust-плагины) с правками из §4.

**Новые решения пользователя:**
- провайдер только **claude-code**;
- мобильный клиент — **новое Flutter-приложение** для Android, iOS и Web с первого дня;
- логика клиента пишется на Rust через **flutter_rust_bridge v2** и переиспользует крейты TUI: `bb-wire`, `bb-client`, `bb-store`, `bb-view`;
- push — **UnifiedPush/ntfy** в Rust-сервере;
- `apps/mobile` (RN) и `apps/app` (web SPA) **выбрасываются**;
- Mac нет. iOS собирается только на GitHub-hosted macOS без подписи. Flutter SDK и Android SDK установлены локально.

Источники: plan v2 и четыре карты: screens, frb-wasm, server-impact, tooling.

---

## 1. Итоговая архитектура

```
              ┌──────────────────────── bb (один Rust-процесс) ────────────────────────┐
              │ axum HTTP /api/v1 + /ws + /ws/terminals │ хостовое ядро (HostRpc::InProcess)│
              │ встроенные плагины (thread-list, automations, push, …)                  │
              │ device-auth (pairing) │ Web Push/VAPID sender │ статика Flutter web         │
              └───────────────▲───────────────────────────────▲────────────────────────┘
                              │ HTTP/WS (контракт = bb-wire)   │ Web Push (RFC 8030/8291)
     ┌────────────────────────┴───────────┐          ntfy / UnifiedPush / браузерный push
     │ общие клиентские крейты (apps/tui/crates) │
     │ bb-wire   типы контракта (serde, wasm-ok)  │
     │ bb-client транспорт HTTP/WS + auth          │ ← трейты транспорта/рантайма (bb-rt)
     │ bb-store  кэш, Interest, инвалидация        │
     │ bb-view   view-model таймлайна (wasm-ok)    │
     │ bb-app-core (НОВЫЙ) UI-free логика из bb-tui│
     └───────┬───────────────────────┬────────┘
             │                       │
        bb-tui (ratatui)      bb_core (FRB-фасад, apps/bb_flutter/rust)
                                     │ StreamSink view-model'ей, async-мутации
                              Flutter app apps/bb_flutter
                              Android (native) │ iOS (native, CI) │ Web (wasm)
```

Принципы:
- **Один контракт** — `bb-wire`. Сервер, TUI и Flutter используют одни и те же типы, поэтому дрейф ловится компиляцией и schema-тестами.
- **Логика клиента живёт в Rust один раз.** Это группировка сайдбара, дефолты нового треда, модели запросов, ранжирование упоминаний, правила отправки (queue/steer), инвалидация и merge таймлайна. Dart отвечает только за виджеты, навигацию, платформенные плагины (камера, push, secure storage) и lifecycle.
- **Через FFI не передаётся `StoreSnapshot`.** Rust отдаёт проекции под конкретный экран (строки сайдбара, строки таймлайна со стабильными id) и диффы. Крупный текст (markdown, патчи) остаётся за opaque-хэндлами и подгружается лениво.
- **FRB-клей лежит в отдельном крейте `bb_core`.** На нём не действует workspace-lint `unsafe_code = "forbid"`. Ядро остаётся без зависимости от FRB.

---

## 2. Flutter-клиент: экраны и оценка

Стек: go_router, Riverpod (поверх Rust-стримов), светлая и тёмная темы, `AppLifecycleState` управляет pause/resume store. Телефон — один стек экранов. Планшет и Web — два pane (в v1.1).

### v1 (обязательно)

| # | Поверхность | Dart, строк | пн | Суть |
|---|---|---|---|---|
| 0 | Фундамент | ~1.5k (+2–3k Rust фасада) | 3–4 | FRB API: менеджер профилей и соединений, Store-хэндл → StreamSink, VM таймлайна; секреты через flutter_secure_storage; кэш последнего снапшота на диске |
| 1 | Pairing и серверы | 1.2k | 1.5 | Direct URL с probe, QR-pairing по `bb pair` (mobile_scanner; на Web вставить код), список серверов, переключение, re-pair при 410 `server_moved` |
| 2 | Список тредов | 1.8k | 2 | организация project/chronological/machine, sort, pinned, вложенность, unread, индикаторы waiting/running, чип «N waiting»; свайпы pin/archive/read; pull-to-refresh |
| 3 | Таймлайн треда | 3.5k | 4–5 | markdown, сворачиваемые work/system/summary/turn-строки (заголовки из bb-view), отложенный контент по раскрытию, follow-bottom и FAB, подгрузка старых, unread-разделитель, lightbox, long-press копирование |
| 4 | Композер | 2.5k | 3 | send/queue/steer, stop, очередь (edit/send now/delete), пикеры model/reasoning/permission (провайдер фиксирован), баннеры plan/goal/todo, контекст-окно, история, черновики, typeahead `@`/`/`, вложения (камера, галерея, файлы) |
| 5 | Pending-запросы | 1.2k | 1.5 | approvals, plan review, вопросы (пейджер + Other), secret (маска, очистка), generic JSON; sheet вместо композера |
| 6 | Новый тред | 1.5k | 2 | project, environment, branch, model; недоступные варианты видны с причиной; строка готовности |
| 7 | Push | 0.8k | 1.5 | Android: UnifiedPush через плагин `unifiedpush` и дистрибьютор ntfy; тап открывает тред; badge; foreground-тосты из realtime. iOS и Web в v1 — только foreground |
| 8 | Настройки устройства | 0.7k | 0.7 | серверы, уведомления (тест, статус дистрибьютора), тема, haptics, диагностика |
| 9 | Deep links | 0.5k | 1 | `bb://thread/<id>`, неизвестный сервер ведёт в Add server; на Web это сам роутер |
| 10 | Баннер соединения и офлайн | 0.3k | 0.5 | connecting/reconnecting/offline/auth-expired; read-only по кэшу; мутации отключены |

**Итого v1:** ≈15–17k Dart, 2–3k Rust фасада, **18–24 пн**. Сюда не входят перенос логики из bb-tui (§3) и тулинг (§6).

### v1.1 (≈5k Dart, 7–9 пн + серверная часть)
- Поиск и архив: 0.7 пн.
- Read-only Info, Diff и File preview: 3 пн. Diff только unified, файлы сворачиваются, ленивые патчи, учитываются `on_demand` и `too_large`.
- Git-действия с подтверждением: 0.4 пн.
- Действия над сообщением (copy, retry, fork, в главный тред): 0.5 пн.
- Share intent и quick actions: 0.8 пн.
- Двухпанельный layout для планшета и Web: 1 пн.
- Web Push в браузере (service worker) и iOS-фолбэк (§4.4): 1.5 пн.

### Позже
Терминалы (xterm.dart поверх `terminal.rs`, ≈2.5 пн), automations (2 пн), серверные настройки, plugins, skills, machines, project settings (4–5 пн). Голосовой ввод — нет (решение 11 v2). Командная палитра — нет, на тач-экране её заменяет поиск.

### UX-решения, которые принимаются сразу
- **Таймлайн.** Виртуализированный список с ключами по row id (super_sliver_list). Стриминговые дельты коалесцируются в Rust: debounce store 50/200 мс, не чаще ≈30 fps.
- **Markdown.** Блоки разбивает Rust (`bb-view::markdown_split`), рендерит Dart (markdown_widget или gpt_markdown; flutter_markdown discontinued). Подсветку делает Dart (re_highlight/highlight), а не syntect: syntect раздувает wasm, а `onig` не собирается под wasm.
- **Код.** Горизонтальный скролл на блок, переключатель wrap, кнопка copy, полноэкранный просмотр.
- **Клавиатура.** Композер прижат к IME. Enter вставляет перевод строки, отправляет кнопка. С железной клавиатурой Ctrl/Cmd+Enter отправляет, Esc закрывает sheet.
- **Lifecycle.** На `paused` закрыть `/ws` и остановить поллинг. На `resumed` переподключиться и инвалидировать всё. Неотправленное хранится как черновик, автоотправки после reconnect нет.

---

## 3. Rust-ядро клиента под FRB и wasm

### 3.1 Состояние крейтов

| Крейт | Строк | Android/iOS | wasm32 |
|---|---|---|---|
| bb-wire | 7.4k | ок | ок |
| bb-view | 6.5k | ок | ок (неиспользуемый `chrono` убрать) |
| bb-store | 3.0k | ок | **блок:** `tokio::spawn`, `sleep_until`, `tokio::time::Instant`, Send-границы в `Backend` и `SubscriptionGuard` |
| bb-client | 4.3k | почти ок | **блок:** tokio-tungstenite/`TcpStream` (ws.rs), actor-ы на `tokio::spawn`/`interval` (realtime.rs, terminal.rs), `.timeout()`/redirect в reqwest, ручной `Cookie`-заголовок (auth.rs), `SystemTime::now()` (connect.rs:129 паникует), `std::fs`/`dirs` |

### 3.2 Что менять

**Для мобилки** (≈1.5–2.5 нед. вместе с FRB-скаффолдом):
- Пути (`discovery.rs`, `profiles.rs`) не вычислять через `dirs`: модули гейтятся фичей `native-desktop`, которую включает только TUI, а app-data путь передаётся из Dart.
- TLS: вместо `rustls-tls-native-roots` взять `webpki-roots` (или подключить `rustls-platform-verifier-android` в Gradle). Иначе WSS и HTTPS на Android падают в рантайме.
- `keyring` выключен, секреты хранит flutter_secure_storage.
- `Auth::Bearer(token)` рядом с `None` и `Connect` в `auth.rs`. Общий для TUI и Flutter.
- Новый крейт **`bb-app-core`**: из bb-tui выносится 6–8k строк UI-free логики. Это `sidebar.rs` + `thread_list.rs`, `creation.rs` + `execution.rs`, `interaction.rs`, `mentions.rs` + `fuzzy.rs` (UTF-16 offsets), `drafts.rs`, правила уведомлений из `notifications.rs` и правила send/queue/steer из `compose.rs`. Последние переплетены с vi и keymap, их отделять аккуратно. ≈2–3 нед., TUI переходит на новый крейт в том же PR.
- `bb_core`: `watch_*(…, sink: StreamSink<Vm>)` держит `Interest` и проецирует снапшот в VM экрана. Явный `RustOpaque<WatchHandle>::dispose()` вызывается из `dispose()` виджета, потому что отмену Dart-подписки Rust видит только на следующем `add()`. Мутации — обычные `async fn`.

**Для Web** (+2.5–3.5 нед.):
- Крейт **`bb-rt`**: `spawn` (tokio или `wasm_bindgen_futures::spawn_local`), `sleep`/`sleep_until`/`interval`/`timeout` (tokio::time или wasmtimer/gloo-timers), `Instant` из `web-time`. Нужен и для `SystemTime` в connect.rs.
- Маркер-трейты `MaybeSend`/`MaybeSync` для `Backend`, `RealtimeSubscriber`, `SubscriptionGuard` и футур actor-ов.
- Трейты `HttpTransport` и `WsTransport` с собственным `WsMsg` вместо `tungstenite::Message`. Нативная реализация (reqwest + tokio-tungstenite) остаётся байт-в-байт прежней. Web-реализация: reqwest-wasm или gloo-net fetch плюс `gloo-net::websocket`.
- tokio в workspace: вместо `features = ["full"]` наборы фич по таргетам. На wasm только `sync` и `macros`.
- Auth на Web: браузер сам носит HttpOnly-cookie (same-origin, в том числе на WS-upgrade). Ручной `Cookie` и Bearer на Web не используются.
- **Регрессия TUI.** Рефактор затрагивает рантайм-путь TUI. Тесты bb-store с paused time (tokio test-util) должны проходить через bb-rt без изменений.

### 3.3 Требования к раздаче Web

- FRB v2 web в многопоточном режиме требует cross-origin isolation: `Cross-Origin-Opener-Policy: same-origin` и `Cross-Origin-Embedder-Policy: require-corp` (Safari не принимает `credentialless`). Нужны также, вероятно, nightly и `-Z build-std` (не подтверждено, проверить в spike).
- Isolation, service worker и Web Push работают только в **secure context**: `localhost` или HTTPS. Через `http://192.168.x.x` или `http://100.x` (Tailscale IP) многопоточный FRB **не заработает в принципе**.
- `require-corp` ломает CDN Flutter (CanvasKit, Roboto с gstatic) и popup-флоу (`window.opener`). Значит `flutter build web --no-web-resources-cdn` и шрифты в бандле. Это стоит делать в любом случае: работает офлайн внутри tailnet.
- Размер: Flutter web ≈2 МБ+ и Rust wasm 2–4 МБ до сжатия. Холодный старт в мобильном браузере заметен.

### 3.4 Rust-ядро или чистый Dart для Web — рекомендация

| | Rust-ядро на wasm | Чистый Dart на Web |
|---|---|---|
| Работа | 2.5–3.5 нед. поверх мобилки | 4–6 нед. порта (DTO через codegen, WS-клиент, инвалидация, merge таймлайна, часть bb-view) |
| Поддержка | одна реализация логики для TUI, мобилки и Web | две реализации тонкой логики (stale cursor, epochs, deferred content), нужны golden-фикстуры в Rust и Dart |
| Эксплуатация | wasm, размер бандла, возможно nightly и headers | проще: нативные fetch, WS, cookies |

**Рекомендация: Rust-ядро везде, на Web в однопоточном режиме FRB (`default_dart_async: false`).**
- Работа ядра — лёгкий JSON-merge, блокировка UI-потока скорее всего незаметна.
- Однопоточный режим снимает COOP/COEP, SharedArrayBuffer, nightly и требование HTTPS. Web работает по Tailscale IP и в LAN.
- Многопоточный режим включается позже флагом сервера, когда есть HTTPS (Tailscale Serve).

**Гейт: wasm-spike на 3–5 дней в начале трека F** (`bb-wire` + `bb-view` + урезанный `bb-store` + WS через `bb-rt`, однопоточный FRB, замер блокировок на реальном треде). Если spike провален (FRB без потоков нестабилен, jank > 16 мс на типичной дельте), запасной путь — Dart-транспорт на Web, а Rust-логика остаётся без tokio. Чистый Dart — последний вариант.

---

## 4. Изменения в плане сервера

### 4.1 Маршруты
Новых top-level маршрутов нет. Набор TUI плюс методы из решения 9 v2 (edit-message, retry, fork, compact, thread-sections, `POST /threads/:id/open`, загрузка и контент вложений) покрывает Flutter v1. Добавляется:
- лимит тела multipart для `POST /projects/:id/attachments` ≈50 МБ (axum по умолчанию 2 МБ) и понятный 413;
- push RPC (§4.4);
- `POST /api/v1/pair` и управление устройствами (§4.3);
- в `system/config` версия API для проверки совместимости клиента;
- **уходит** раздача `apps/app/dist`, ассеты UI плагинов и всё, что было для WebView и mobile-bridge (как в v2).

### 4.2 Раздача Flutter web
- Встроенный SPA (`rust-embed`): реальный файл, иначе `index.html`. Для `/api/*`, `/ws*`, `/health` и `/assets/*` при промахе 404.
- MIME: `.wasm` → `application/wasm`, плюс `.mjs`, `.ttf`/`.otf`. В TS-карте MIME их нет, копировать её как есть нельзя.
- Кэш: `index.html`, `main.dart.js`, `flutter_bootstrap.js`, `flutter_service_worker.js`, `version.json` — `no-cache` + ETag. Хэшированные ассеты — immutable. Precompressed-файлы поддерживаются.
- COOP/COEP под флагом `BB_WEB_ISOLATION` (по умолчанию выключен при однопоточном FRB). Если включён, заголовки ставятся на HTML, JS, worker и wasm.
- Dev: allowlist `BB_CORS_ORIGINS` для `flutter run -d chrome`; разрешить заголовки `x-bb-app-surface` и `authorization`.
- Host-guard: вместо одного `BB_APP_URL` список `BB_ALLOWED_HOSTS`, чтобы проходили MagicDNS и Tailscale Serve. Origin-guard портируется как есть. Нативные клиенты Origin не шлют.
- ≈0.3k Rust, 2–3 дня.

### 4.3 Auth телефона по Tailscale/LAN (новое, ≈1–1.5k Rust, 1–1.5 нед.)
Сегодня в TS клиентской аутентификации **нет**. Non-loopback bind даёт любому в LAN или tailnet выполнение кода через агентов и терминалы.
- Loopback — без auth: TUI и CLI не меняются.
- Non-loopback — токен устройства. `bb pair` (CLI, в TUI отдельной командой) показывает QR `{serverUrl, oneTimeCode}` (TTL ≈5 мин, одноразовый). Телефон вызывает `POST /api/v1/pair {code, deviceLabel, platform}` и получает `{deviceId, token}`. В таблице `devices` хранится только хэш.
- Нативный клиент шлёт `Authorization: Bearer`, в том числе на WS-upgrade. Web получает HttpOnly, SameSite=Strict cookie из того же флоу (браузерный WS не умеет ставить заголовки).
- `bb devices list|revoke`. При отзыве устройства удаляются и его push-подписки.
- `BB_REQUIRE_DEVICE_AUTH=auto` (обязательно при non-loopback bind). Host- и Origin-guard остаются как defence in depth.

### 4.4 Push: UnifiedPush/ntfy вместо Expo (≈1.5k Rust, ≈1 нед., почти net-zero к v2)
- Логика триггеров из `plugins/push-notifications/sender.ts` сохраняется: `interaction.pending`, `thread.idle`, `thread.failed`; коалесинг 2 с; приоритеты; пропуск прочитанных, архивных и невидимых.
- Транспорт **Web Push**: RFC 8030 POST, шифрование RFC 8291 aes128gcm, VAPID (RFC 8292). Крейт `web-push` или `ece` + `p256` + JWT поверх reqwest. Один sender покрывает
  - Android UnifiedPush (endpoint ntfy: ntfy.sh или self-hosted),
  - браузерный PushManager (только HTTPS).
- Payload ≤4 КБ: `{v:1, kind, threadId, projectId, subscriptionId, title, body}`, без абсолютного `serverUrl`. Клиент сопоставляет `subscriptionId` с профилем. Заголовки `TTL`, `Urgency: high` для pending, `Topic: thread-<id>`. На 404/410 подписка удаляется.
- RPC плагина (id `push-notifications` сохраняется):
  - `pushSubscriptions.add {kind:"webpush", endpoint, keys{p256dh,auth}, platform, deviceLabel, distributor?}`, upsert по endpoint;
  - `list` и `remove` без изменений;
  - `push.vapidPublicKey`;
  - `notifications.test`.
- Подписка привязана к `deviceId`. VAPID-ключ генерируется один раз и лежит в `~/.bb`. Настройка `expoPushUrl` заменяется на `vapidSubject`.
- **iOS:** UnifiedPush нет.
  - v1: foreground-тосты.
  - v1.1: (a) фолбэк через ntfy-топик — сервер шлёт plain ntfy JSON в секретный топик, пользователь подписан в приложении ntfy, `X-Click: bb://thread/<id>`; (c) iOS PWA с Web Push (iOS 16.4+, HTTPS, «На экран Домой»).
  - (b) APNs (`a2`) — только когда появится Apple-аккаунт.

### 4.5 Что из v2 меняется ещё
- **Только claude-code.** Codex app-server уходит из волны 4: −6–9k Rust, ≈−1 инж.-мес. Каталог моделей и execution-options — только claude.
- Трек M v2 (восстановление RN `15e87df42^`, mobile-bridge, Expo, Maestro) **отменён**. Вместо него трек F (§7).
- Удаляются `apps/mobile`, `apps/app` и workflow `mobile-*-eas.yml`, `mobile-*e2e.yml`, `deploy-web.yml`, мобильные части `publish-bb-app.yml`. Когда — см. решение 11.

---

## 5. Можно ли начать Flutter против текущего TS-сервера

**Да, сразу.** Все маршруты тредов, таймлайна, композера, approvals и вложений уже есть с тем же JSON, а `bb-wire` их моделирует. `410 server_moved` и `x-bb-app-surface` тоже есть.

Нужно:
1. **Запуск TS:** `BB_SERVER_BIND_HOST=<Tailscale IP>` или Tailscale Serve + `BB_APP_URL` (сейчас Host-guard знает только одно имя). Нативный Android не шлёт Origin, поэтому проверяется только Host.
2. **Auth на TS нет.** Работать только внутри tailnet. Pairing реализуется в Rust (волна 2), до этого клиент работает с `Auth::None`. Профиль клиента должен поддерживать оба режима.
3. **Web dev:** `flutter run -d chrome --web-port=$BB_DEV_APP_PORT` (этот origin TS уже разрешает). TS не раздаёт Flutter web: путь `apps/app/dist` захардкожен, MIME `.wasm` нет. Для разработки это и не нужно.
4. **Push** — единственное, что требует серверной работы:
   - либо маленький TS-плагин `plugins/push-unifiedpush` (npm `web-push`, те же `bb.events.on`, 2–4 дня). Заодно он станет референсом контракта для Rust;
   - либо push во Flutter откладывается до волны 6 Rust-сервера.
   - Рекомендация: TS-плагин, если Android-клиент станет повседневным раньше M3 сервера.

Порядок: F-M1 (read-only Android против TS) не зависит от Rust-сервера. Переход на Rust-сервер — после его M2, по тем же путям `bb-wire`.

---

## 6. Тулинг, CI, дистрибуция

### Раскладка
- `apps/bb_flutter/` — Flutter-приложение (`lib/`, `android/`, `ios/`, `web/`). Без `package.json`, вне pnpm и turbo.
- `apps/bb_flutter/rust/` — крейт `bb_core` (cdylib/staticlib/rlib), член workspace `apps/tui`: общий `Cargo.lock` и общий target. Собственная секция `[lints]`.
- Сгенерированный FRB-код **коммитится**, CI сверяет его через `codegen generate` + `git diff --exit-code`. Локальное правило «generated не коммитить» относится к TS-пакетам. Для FRB это осознанное исключение, его нужно согласовать (решение 13).
- Сборка Rust из Flutter — cargokit (`flutter_rust_bridge_codegen integrate`), `CARGO_TARGET_DIR` указывает на общий target.

### Локально доустановить
`cargo-ndk`, `flutter_rust_bridge_codegen` v2, Android cmdline-tools (`sdkmanager`), при необходимости таргет `x86_64-linux-android` для эмулятора, `wasm32-unknown-unknown` (и wasm-pack/nightly только для многопоточного web). Закрепить NDK 27 или 28 в `ndkVersion`.

### CI
- **`flutter-ci.yml`** на self-hosted `[linux, bb-tui]`. Paths: `apps/bb_flutter/**` и четыре общих крейта плюс `bb-app-core`/`bb-rt`. Шаги: pub get, проверка codegen, `dart format`, `flutter analyze`, `flutter test`, `cargo clippy -p bb_core`, `flutter build apk --debug --target-platform android-arm64`, `flutter build web --no-web-resources-cdn`. В `tui-ci.yml` добавить новые пути.
- **iOS** на `macos-15` (GitHub-hosted) или Blacksmith macOS: `flutter build ios --no-codesign`. Запуск по `workflow_dispatch`, тегам и nightly. Холодная сборка 15–25 мин. Доказывает только компиляцию.
- **Release** `flutter-release.yml` на тег `app-v*`: подписанный arm64 APK + sha256 в GitHub Release, web-бандл как артефакт (он же встраивается в бинарник сервера), unsigned xcarchive.
- **Диск** (/home занят на 86%): лимит кэша как в `tui-ci.yml`, `CARGO_INCREMENTAL=0`, debug=0, в CI только arm64-v8a, `org.gradle.daemon=false`, контроль размера `~/.gradle/caches`, `rm -rf apps/bb_flutter/build` после релиза.

### Дистрибуция
- **Android:** `apkd send` (скилл apk-send) с первого билда. **Один стабильный ключ подписи с первого дня**, в том числе для dev-сборок, и монотонный versionCode (`git rev-list --count HEAD` или `run_number`). Иначе apkd не обновит тихо, а переустановка сотрёт данные. Дальше GitHub Releases (+Obtainium). Play Store опционален ($25, AAB, Play App Signing).
- **iOS:** без Apple Developer Program ($99/год) на устройство не поставить (AltStore/Sideloadly требуют Mac или Windows). С аккаунтом: App ID, ключ App Store Connect API, подпись, TestFlight internal, APNs-ключ .p8. 1–2 дня тулинга.
- **Web:** встроен в бинарник `bb` и открывается на том же origin, что `/api`. Для push и PWA нужен HTTPS (Tailscale Serve).
- **Deep links:** в v1 только схема `bb://`. App Links и Universal Links требуют `assetlinks.json` и `apple-app-site-association` на домене под нашим контролем. После жёсткого форка `*.getbb.app` не наш (решение 7).

### Что нужно от пользователя
- Android keystore: сгенерировать, хранить вне репо, сделать бэкап; секреты CI `ANDROID_KEYSTORE_B64`/`…PASSWORD`/`…ALIAS`.
- ntfy: ntfy.sh или self-hosted (решение 3), приложение ntfy на телефоне как дистрибьютор.
- Apple Developer аккаунт — когда понадобится настоящий iOS.
- Tailscale Serve (HTTPS-имя) — для Web Push и PWA.
- Новый application id (решение 5).

**Тулинг итого:** Android + CI + apkd 4–6 дней, unsigned iOS 2–3 дня, web-сборка и раздача 3–5 дней. С аккаунтом Apple +1–2 дня. Всего ≈10–15 дней, учтено в треке F.

---

## 7. Волны и объём

### Сервер (волны v2 с правками)

| # | Волна | Изменения относительно v2 | Rust, строк | Инж.-мес. |
|---|---|---|---|---|
| 0 | Фундамент | без изменений; `bb-wire` общий, версия API в `system/config` | 4–6k | 1 |
| 1 | Данные | + таблица `devices` | 14–20k | 2–2.5 |
| 2 | HTTP + realtime | + device pairing/auth, `BB_ALLOWED_HOSTS`, статика Flutter web (MIME, кэш, флаг isolation), dev CORS, лимит upload | 7.5–10.5k | 1.5–2 |
| 3 | Хостовое ядро | без изменений | 14–18k | 2–2.5 |
| 4 | Agent runtime | **только claude-code** (codex убран) | 10–13k | 1.5–2.5 |
| 5 | Threads | без изменений | 22–30k | 3.5–4.5 |
| 6 | Встроенные плагины | push → Web Push/VAPID + ntfy-фолбэк, новые RPC | 10.5–12.5k | 1.5–2 |
| 7 | CLI + упаковка + cutover | + `bb pair`/`bb devices`, встраивание web-бандла, удаление `apps/app`/`apps/mobile` | 6–9k | 1–1.5 |
| | **Сервер итого** | | **≈88–119k** | **≈14.5–18.5** |

### Клиент: трек F (параллельно с сервером, против TS-сервера)

| # | Этап | Содержание | Объём | Инж.-нед. | Веха |
|---|---|---|---|---|---|
| F0 | Скаффолд и тулинг | `apps/bb_flutter`, `bb_core`, cargokit, Android-сборка, apkd, flutter-ci, iOS unsigned job; мобильный гейтинг bb-client (пути, webpki, keyring off), `Auth::Bearer` | 1–1.5k Rust | 2–3 | APK ставится и ходит в `/health` |
| F1 | wasm-spike (гейт) | однопоточный FRB, bb-wire/bb-view/store-lite в браузере, замер | прототип | 1 | решение по Web (§3.4) |
| F2 | `bb-app-core` | вынос 6–8k UI-free логики из bb-tui, TUI переводится на новый крейт | перенос 6–8k | 2–3 | TUI без регрессий |
| F3 | Фундамент + экраны v1 | §2, пп. 0–10 | 15–17k Dart, 2–3k Rust | 18–24 | **F-M1:** read-only Android против TS (сайдбар + таймлайн); **F-M2:** полный чат + approvals + новый тред |
| F4 | Web на Rust-ядре | `bb-rt`, `MaybeSend`, wasm-транспорты, cookie-auth, web-сборка в CI | 2–3k Rust | 2.5–3.5 | **F-M3:** тот же клиент в браузере |
| F5 | Push Android | TS-плагин `push-unifiedpush` (опционально), клиент UnifiedPush | 0.3k TS | 0.5–1 | push на телефоне |
| F6 | Переход на Rust-сервер | после серверной M2: pairing, Bearer, Web Push через Rust | — | 1 | **F-M4:** Flutter против `bb` |
| | **v1 итого** | | ≈15–17k Dart, ≈5–7k нового Rust (+6–8k перенесённого) | **≈27–36 (≈6.5–8.5 инж.-мес.)** | |
| F7 | v1.1 | §2 v1.1 | ≈5k Dart | 7–9 | |

Пп. F0, F2 и F3 частично пересекаются по фундаменту FRB. При одном инженере на клиенте реалистично ≈6–7.5 инж.-мес. до F-M3.

### Сравнение

| | v2 | v3 |
|---|---|---|
| Rust (сервер) | ≈92–126k | **≈88–119k** (−codex, +auth/push/static) |
| Rust (клиентское ядро, новое) | — (TUI уже есть) | **≈5–7k** + перенос 6–8k из bb-tui |
| Клиент | 25–35k TS (восстановление RN) | **≈15–17k Dart** v1 (+5k v1.1) |
| Инж.-мес. сервер | 15–19 | **≈14.5–18.5** |
| Инж.-мес. мобилка | 1.5–3 | **≈6–8.5** (Android + iOS-компиляция + Web) |
| **Всего** | **≈17–22** | **≈20.5–27** |
| Платформы клиента | Android, iOS (RN) | Android, iOS (только CI до аккаунта Apple), Web |
| Поверхностей контракта | `bb-wire` + TS-клиенты | один `bb-wire` для всех клиентов |

**Почему дороже, чем v2.** v2 восстанавливала готовый RN-код (1.5–3 мес.). v3 пишет клиент заново (+3–4 мес.) и добавляет Web (+0.6–0.8 мес.). Частично это компенсируется отказом от codex (−1 мес.). Взамен:
- одна реализация клиентской логики на трёх платформах и в TUI;
- никакого TS и JS в продукте;
- web-клиент без `apps/app`.

**Кратчайший путь к пользе:** F0 → F3 до F-M2 (≈5–6 инж.-мес.) против TS-сервера, независимо от серверных волн. Сервер, как и в v2: M2 на волнах 0–5, ≈11–14 инж.-мес. (меньше, чем в v2, за счёт claude-only).

### Главные риски v3
1. **wasm и FRB на Web:** однопоточный режим, размер бандла, Safari. Митигация — гейт F1 и запасной Dart-транспорт.
2. **Рефактор bb-client/bb-store** (`bb-rt`, `MaybeSend`, транспорты) задевает TUI. Нативные реализации остаются байт-в-байт, тесты store идут на paused time.
3. **Вынос логики из bb-tui** конфликтует с параллельной работой над TUI. Делать одним заходом в F2.
4. **iOS вслепую:** только компиляция в CI, UX-баги всплывут поздно. Push на iOS ограничен фолбэками до появления аккаунта Apple.
5. **Производительность таймлайна** на слабых Android: коалесинг в Rust, стабильные ключи, ленивый контент.
6. **Lifecycle StreamSink** при pause/resume и hot restart может утекать tokio-задачами. Нужны явные `dispose` и pause/resume API в bb-store.
7. **TLS-корни на Android:** webpki-roots обязателен с F0.
8. **Безопасность:** до волны 2 нет auth, работа только в tailnet.
9. Риски сервера из v2 остаются: дрейф control-протокола claude-code, точность проекции таймлайна, legacy-хуки миграций.

---

## 8. Решения от пользователя

1. **Web с первого дня на Rust-ядре** в однопоточном FRB, с гейтом F1 (3–5 дней). Запасные пути — Dart-транспорт, затем чистый Dart. **Рекомендация: да.** Альтернатива — Web после Android/iOS (экономит ≈3 нед. в начале).
2. **Многопоточный FRB и COOP/COEP** только при HTTPS (Tailscale Serve) и под флагом сервера. **Рекомендация: да.** По умолчанию isolation выключен.
3. **ntfy-сервер:** публичный ntfy.sh (просто; payload зашифрован Web Push) или self-hosted ntfy в tailnet (приватно, но ещё один сервис). **Рекомендация:** ntfy.sh для v1, self-hosted — опция в настройках.
4. **Apple Developer аккаунт ($99/год):** когда покупать. Без него iOS = только компиляция в CI, push на iOS — фолбэки (ntfy-топик, PWA). **Рекомендация:** отложить до F-M2. iOS-job держать зелёным с F0.
5. **Application id:** новый (например `app.bb.client`) или прежний `app.getbb.mobile`. Прежний id с новой подписью конфликтует с установленным RN-приложением, а удаление стирает данные. **Рекомендация:** новый id.
6. **Android keystore:** сгенерировать один ключ сейчас и использовать для dev и release. Распространение: apkd + GitHub Releases, без Play Store. **Рекомендация: да.**
7. **Deep links:** в v1 только `bb://`. App Links и Universal Links — когда будет свой домен (`getbb.app` после форка не наш). **Рекомендация: да.**
8. **Device pairing обязателен при non-loopback bind** (`BB_REQUIRE_DEVICE_AUTH=auto`): Bearer для нативных клиентов, HttpOnly-cookie для Web, `bb pair`/`bb devices`. **Рекомендация: да.**
9. **Вынос UI-free логики из bb-tui в `bb-app-core`** (рефактор TUI, 2–3 нед.). **Рекомендация: да**, одним заходом до экранов v1.
10. **TS-плагин `push-unifiedpush`** для раннего push против TS-сервера. **Рекомендация:** делать, если Android-клиент станет повседневным раньше серверной M3. Иначе ждать волну 6.
11. **Когда удалять `apps/mobile` и `apps/app`.** **Рекомендация:** заморозить сейчас (не развивать, исключить из CI), удалить при cutover (волна 7). До этого TS-сервер и RN-оболочка остаются запасным путём.
12. **Охват v1 клиента:** 10 поверхностей из §2. Diff, file preview, поиск и планшетный layout — в v1.1, терминалы и automations — позже. **Рекомендация: да.**
13. **FRB-код коммитить** (исключение из правила про generated-модули), чтобы CI и сборка не требовали codegen. **Рекомендация: да**, со сверкой в CI.
14. Решения v2 остаются в силе: 2 (нет публичного plugin API), 4 (нет JS-рантайма), 5 (один процесс), 6 (Tailscale вместо connect в v1), 7 (жёсткий форк, чтение `bb.db`), 8 (нативный `bb` CLI), 10 (linux + macOS), 11 (без голоса, без bb-ai). Решение 1 заменено на Flutter. Решение 3 сужено до claude-code. Решение 9 остаётся (маршруты нужны Flutter).
