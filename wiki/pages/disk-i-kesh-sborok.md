# Диск и кэш сборок

| | |
|---|---|
| **Рубрика** | `infrastruktura` |
| **Обновлена** | 10 октября 2026 |
| **Источники** | [20261010-infrastruktura-zhurnal.md](../raw/20261010-infrastruktura-zhurnal.md), [20261010-resheniya-polzovatelya.md](../raw/20261010-resheniya-polzovatelya.md), [20261010-spike-deno-runtime.md](../raw/20261010-spike-deno-runtime.md), [20261010-server-rs-plan-v1.md](../raw/20261010-server-rs-plan-v1.md), [20261010-server-rs-plan-v3.md](../raw/20261010-server-rs-plan-v3.md), [20261009-tui-plan.md](../raw/20261009-tui-plan.md) |

## Суть

10 октября 2026 диск переполнился: `/home` был занят на 100%, кэши runner
занимали 52 ГБ, spike держал около 15 ГБ артефактов в tmpfs. После чистки
стало 69 ГБ свободно, а workflow собирают теперь без debug-информации и
инкрементальной сборки, с лимитом кэша 8 ГиБ и удалением release-target после
релиза. Кэш ci после прогона — 2,3 ГБ вместо 26 ГБ. Пользователь требует сборки
очищать.

## Что говорят источники

**Как диск кончился в spike.** Агент spike встроенного JS-рантайма застал
корневую ФС с 323 МБ свободного места; первый `pnpm install` съел остаток.
Агент перенёс `node_modules/.pnpm` (4,4 ГБ) в tmpfs `/tmp/claude-1000/nm/.pnpm`
с симлинком обратно, а `CARGO_HOME` и target — тоже в `/tmp/claude-1000`, потому
что `cargo fetch` в `~/.cargo` не прошёл; после этого свободно около 2,5 ГБ
([spike](../raw/20261010-spike-deno-runtime.md)). План v1 переноса сервера
повторяет эти проблемы, требует исправить их до начала работ (чистая сборка
сервера занимает 5+ ГБ) и ставит в задачу 0.1 постоянные `CARGO_HOME` и target
вне tmpfs ([server-rs v1](../raw/20261010-server-rs-plan-v1.md)). Подробнее о
spike — [[spike-deno-runtime]].

**Состояние 10 октября** ([журнал](../raw/20261010-infrastruktura-zhurnal.md)):
`/home` заполнен на 100% (2,5 ГБ свободно). Кэши runner в
`~/actions-runner/bb-tui/_work/tui-target`: ci — 26 ГБ, release — 13 ГБ, sync —
13 ГБ. Spike держал около 15 ГБ артефактов в tmpfs `/tmp/claude-1000` и
`node_modules/.pnpm` симлинком туда же.

**Чистка.** Пользователь почистил `/home` сам: «home почистил сборки дебага жрали
много надо их очищать»
([решения пользователя](../raw/20261010-resheniya-polzovatelya.md)). Агент
удалил кэши runner (52 ГБ), после чего стало 69 ГБ свободно, и удалил
артефакты spike из tmpfs, освободив около 9 ГБ оперативной памяти
([журнал](../raw/20261010-infrastruktura-zhurnal.md)).

**Что изменено в workflow** ([журнал](../raw/20261010-infrastruktura-zhurnal.md)):
`CARGO_INCREMENTAL=0`, `CARGO_PROFILE_DEV_DEBUG=0`, `CARGO_PROFILE_TEST_DEBUG=0`;
ci и sync делят каталог `tui-target/dev` с лимитом 8 ГиБ — если больше, он
удаляется перед прогоном; release-target удаляется после релиза. Проверка: кэш
ci после прогона — 2,3 ГБ вместо 26 ГБ. Сами настройки — в
[tui-ci.yml](../../.github/workflows/tui-ci.yml),
[tui-release.yml](../../.github/workflows/tui-release.yml),
[tui-upstream-sync.yml](../../.github/workflows/tui-upstream-sync.yml).

