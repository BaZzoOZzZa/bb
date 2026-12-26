# Flutter-клиент: тулинг, CI, подпись и доставка

| | |
|---|---|
| **Рубрика** | `flutter-klient` |
| **Обновлена** | 10 октября 2026 |
| **Источники** | [20261010-server-rs-plan-v3.md](../raw/20261010-server-rs-plan-v3.md), [20261010-server-rs-plan-v2.md](../raw/20261010-server-rs-plan-v2.md), [20261010-resheniya-polzovatelya.md](../raw/20261010-resheniya-polzovatelya.md) |

## Суть

Flutter-приложение живёт в `apps/bb_flutter` вне pnpm и turbo, его Rust-фасад
`bb_core` — член cargo workspace `apps/tui`. CI идёт на том же self-hosted
runner, что и TUI; iOS собирается только на GitHub-hosted macOS без подписи,
потому что Mac нет, и это доказывает лишь компиляцию. Android доставляется на
телефон через `apkd send` с первого билда, для чего с первого дня нужен один
стабильный ключ подписи и монотонный versionCode. Тулинг оценён в ≈10–15 дней.

## Что говорят источники

### Исходные условия

План v3 ([20261010-server-rs-plan-v3.md](../raw/20261010-server-rs-plan-v3.md),
шапка): «Mac нет. iOS собирается только на GitHub-hosted macOS без подписи.
Flutter SDK и Android SDK установлены локально.»

### Раскладка (план v3, §6)

- `apps/bb_flutter/` — `lib/`, `android/`, `ios/`, `web/`; без `package.json`,
  вне pnpm и turbo.
- `apps/bb_flutter/rust/` — крейт `bb_core` (cdylib/staticlib/rlib), член
  workspace `apps/tui`: общий `Cargo.lock` и общий target, своя секция
  `[lints]`.
- Сгенерированный FRB-код коммитится; CI сверяет его через `codegen generate` +
  `git diff --exit-code`. Источник прямо называет это осознанным исключением из
  правила «generated не коммитить», которое относится к TS-пакетам, и выносит на
  согласование (решение 13).
- Сборка Rust из Flutter — cargokit (`flutter_rust_bridge_codegen integrate`),
  `CARGO_TARGET_DIR` на общий target.

### Что доустановить локально (план v3, §6)

`cargo-ndk`, `flutter_rust_bridge_codegen` v2, Android cmdline-tools
(`sdkmanager`), при необходимости таргет `x86_64-linux-android` для эмулятора,
`wasm32-unknown-unknown` (wasm-pack/nightly — только для многопоточного web).
NDK закрепить на 27 или 28 в `ndkVersion`.

### CI (план v3, §6)

- `flutter-ci.yml` на self-hosted `[linux, bb-tui]`; paths — `apps/bb_flutter/**`,
  четыре общих крейта, `bb-app-core`, `bb-rt`. Шаги: pub get, проверка codegen,
  `dart format`, `flutter analyze`, `flutter test`, `cargo clippy -p bb_core`,
  `flutter build apk --debug --target-platform android-arm64`,
  `flutter build web --no-web-resources-cdn`. В `tui-ci.yml` добавить новые
  пути. Устройство существующего CI и runner — на [[ci-i-runner]] и в
  `.github/workflows/tui-*.yml`.
- iOS на `macos-15` (GitHub-hosted) или Blacksmith macOS:
  `flutter build ios --no-codesign`, по `workflow_dispatch`, тегам и nightly;
  холодная сборка 15–25 мин; доказывает только компиляцию.
- Release `flutter-release.yml` на тег `app-v*`: подписанный arm64 APK + sha256
  в GitHub Release, web-бандл как артефакт (он же встраивается в бинарник
  сервера), unsigned xcarchive. Как устроены релизы TUI — [[relizy-tui]].
- Диск: источник фиксирует, что /home занят на 86%; меры — лимит кэша как в
  `tui-ci.yml`, `CARGO_INCREMENTAL=0`, debug=0, в CI только arm64-v8a,
  `org.gradle.daemon=false`, контроль `~/.gradle/caches`,
  `rm -rf apps/bb_flutter/build` после релиза. Общая тема — [[disk-i-kesh-sborok]].

### Дистрибуция (план v3, §6)

- **Android:** `apkd send` (скилл apk-send) с первого билда. Один стабильный ключ
  подписи с первого дня, в том числе для dev-сборок, и монотонный versionCode
  (`git rev-list --count HEAD` или `run_number`) — иначе apkd не обновит тихо, а
  переустановка сотрёт данные. Дальше GitHub Releases (+Obtainium). Play Store
  опционален ($25, AAB, Play App Signing).
