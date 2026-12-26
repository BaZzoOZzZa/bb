# Push во Flutter-клиенте: Web Push, UnifiedPush и ntfy

| | |
|---|---|
| **Рубрика** | `flutter-klient` |
| **Обновлена** | 10 октября 2026 |
| **Источники** | [20261010-server-rs-plan-v3.md](../raw/20261010-server-rs-plan-v3.md), [20261010-server-rs-plan-v2.md](../raw/20261010-server-rs-plan-v2.md), [20261010-resheniya-polzovatelya.md](../raw/20261010-resheniya-polzovatelya.md) |

## Суть

Push переходит с Expo на стандартный Web Push (RFC 8030/8291, VAPID RFC 8292),
который отправляет Rust-сервер; один отправитель покрывает Android через
UnifiedPush с дистрибьютором ntfy и браузерный PushManager. На iOS UnifiedPush
нет: в v1 только foreground-тосты, в v1.1 — фолбэк через ntfy-топик и iOS PWA,
APNs — только с Apple-аккаунтом. Против текущего TS-сервера push требует
отдельного TS-плагина или ждёт волну 6 Rust-сервера.

## Что говорят источники

### Решение пользователя

Push → «UnifiedPush/ntfy»
([20261010-resheniya-polzovatelya.md](../raw/20261010-resheniya-polzovatelya.md),
10 октября 2026).

### Серверная сторона (план v3, §4.4)

По [20261010-server-rs-plan-v3.md](../raw/20261010-server-rs-plan-v3.md),
≈1.5k Rust, ≈1 нед., почти net-zero к v2:
- логика триггеров из `plugins/push-notifications/sender.ts` сохраняется:
  `interaction.pending`, `thread.idle`, `thread.failed`; коалесинг 2 с;
  приоритеты; пропуск прочитанных, архивных и невидимых;
- транспорт Web Push: RFC 8030 POST, шифрование RFC 8291 aes128gcm, VAPID
  (RFC 8292); крейт `web-push` или `ece` + `p256` + JWT поверх reqwest; один
  sender для Android UnifiedPush (endpoint ntfy: ntfy.sh или self-hosted) и
  браузерного PushManager (только HTTPS);
- payload ≤4 КБ: `{v:1, kind, threadId, projectId, subscriptionId, title, body}`
  без абсолютного `serverUrl`, клиент сопоставляет `subscriptionId` с профилем;
  заголовки `TTL`, `Urgency: high` для pending, `Topic: thread-<id>`; на 404/410
  подписка удаляется;
- RPC плагина с прежним id `push-notifications`:
  `pushSubscriptions.add {kind:"webpush", endpoint, keys{p256dh,auth}, platform, deviceLabel, distributor?}`
  (upsert по endpoint), `list` и `remove` без изменений, `push.vapidPublicKey`,
  `notifications.test`;
- подписка привязана к `deviceId`; при отзыве устройства (`bb devices revoke`,
  §4.3) удаляются и его push-подписки; VAPID-ключ генерируется один раз и лежит
  в `~/.bb`; настройка `expoPushUrl` заменяется на `vapidSubject`.

Push входит в волну 6 Rust-сервера («push → Web Push/VAPID + ntfy-фолбэк, новые
RPC», §7) — см. [[port-servera-volny-i-ocenki]].

### Клиентская сторона (план v3, §2, §7)

- v1, поверхность 7 (0.8k Dart, 1.5 нед.): Android — UnifiedPush через плагин
  `unifiedpush` и дистрибьютор ntfy; тап открывает тред; badge;
  foreground-тосты из realtime. iOS и Web в v1 — только foreground.
- v1.1: Web Push в браузере (service worker) и iOS-фолбэк — 1.5 нед.
- Трек F5 «Push Android»: опциональный TS-плагин `push-unifiedpush` (0.3k TS) и
  клиент UnifiedPush, 0.5–1 нед.
- Настройки устройства показывают статус дистрибьютора и тест уведомления.

### iOS (план v3, §4.4, §6)