**Побочный эффект для TS-кода.** Остановленная волна 0 переноса сервера удалила
симлинк `node_modules/.pnpm`; `node_modules` в корне репозитория неполный, и
перед работой с TS-кодом нужна переустановка
([журнал](../raw/20261010-infrastruktura-zhurnal.md)). Остановка волны — решение
пользователя «пока что не делаем прост оанализ»
([решения](../raw/20261010-resheniya-polzovatelya.md)).

**Кэш turbo.** Ещё план TUI советовал не класть `target/` под кэш turbo — он
слишком тяжёлый; либо `cache: false`, либо только финальный бинарник
([tui-plan](../raw/20261009-tui-plan.md)).

**Что переносится на будущие сборки.** План v3 для Flutter-CI фиксирует `/home`
занятым на 86% и переносит те же меры: лимит кэша как в `tui-ci.yml`,
`CARGO_INCREMENTAL=0`, debug=0, в CI только arm64-v8a,
`org.gradle.daemon=false`, контроль `~/.gradle/caches`, удаление
`apps/bb_flutter/build` после релиза
([server-rs v3](../raw/20261010-server-rs-plan-v3.md)). План v1 в рисках волны 0
предлагает постоянный кэш вне `/tmp`, sccache, prebuilt V8 и отдельный диск для
runner ([server-rs v1](../raw/20261010-server-rs-plan-v1.md)).

## Что из этого следует

- Вывод: главный потребитель диска — debug-артефакты cargo в кэшах runner, а не
  репозиторий; лимит 8 ГиБ и отказ от debug-информации снимают это для TUI, но
  сервер (5+ ГБ на чистую сборку, V8) и Flutter (Gradle, NDK) добавят своё на тот
  же диск ([[ci-i-runner]], [[flutter-tuling-i-dostavka]]).
- Вывод: tmpfs `/tmp/claude-1000` — это оперативная память; артефакты, оставленные
  там агентом, занимают RAM до перезагрузки и пропадают после неё вместе с
  симлинками ([spike](../raw/20261010-spike-deno-runtime.md),
  [журнал](../raw/20261010-infrastruktura-zhurnal.md)). Почему агент вообще
  пишет туда — [[pesochnica-agenta]].

## Расхождения

**Заполненность диска.** Spike и план v1 (10 октября 2026) говорят о корневой ФС
с 2,5 ГБ свободными ([spike](../raw/20261010-spike-deno-runtime.md),
[server-rs v1](../raw/20261010-server-rs-plan-v1.md)); журнал (10 октября 2026)
— о `/home`, заполненном на 100% (2,5 ГБ свободно), а после чистки — о 69 ГБ
свободных ([журнал](../raw/20261010-infrastruktura-zhurnal.md)); план v3 (10
октября 2026) — о `/home`, занятом на 86%
([server-rs v3](../raw/20261010-server-rs-plan-v3.md)). Цифры относятся к разным
моментам одного дня; совпадают ли корневая ФС и `/home` на этой машине,
источники не говорят.

**Постоянный `CARGO_HOME`.** План v1 требовал вынести `CARGO_HOME` и target из
tmpfs до начала работ ([server-rs v1](../raw/20261010-server-rs-plan-v1.md)); по
журналу на 10 октября cargo в песочнице агента по-прежнему работает с
`CARGO_HOME=$TMPDIR/cargo-home` ([журнал](../raw/20261010-infrastruktura-zhurnal.md)).

## Открытое

- Переустановлен ли `node_modules` после удаления симлинка.
- Есть ли автоматическая чистка вне CI (локальные `target/` агентов, worktree
  workflow, `~/.gradle`) — требование пользователя «надо их очищать» пока
  закрыто только для кэшей runner.
- Отдельный диск под runner — предложение без решения.
