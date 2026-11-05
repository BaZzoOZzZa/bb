# Этапы реализации и критерии приёмки

Статус: план BB-10. Это кандидаты на будущие jiraia-карточки, не назначенные
исполнители и не разрешение начать весь проект. BB-1/BB-2 остаются на review.

## Порядок и владельцы

| Этап | Роль и владение | Результат / зависимости |
|---|---|---|
| R1: corpus и граница parser | Rust/backend specialist; новые review-core fixtures/crate, согласованный extract из bb-view | Точный pin revdiff, лицензия, strict parser, parity; первая независимая часть |
| R2: Rust worker | Rust/build specialist; worker crate, Turbo/package/artifact wiring | Bounded protocol и binaries; зависит от R1 |
| R3: общий Git primitive, snapshots и API | Server/data specialist; host-workspace extraction из bb--git, plugin/core consumers, Drizzle | Immutable base/head, storage, versions; выключенный plugin не ломает core; владелец Git/daemon-файлов один |
| R4: мобильный пилот | BB React/mobile specialist; review UI и общий renderer contract | Файлы/строки/drawer/drafts; может стартовать на fixtures R1 без fake approval |
| R5: feedback и decision | Server/API specialist; transactional enqueue, interactive-session action proof, integration checks, CLI/SDK | Idempotency, verified decisions; зависит от R3 и проверенной Connect session identity |
| R6: независимая QA/review | Отдельный reviewer и mobile QA | Реальные текущие BB-1/BB-2, browser/dev app, сбои, release docs |

Перед реализацией создать карточки BB с реальными keys, зависимостями,
scoped grants и ролевыми контрактами. Независимые изменения — в отдельных
worktree в утверждённом корне; общий файл имеет одного владельца. R3/R5 не
правят одну migration/schema одновременно. Тяжёлый слот один на хост/команду;
перед Cargo/Turbo pipeline проверять процессы и координировать с другими работами.

## R1: что означает перенос revdiff

Сначала извлечь golden inputs/outputs из pinned upstream, затем на Rust
реализовать ограниченный контракт. Нельзя копировать только happy-path parser и
утверждать, что перенесён весь движок. Проверять с реально установленным v1.3.0
совместимость экспортируемых аннотаций и отдельно с исследованной upstream-ревизией.

Корпус: added/deleted/modified, несколько файлов и hunks, quoted/Unicode paths,
пробел/таб/двоеточие в пути, rename без edits и с edits, mode-only, symlink,
binary, non-UTF8, CRLF, EOF без newline, нулевые counts, context old/new,
malformed headers/count mismatch, excess bytes, file-level/range/body headers.
Для неподдерживаемого случая результат — typed отказ, а не пустой успешный diff.

Differential test Rust vs Go допустим на pinned corpus с проверяемыми различиями;
upstream tolerance не требуется сохранять, если он опасен для anchors.
Намеренные расхождения strict mode перечисляются явно. Production не требует Go.
Fuzz/property checks: parser не паникует, limits соблюдаются, корректные anchors
попадают в те же blobs/lines, roundtrip codec не меняет содержание допустимого subset.

Existing bb-view parser оценивается до нового parser; extraction/refactor
сохраняет TUI-поведение существующими tests. Regression tests должны падать на
реальном дефекте, не только воспроизводить код. Применять skill test-audit.

## Вертикальный пилот

Не ждать полной миграции сервера. Первая проверяемая поставка:

1. После extraction общего Git primitive из bb--git TS создаёт snapshot для
   base..head BB-2 через единый host-workspace path. Плагин использует тот же код.
2. Stateless Rust worker разбирает patch/anchors, BB UI открывает его одной ссылкой.
3. Пользователь с телефона оставляет две notes, в том числе на removed line.
4. Сервер сохраняет batch и передаёт его нужному agent thread ровно один раз.
5. После нового head UI показывает новую версию; прежнее решение не действует.
6. Пользователь явно принимает проверенную версию через общий decision service.