- UnifiedPush на iOS нет.
- v1: foreground-тосты.
- v1.1: (a) фолбэк через ntfy-топик — сервер шлёт plain ntfy JSON в секретный
  топик, пользователь подписан в приложении ntfy, `X-Click: bb://thread/<id>`;
  (c) iOS PWA с Web Push (iOS 16.4+, HTTPS, «На экран Домой»).
- (b) APNs через крейт `a2` — только когда появится Apple-аккаунт (нужен APNs-ключ
  .p8, §6).

### Web (план v3, §3.3, §6)

Service worker и Web Push работают только в secure context — `localhost` или
HTTPS; для push и PWA нужен HTTPS через Tailscale Serve. Это не зависит от
выбора однопоточного FRB ([[flutter-rust-yadro-frb]]).

### Push против TS-сервера (план v3, §5)

Push — единственное, что требует серверной работы, если Flutter работает против
TS-сервера: либо маленький TS-плагин `plugins/push-unifiedpush` (npm `web-push`,
те же `bb.events.on`, 2–4 дня), который заодно станет референсом контракта для
Rust; либо push откладывается до волны 6 Rust-сервера. Рекомендация — TS-плагин,
если Android-клиент станет повседневным раньше M3 сервера.

### Что нужно от пользователя (план v3, §6)

ntfy.sh или self-hosted (решение 3), приложение ntfy на телефоне как
дистрибьютор; Tailscale Serve (HTTPS-имя) для Web Push и PWA; Apple Developer
аккаунт — когда понадобится настоящий iOS.

## Что из этого следует

- Вывод из v3 §4.4 и §4.3: push завязан на device pairing — подписка принадлежит
  `deviceId`, поэтому push в Rust-сервере идёт после волны 2 (pairing) —
  [[port-servera-ohvat]].
- Вывод из v3 §4.4 и §6: полноценный push на iOS упирается в покупку Apple
  Developer — то же решение 4, что и установка на устройство
  ([[flutter-tuling-i-dostavka]]).
- Payload зашифрован Web Push (v3, решение 3), поэтому публичный ntfy.sh видит
  только метаданные доставки — довод источника за ntfy.sh в v1.

## Расхождения

**Расхождение: Expo push против Web Push/UnifiedPush.** План v2
([20261010-server-rs-plan-v2.md](../raw/20261010-server-rs-plan-v2.md), 10 октября
2026, §3) переносил плагин `push-notifications` на Rust с отправкой Expo push
через reqwest (1.3k TS → 1.2k Rust) для RN-мобилки, с трёхметодным RPC
`pushSubscriptions.add|list|remove`. План v3
([20261010-server-rs-plan-v3.md](../raw/20261010-server-rs-plan-v3.md), 10 октября
2026, §4.4) после решения пользователя «UnifiedPush/ntfy» меняет транспорт на Web
Push/VAPID, расширяет RPC (`push.vapidPublicKey`, `notifications.test`, поля
`keys`, `distributor`) и заменяет `expoPushUrl` на `vapidSubject`; трек M с Expo
отменён (§4.5). Логика триггеров при этом сохранена из `sender.ts` в обоих
планах.

## Открытое

Решения раздела 8 плана v3; на 10 октября 2026 пользователь их не дал
([20261010-resheniya-polzovatelya.md](../raw/20261010-resheniya-polzovatelya.md)):

- **Решение 3, ntfy-сервер:** публичный ntfy.sh (просто; payload зашифрован Web
  Push) или self-hosted ntfy в tailnet (приватно, но ещё один сервис).
  Рекомендация: ntfy.sh для v1, self-hosted — опция в настройках.
- **Решение 10, TS-плагин `push-unifiedpush`** для раннего push против
  TS-сервера. Рекомендация: делать, если Android-клиент станет повседневным
  раньше серверной M3, иначе ждать волну 6.
- **Решение 4, Apple Developer** — от него зависит APNs. Рекомендация: отложить
  до F-M2.
- Какой вариант iOS-фолбэка в v1.1 выбрать — (a) ntfy-топик, (c) PWA или оба —
  источник перечисляет оба без выбора.
