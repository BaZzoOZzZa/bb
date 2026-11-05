# Архитектурное решение: Rust review-core

Статус: предлагается; связан с BB-10. Не заменяет ещё не принятую архитектуру
всего Rust-сервера BB-1.

## Почему перенос на Rust

Оригинальный revdiff написан на Go. В исследованной ревизии
`507f8a3c85be195807bd124ccd782a7781e29341` отдельно существуют `app/diff`,
`app/annotation`, `app/history`, `app/ui` и CLI в `app/revdiff`.
`app/annotation.Store` предоставляет Parse/Load/FormatOutput, а diff-пакет —
`NewMultiFileStdinReader`, FileDiff и модели old/new line numbers.
Готовый стабильный headless JSON API не предполагается.
[Upstream](https://github.com/umputun/revdiff),
[зафиксированные исходники](https://github.com/umputun/revdiff/tree/507f8a3c85be195807bd124ccd782a7781e29341/app).

Go-адаптер проще первым экспериментом, но требует отдельной Go-поставки и
долговременного сопровождения двух native стеков. С учётом выбранного пользователем
Rust-сервера перенос узкого ядра предпочтительнее. Не переносим терминальный
layout, keyboard handling, Bubble Tea, подсветку Chroma или всю историю приложения.

## Состав

Предлагаемые новые crates в самостоятельном workspace `apps/server-rs`:

| Компонент | Ответственность | Запрещённые зависимости/эффекты |
|---|---|---|
| `bb-review-core` | Строгий unified parser, проверка line anchors, revdiff codec | Нет subprocess, сети, SQLite, файловой системы, TUI |
| `bb-review-worker` | Bounded stdin/stdout transport, вызов core, capability handshake | Нет Git reads, product policy, DB writes, HTTP listener |
| Review service TS, затем Rust | Snapshot, comments, feedback, decisions, policy | Не выполняет host-local Git напрямую |
| Общий host-workspace Git primitive | Разрешение refs и raw Git snapshot после выделения из bb--git | Не принимает решение о review/approval |
| UI BB / Pierre | Показывает оригинальный patch и annotations | Не вычисляет источник истины anchor/approval |

Общий parser при выделении размещается в `packages/rust/bb-diff` как leaf crate
без зависимости от server/TUI workspace; bb-view и bb-review-core подключают его
по path. Конкретное Cargo workspace membership проверить в R1, чтобы вложенные
workspace не конфликтовали. Доменное хранение остаётся в review-core/service,
не в универсальном parser.

Cargo-workspace spike `spikes/plugin-host` остаётся самостоятельным экспериментом.
Review crates не зависят от Deno/V8 и не требуют его сборки для проверки parser.
Окончательный root Cargo workspace создаётся в реализации после проверки вложенных
workspace и Turbo graph; workspace TUI не переносить механически.

## Повторное использование кода BB

В `apps/tui/crates/bb-view/src/patch.rs` уже есть PatchFile/PatchHunk/PatchLine,
old_line/new_line и `parse_unified_patch`. Это кандидат на выделение в общий
Rust-пакет с двумя режимами: строгий для review и tolerant display для TUI.
Направление зависимости: bb-view использует общий parser, review-core использует
его же; сервер не зависит от TUI/view/timeline-моделей.

Текущий parser возвращает Vec, нормализует CRLF и использует tolerant parsing/
saturating counters. В таком виде он не является доказательством корректности
anchors: требуется Result с diagnostics, проверка длины hunks, quoted Git paths,
rename/binary/mode-only/EOF и неизменность исходных байтов. Не использовать
синтетические patches `renderable_patch_text` для пользовательского approval.
Если выделение значительно расширяет scope, сначала review-core владеет новым
строгим parser, а отдельной задачей TUI переводится на общий путь. Два постоянных
конкурирующих parser не считаются завершённой архитектурой.

## Что переносим из revdiff

| Поверхность | Решение |
|---|---|
| Unified diff: файлы/hunks/old/new coordinates | Семантический перенос с parity fixtures и строгими ошибками |
| Added/removed/context/file-level/range annotations | Совместимый codec, BB anchors хранят обе координаты |
| Markdown annotation output | Import/export для существующего desktop revdiff и агентов |
| Store: один комментарий на file/line/type | Не переносить ограничение в BB; export группирует комментарии |
| Git/hg/jj adapters | Не портировать в MVP: BB использует существующий Git provider |
| History persistence | Не портировать: доменная БД и snapshots BB |
| Terminal UI, styles, editor invocation | Не переносить; UI BB на Pierre |
| Blame, word diff, tree navigation | Позднее при реальной потребности; renderer уже частично решает показ |

Номер строки revdiff не является индексом визуальной строки: UI upstream берёт
OldNum для удалённой строки и NewNum для остальных. Кодек обязан воспроизвести
это правило; переносить номер экранной строки/переноса текста нельзя.

## Raw patch и renderer

На базе Git reads — функции `plugins/git/host`, вызываемые через plugin.host.call,
а не готовые Git-команды core daemon. Плагин bb--git отключаемый. Core review
не должен зависеть от включённости этого плагина. Выбираем выделение общих raw
Git reads в `packages/host-workspace`; и plugin, и новый core snapshot path
используют один primitive с общей contract-table. Отдельная команда daemon
допускается только как transport к этому primitive, не как второй Git backend.
Это новая prerequisite-работа R3, а не имеющаяся возможность. До её завершения
production snapshot не включается. Отключение Git UI не ломает core review.

Viewed на базе принадлежит bb--git (migration0151). Не создавать параллельную
таблицу Viewed в review DB. Для MVP review прогресс файлов можно держать как
локальный UI-state по versionId/fileId, без трактовки как approval; общая синхронизация
Viewed между поверхностями — отдельная операция через один существующий owner.

После этого host получает deterministic base..head patch без external diff/textconv,
фиксирует rename policy/version, file manifest и old/new blob IDs/modes.
Сервер хранит оригинальные bytes и вычисляет digest по versioned manifest.
Rust разбирает patch для проверки anchors; Pierre показывает тот же оригинальный
patch. Нельзя независимо пересчитывать hunks в браузере с другими опциями и
считать полученные строки тем же документом. Нумерация UI сверяется с core.

Патч не следует считать UTF-8 без проверки. Text review допускает проверенный
UTF-8; произвольные Git paths передаются отдельно как bytes/base64 с безопасным
display label. Binary/non-UTF8 blobs показываются как файл с file-level note,
без мнимых текстовых anchors. CRLF не меняет digest исходных blobs.
Combined merge diff отклоняется: review использует обычное two-tree сравнение.

## Переход к Rust-серверу

На первой поставке TS review service пишет в `bb.db`, посылает штатные change
notifications и вызывает stateless Rust worker. Это сохраняет единственного
владельца изменений и hub; Rust не пишет вторым процессом в ту же БД.
Worker запускается на машине сервера, поскольку работает только с snapshot bytes.
Для native платформ нужен проверенный совместимый бинарник по контракту версии.

После готовности серверной Rust-подсистемы тот же `bb-review-core` вызывается
внутри процесса Rust. DB ownership, миграции, outbox и уведомления переносятся
единым согласованным этапом с parity и rollback. Не вводить сейчас Rust-only
review DB, которая рассинхронизируется с TS и server-move.

## Лицензия и upstream

Upstream revdiff — MIT. При переносе существенного кода сохранить текст лицензии,
copyright notice и карту происхождения файлов/алгоритмов с pinned SHA в
third-party notices. Проверить project licensing перед копированием тестовых
fixtures; не переносить весь vendor. Новые code comments ограничены правилами
BB, attribution хранится в лицензиях и документации.
[Текст MIT](https://github.com/umputun/revdiff/blob/master/LICENSE).

Обновление upstream не автоматическое: diff source → parity corpus → заметки
изменения → явное обновление pin. Установленный `/usr/bin/revdiff v1.3.0-aur`
старше исследованного upstream; импорт текущих пользовательских аннотаций проверять
именно на реально установленной версии, а не объявлять совместимость по master.

Основная цена решения: сопровождение Rust-порта и native binaries, а не React UI.
Сохранение revdiff semantics проверяется corpus; BB review persistence и приёмка
являются собственным контрактом BB и не выдаются за возможности upstream.