Для первого демонстрационного прохода можно использовать копию исходного review
и тестовый тред, чтобы не создать ложное production approval BB-1/BB-2.
Настоящие remarks пользователя переносить только с сохранением происхождения.
Если часть action authority ещё не реализована, кнопка approval в пилоте должна
быть отключена/явно тестовой; не писать фиктивное «принято» в jiraia.

## Основные проверки

| Область | Обязательное доказательство |
|---|---|
| Git/version | Изменение HEAD после create не меняет snapshot; 3 коммита BB-2 видны целиком |
| Parser | Corpus + malformed cases + ограничение памяти/времени; strict anchors |
| Renderer | Модель Rust и показ Pierre совпадают по old/new line numbers и paths |
| Storage | Реальные migrated SQLite, restart и server-move/export не теряют references |
| Concurrent drafts | Два устройства не перетирают правки, reload сохраняет version/anchor |
| Delivery | Double tap и crash до/после общей enqueue+delivery транзакции дают одно сообщение/receipt; afterCommit wake восстанавливается |
| Decision | Stale version/digest отвергается, Viewed/resolve/import не принимают review |
| Authority | Без проверенного interactive-session proof loopback/direct/machine auth не принимают версию; spoofed headers/replay/stale proof отклоняются |
| Worktree lifecycle | Снимок читается после удаления source worktree; missing blob даёт ошибку |
| Phone | 360/390/430px, iOS Safari и Android Chrome, keyboard, zoom, safe area, resume |
| Large/binary | Partial виден; нет молчаливого пропуска файла/пустого diff вместо ошибки |
| Worker failure | Timeout/crash/version mismatch не портят persisted review, UI даёт retry |

Для BB UI использовать изолированный dev app по verify-bb; тяжёлые тесты не
гонять в production BB. TS-пакеты проверяются Turbo с upstream dependencies.
Rust crates — адресные Cargo checks/tests, отдельные от Deno spike.

## API и discoverability

При поставке обновить public route schemas/SDK/CLI вместе с UI, а не оставлять
«доступно только кнопкой». Public plugin symbols experimental_ и audit entry,
первый core caller использует тот же implementation. Документировать новые
surfaces в Plugin Guide `plugins/plugin-api-docs/src/surfaces.ts`.

CLI guide/templates + command-index, owning plugin skill и configuration docs
обновляются по `docs/cli-guide-and-skill.md`. Generated artifacts не коммитятся;
новая генерация имеет Turbo inputs/outputs/consumer dependencies.
При новых host wire полях bump HOST_DAEMON_PROTOCOL_VERSION обязателен, кроме
сознательно сохранённой и проверенной совместимости.

## Выпуск и откат

Feature flag выключен по умолчанию до mobile QA и user acceptance. Snapshot schema
и worker protocol версионируются. При откате UI данные review не удаляются;
экспорт доступен, TUI остаётся альтернативным представлением, не источником approval.
Не менять глобально обязательный revdiff-процесс без явного выбора пользователя.

Первые два текущих results доступны как уже сохранённые exact refs; выбрать UI
можно без выполнения повторного терминального обзора. До приёмки не вливать их.
Последняя стадия после согласования: обновить review-policy, менеджерский skill
и контракты исполнителей на выбранный UI-процесс, сохранив явную приёмку версии.
Это отдельная контролируемая миграция политики, не побочный эффект добавления UI.

## Условия выбора после пилота

Go: все correctness-сценарии таблицы проходят; Git UI можно отключить без поломки
core review; пользователь с телефона может
прочитать diff, добавить old/new notes и завершить review без терминала;
потеря сети/повторная отправка не теряют комментарии и не дублируют агентскую работу.
Verified acceptance включается только после реализации/проверки session action
proof; поле surface=user или один accessRoute=connect этой проверкой не являются.
До утверждения численных latency/RSS целей измерить baseline на реальных BB-2
diff и устройстве; не выдавать выбранные в контракте limits за benchmarks.

No-go: неверные anchors, скрытая неполнота, потеря drafts, self-approval агента
в поддерживаемом потоке или необходимость поддерживать два постоянных Git/parser
пути. Тогда исправить конкретный провал или пересмотреть extraction/границы.
Не откатываться автоматически к неудобному терминалу и не считать review принятым.
