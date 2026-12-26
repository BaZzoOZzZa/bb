# CI и self-hosted runner

| | |
|---|---|
| **Рубрика** | `infrastruktura` |
| **Обновлена** | 10 октября 2026 |
| **Источники** | [20261010-infrastruktura-zhurnal.md](../raw/20261010-infrastruktura-zhurnal.md), [20261010-resheniya-polzovatelya.md](../raw/20261010-resheniya-polzovatelya.md), [20261009-tui-plan.md](../raw/20261009-tui-plan.md), [20261009-tui-volna-1-otchety.md](../raw/20261009-tui-volna-1-otchety.md), [20261010-server-rs-plan-v1.md](../raw/20261010-server-rs-plan-v1.md), [20261010-server-rs-plan-v3.md](../raw/20261010-server-rs-plan-v3.md) |

## Суть

CI форка идёт на одном self-hosted runner `homepc-bb-tui` на машине пользователя
тремя workflow: проверка TUI (fmt, clippy, test), релиз по тегу `tui-v*` и
ежедневный синк с upstream. Чужие workflow upstream в форке отключены через API,
файлы оставлены. Сами workflow лежат в репозитории и здесь не пересказываются:
[tui-ci.yml](../../.github/workflows/tui-ci.yml),
[tui-release.yml](../../.github/workflows/tui-release.yml),
[tui-upstream-sync.yml](../../.github/workflows/tui-upstream-sync.yml).

## Что говорят источники

**Решение пользователя** (10 октября 2026): «давай настроим ci и сделаем
локального агента»; локальный агент → «Self-hosted runner»; чужие workflow
upstream → «Отключить»; что делает CI → «fmt + clippy + test», «Релизные
бинарники», «Синк с upstream»
([решения пользователя](../raw/20261010-resheniya-polzovatelya.md)).

**Runner** ([журнал](../raw/20261010-infrastruktura-zhurnal.md)):
`homepc-bb-tui`, actions/runner 2.338.0, каталог `~/actions-runner/bb-tui`,
labels `self-hosted, Linux, X64, bb-tui`, user-сервис systemd
`gh-runner-bb-tui` с включённым linger.

**Три workflow** ([журнал](../raw/20261010-infrastruktura-zhurnal.md)):

- `tui-ci.yml` — fmt, clippy (с features и без), test на push/PR, меняющий
  `apps/tui/**`. Первый прогон 2 мин 20 с, зелёный.
- `tui-release.yml` — по тегу `tui-v*`; что он собирает и выкладывает — на
  странице [[relizy-tui]].
- `tui-upstream-sync.yml` — ежедневно в 04:17 UTC и вручную: отключает чужие
  workflow, делает `merge-upstream` для `main` форка, пробное слияние `main` в
  `tui-rs` и тесты; сам `tui-rs` не меняет. Первый прогон: `main` подтянул 51
  коммит, слияние чистое, тесты зелёные.

**Ошибки и правки первого запуска**
([журнал](../raw/20261010-infrastruktura-zhurnal.md)): контекст `runner.temp`
нельзя использовать в `env` уровня job («workflow file issue»), заменён на
`github.workspace`. Чужие workflow upstream отключены вызовом
`actions/workflows/<id>/disable`; Version Lockstep успел стартовать и был
отменён. Политика одобрения PR из форков сменена с `first_time_contributors` на
`all_external_contributors`. Ветка по умолчанию стала `tui-rs`, потому что иначе
cron синка не срабатывает ([[fork-i-vetki]]). Первая попытка сменить политику и
ветку по умолчанию была заблокирована классификатором auto mode и выполнена
после явного «Делай» пользователя (см. [[pesochnica-agenta]]).

**Кэш сборки и диск.** Workflow держат target вне репозитория
(`~/actions-runner/bb-tui/_work/tui-target`); после переполнения диска им
выключены инкрементальная сборка и debug-информация, у общего кэша ci и sync
появился лимит 8 ГиБ, а release-target удаляется после релиза
([журнал](../raw/20261010-infrastruktura-zhurnal.md)). Подробности и цифры — на
странице [[disk-i-kesh-sborok]].

**Что хотел план TUI.** Эпик E0 плана предполагал, что TUI станет пакетом
`@bb/tui` в turbo, а CI-job с `cargo fmt/clippy/test` будет зелёным
([tui-plan](../raw/20261009-tui-plan.md)). После волны 1 ревью отметило, что
`@bb/tui` запускает cargo через turbo, CI upstream выбирает пакеты по изменениям
и потребует Rust 1.88+ на своих runner, а отдельный CI-job fmt/clippy/test так и
не сделан, потому что лежит вне `apps/tui`
([волна 1](../raw/20261009-tui-volna-1-otchety.md)).

**Планы на расширение CI.** План v1 переноса сервера в задаче 0.1 ставил CI
сервера на self-hosted runner «как `tui-ci.yml`» и предлагал на будущее
отдельный диск или машину под runner
([server-rs v1](../raw/20261010-server-rs-plan-v1.md)). План v3 добавляет
`flutter-ci.yml` на тот же self-hosted runner `[linux, bb-tui]`, iOS-сборку на
GitHub-hosted `macos-15` или Blacksmith macOS, `flutter-release.yml` по тегу
`app-v*` и новые пути в `tui-ci.yml`
([server-rs v3](../raw/20261010-server-rs-plan-v3.md)); подробнее —
[[flutter-tuling-i-dostavka]].

## Что из этого следует

- Вывод: весь CI форка зависит от одной домашней машины и её диска; переполнение
  `/home` уже случилось ([[disk-i-kesh-sborok]]), а планы v1 и v3 добавляют на
  тот же runner сборку сервера и Flutter.
- Вывод: дублирования с CI upstream нет — upstream-workflow в форке отключены, а
  синк каждый день отключает их снова (журнал говорит, что синк «отключает чужие
  workflow»), так что подтянутые из upstream новые workflow не запускаются.
- Синк проверяет совместимость `tui-rs` с upstream, но не сливает её; что делать
  при красном пробном слиянии, источники не говорят.

## Расхождения

**Где живёт CI TUI.** План TUI (9 октября 2026) видел CI как job внутри
turbo-конвейера монорепо с `@bb/tui`
([tui-plan](../raw/20261009-tui-plan.md)); ревью волны 1 (9 октября 2026)
зафиксировало, что такой job не сделан
([волна 1](../raw/20261009-tui-volna-1-otchety.md)). Журнал инфраструктуры
(10 октября 2026) описывает итог иначе: отдельный workflow `tui-ci.yml` на
self-hosted runner, вызывающий cargo напрямую, а CI upstream в форке отключён
([журнал](../raw/20261010-infrastruktura-zhurnal.md)).

## Открытое

- Есть ли уведомления о красном синке или красном CI и кто их читает.
- Пережил ли runner перезагрузку машины (linger включён, но проверка не
  записана).
- Отдельный диск или машина под runner (предложение плана v1) — решения нет.