- **iOS:** без Apple Developer Program ($99/год) на устройство не поставить —
  AltStore/Sideloadly требуют Mac или Windows. С аккаунтом: App ID, ключ App
  Store Connect API, подпись, TestFlight internal, APNs-ключ .p8; 1–2 дня
  тулинга.
- **Web:** встроен в бинарник `bb`, открывается на том же origin, что `/api`;
  для push и PWA нужен HTTPS (Tailscale Serve). Требования к раздаче
  (`rust-embed`, MIME `.wasm`, кэш, флаг `BB_WEB_ISOLATION`) — §4.2, см.
  [[port-servera-ohvat]].
- **Deep links:** в v1 только схема `bb://`; App Links и Universal Links требуют
  `assetlinks.json` и `apple-app-site-association` на своём домене, а
  `*.getbb.app` после жёсткого форка не наш (решение 7 v2).

### Что нужно от пользователя (план v3, §6)

Android keystore — сгенерировать, хранить вне репо, сделать бэкап; секреты CI
`ANDROID_KEYSTORE_B64`/`…PASSWORD`/`…ALIAS`. ntfy (см.
[[flutter-push-unifiedpush]]). Apple Developer — когда понадобится настоящий
iOS. Tailscale Serve для Web Push и PWA. Новый application id (решение 5).

### Оценка (план v3, §6–7)

Android + CI + apkd — 4–6 дней, unsigned iOS — 2–3 дня, web-сборка и раздача —
3–5 дней, с аккаунтом Apple +1–2 дня; всего ≈10–15 дней, учтено в треке F. Этап
F0 «Скаффолд и тулинг» — 2–3 инж.-нед., веха «APK ставится и ходит в `/health`».

### Риск (план v3, §7)

iOS вслепую: только компиляция в CI, UX-баги всплывут поздно; push на iOS
ограничен фолбэками до появления аккаунта Apple.

## Что из этого следует

- Вывод из v3 §6 и решения 5: application id и ключ подписи надо выбрать до
  первой установки через apkd — смена ключа или id потом означает
  переустановку с потерей данных или конфликт с установленным RN-приложением
  `app.getbb.mobile`.
- Вывод из v3 §6: Flutter CI садится на тот же runner и тот же общий cargo
  target, что TUI, и усиливает давление на диск — связь с [[ci-i-runner]] и
  [[disk-i-kesh-sborok]].
- Решение коммитить FRB-код противоречит правилу репозитория о generated-модулях
  (оно за границей вики, в `AGENTS.md`); v3 сам называет это исключением и
  выносит на решение 13.

## Расхождения

**Расхождение: RN/EAS/Maestro против Flutter-тулинга.** План v2
([20261010-server-rs-plan-v2.md](../raw/20261010-server-rs-plan-v2.md), 10 октября
2026, §6, трек M) предполагал восстановленную RN-мобилку с Maestro e2e и
сохранял существующий мобильный тулинг. План v3
([20261010-server-rs-plan-v3.md](../raw/20261010-server-rs-plan-v3.md), 10 октября
2026, §4.5) отменяет трек M (восстановление RN, mobile-bridge, Expo, Maestro) и
удаляет workflow `mobile-*-eas.yml`, `mobile-*e2e.yml`, `deploy-web.yml` и
мобильные части `publish-bb-app.yml`; вместо них — `flutter-ci.yml`,
`flutter-release.yml`, cargokit и apkd. Когда именно удалять — открыто
(решение 11), см. [[flutter-klient-obzor]].

## Открытое

Решения раздела 8 плана v3; на 10 октября 2026 пользователь их не дал
([20261010-resheniya-polzovatelya.md](../raw/20261010-resheniya-polzovatelya.md)):

- **Решение 4, Apple Developer ($99/год):** когда покупать. Без него iOS —
  только компиляция в CI, push на iOS — фолбэки. Рекомендация: отложить до F-M2,
  iOS-job держать зелёным с F0.
- **Решение 5, application id:** новый (например `app.bb.client`) или прежний
  `app.getbb.mobile`. Рекомендация: новый.
- **Решение 6, Android keystore:** один ключ сейчас для dev и release;
  распространение apkd + GitHub Releases без Play Store. Рекомендация: да.
- **Решение 7, deep links:** только `bb://` до своего домена. Рекомендация: да.
- **Решение 13, коммит FRB-кода** со сверкой в CI. Рекомендация: да.
- Выбор между `macos-15` и Blacksmith macOS для iOS-job — источник называет оба
  без выбора.
