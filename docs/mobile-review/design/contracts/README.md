# Контракты, хранение и приёмка

Статус: проект BB-10. Имена новых методов/команд ниже — предложение.

## Неизменяемая версия результата

`Review` связывает project, задачу, owner thread и список `ReviewVersion`.
`ReviewVersion` содержит environment/host, полные base/head IDs, алгоритм Git
object hash, snapshot digest/version, policy version и родительскую версию.
Review с другой парой base/head всегда имеет новую versionId.
Uncommitted result сначала фиксируется отдельным сохранённым snapshot/коммитом;
режим «показать текущую рабочую копию и принять» в MVP не допускается.

Snapshot включает полный file manifest с old/new path bytes, blob IDs/modes,
change kind, признак binary, raw per-file patch и доступные old/new blobs.
Размеры и completeness явные; отсутствие данных не кодируется пустым diff.
Состояния materialization: `preparing`, `ready`, `failed`.
Политика допускает решение только для ready и полностью учтённого manifest.
Файл, не загруженный на телефон из-за lazy loading, отличен от файла,
отсутствующего в snapshot. Обрезанный patch не считается полным.

Host снимает данные по Git objects, а не mutable working-tree paths. Ref
разрешается ровно один раз до подготовки; повторный retry использует те же IDs.
Если объект исчез/GC до завершения — `snapshot_unavailable`, без смены head.
Binary и mode-only остаются в manifest, даже если у них нет текстовых hunks.

## Anchors и комментарии

Anchor — discriminated union:

- `file`: fileId.
- `lineRange`: fileId, side=`old|new`, startLine/endLine inclusive,
  source blob ID, context digest.

Line numbers — 1-based из исходника, не индексы массива/DOM/обёрнутых строк.
Диапазон не смешивает стороны; removed → old, added → new. Context по умолчанию
new, но сохраняется обеим версиям файла; UI явно показывает выбранную сторону.
У pure rename без hunks возможна file-note, либо line-note при наличии snapshot
полного blob. У binary и non-UTF8 в MVP только file-note.

`Comment` имеет id, versionId, anchor, body, авторство, revision и timestamps.
Несколько независимых комментариев на одном anchor разрешены. Редактирование
защищено expectedRevision; конфликт возвращает 409, не перетирает чужой текст.
До отправки комментарий — draft; submitted batch содержит frozen копию revision.
Ответ/resolve не меняют уже отправленный текст. Старая версия сохраняет anchors;
ремап на новый head только как проверяемое предложение, не автоматическая истина.

## Модель таблиц

| Таблица | Назначение / ключевые ограничения |
|---|---|
| reviews | project/task/ownerThread, currentVersionId; индексы по project/task/thread |
| review_versions | reviewId, ordinal, base/head, snapshotDigest, state; UNIQUE(reviewId, ordinal) |
| review_files | versionId/fileId, old/new metadata, artifact digests; UNIQUE(versionId,fileId) |
| review_comments | versionId/commentId, anchor, revision, draft/submitted; индекс(versionId,fileId) |
| review_comment_revisions | Замороженные body/anchor/author/revision для истории и batches |
| review_feedback_batches | idempotency key, version, frozen comment refs, целевой thread |
| review_deliveries | batchId, dedupe token, pending/accepted/failed, message receipt |
| review_decisions | version/digest, accepted/changes_requested, user authority evidence, policy version |

Artifacts content-addressed вне worktree, с reference accounting/retention;
место в структуре server data dir и включение в server-move/export определяется
в первой реализации по существующему lifecycle, не отдельный потерянный /tmp.
Для небольших patches допустим DB blob; большие blobs — atomic file write →
verified hash → transaction references. Interrupted uploads не делают ready.
Сироты удаляются только после grace period и проверки ссылок.

Схема через Drizzle и настоящие migrations/snapshots. Targeted WHERE/JOIN по
version/file и пагинация, без чтения всей review DB. DB mutation и afterCommit
notification используют существующий серверный путь.

## Операции единого review service

| Метод | Вход и эффект |
|---|---|
| create | project/task/thread/environment, base/head refs, idempotencyKey → ReviewVersion preparing |
| list/get | Scope + paging / reviewId/versionId → metadata, полнота, проверки, decisions |
| files/patch/context | versionId + fileId + bounded range → snapshot bytes, а не текущий checkout |
| upsert/deleteDraft | versionId, commentId, expectedRevision, anchor/body; submitted не удаляется |
| submitFeedback | versionId, snapshotDigest, frozen draft revisions, idempotencyKey → batch/delivery |
| decide | versionId/digest, explicit human decision evidence, idempotencyKey → decision record |
| deliveryStatus | batchId → queue acceptance receipt / failure, отдельно от выполнения агентом |
| import/export | versionId и revdiff Markdown; экспорт без изменения decisions |

Предлагаемый HTTP namespace `/api/v1/reviews`, SDK `reviews.*`, CLI
`bb review create|list|show|files|comment|submit|decide|export`.
Конкретные flags и JSON schemas фиксируются при реализации; никакие примеры
не являются уже работающей командой. Новый public plugin SDK API имеет
`experimental_` prefix, audit entry и Plugin Guide; core UI вызывает тот же service.
CLI/SDK decide требуют тот же user authority flow, без agent-only обхода.

Ошибки: `invalid_anchor` 400; `unsupported_patch` 422;
`revision_conflict`, `stale_review_version`, `snapshot_incomplete` 409;
`host_unavailable`, `snapshot_unavailable`, `worker_unavailable` с retryable
только для временного состояния; `permission_denied` 403. Никакого успеха
с пустым массивом вместо реального отказа. JSON валидируется на каждой внешней
границе, внутри передаются типизированные DTO.

## Rust transport v1

Один ограниченный JSON request на строку stdin, один response с тем же requestId
на stdout; diagnostics только stderr. Пул workers ограничен сервером, у каждого
не больше одного запроса одновременно. Cancellation/timeout завершает этот
worker; следующий запрос идёт в новую согласованную instance. Это не HTTP API.

Handshake: protocolVersion, engineVersion, upstreamSourceSha, capabilities.
Методы: parsePatch, validateAnchor, parseRevdiffAnnotations,
formatRevdiffAnnotations. Поля content — base64 для исходных bytes; проверенный
UTF-8 выводится отдельно как текст. Server digest вычисляет сам, worker input
digest проверяет. Response содержит result ИЛИ typed error, не оба.

Начальные лимиты для пилота: request 8MiB, line/body 64KiB, 256 files на review
с явным отказом сверх лимита, 5MiB patch одного файла и 5s worker timeout.
Это настраиваемые внутренние implementation limits до измерения, не обещанная
пользовательская конфигурация. Сотни больших файлов не сериализовать одним JSON:
parse по файлам, publish ready после проверки полного manifest. Если данных
больше лимита, сформировать явный отказ/план крупного review, не скрыть хвост.
Фикстуры обязаны покрывать boundary limit и retry после worker crash.

Пример NDJSON request (одна физическая строка в transport):

```json
{"protocolVersion":1,"requestId":"req_17","method":"parsePatch","params":{"encoding":"base64","patch":"ZGlmZiAtLWdpdCBhL2EudHMgYi9hLnRzCg==","strict":true}}
```

Этот input — неполный заголовок; ожидаемый ответ служит негативным примером:

```json
{"protocolVersion":1,"requestId":"req_17","error":{"code":"invalid_patch","message":"Incomplete file section","retryable":false}}
```

Успешный response имеет поле result и не содержит error. Отсутствующие old/new
строки — null, а не 0; file-level annotation задаётся своим kind, не magic number.
На границе legacy revdiff line0 преобразуется в kind=file.

Пример сохраняемого line anchor:

```json
{"kind":"lineRange","fileId":"file_2","side":"old","startLine":357,"endLine":359,"sourceBlobId":"0123456789012345678901234567890123456789","contextDigest":"sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}
```

Значения IDs в примере демонстрационные; реальная операция проверяет их по
snapshot. Успешная валидация возвращает канонический anchor той же versionId,
не переписывая сторону или диапазон по текущему checkout.

Worker не принимает paths для чтения, git refs для исполнения, argv или shell.
Задача чтения объектов остаётся на host daemon. Если для exact two-ref snapshot
нужны новые daemon поля/команды, поднять protocol version, либо явно доказать
совместимость с ранее выпущенным daemon. Статический TS build этого не доказывает.

## Revdiff import/export

Каноническая DB BB не использует Store revdiff. Для экспортируемой аннотации
`+` → new line, `-` → old line, context → new line; file-level → line 0.
Range содержит inclusive EndLine в той же стороне. Export без неоднозначного
контекста и переносов; несколько комментариев на file/line/type агрегируются
детерминированно по commentId с разделителями, чтобы Store их не перезаписал.

Необратимые случаи (ответы, ID, авторство, несколько одинаковых anchors) выдаются
с lossiness report; structured JSON BB остаётся полной копией. Imported Markdown
никогда не создаёт user decision и не подтверждает своё авторство заголовком.
Проверить escaping строки body, похожей на заголовок аннотации, пути с двоеточием,
context range и file-level на pinned upstream и установленном revdiff v1.3.0.
Режим compatibility имеет версию; неподдерживаемый вариант не угадывается.

## Доставка и решение

submitFeedback в транзакции замораживает revisions и создаёт outbox. Dispatcher
добавляет один message в тред штатным сервисом с dedupe token=batchId. Нужна
атомарная проверка этого token на стороне enqueue: один HTTP idempotency key
не предотвращает дубль после crash между enqueue и отметкой delivered.
`accepted` означает принятие сообщения очередью BB, не завершение исправления.
Ошибка/архивированный тред видны пользователю и не переводят задачу в done.

Decision сравнивает currentVersionId + digest внутри транзакции. Accepted относится
только к этой версии; новая версия делает старое решение историческим, не удаляя
его. При changes_requested создаётся feedback batch либо ссылка на уже отправленный.
«Viewed», resolved comments, пустой feedback и закрытие UI не вызывают decide.

Таблица переходов:

| Исходное состояние | Событие | Итог |
|---|---|---|
| preparing | snapshot verified | ready, решение пока отсутствует |
| preparing | error/limit/host failure | failed с диагностикой; retry сохраняет refs |
| ready | comment save / Viewed | ready; никакого decision |
| ready, current version | submit feedback | ready + frozen batch + pending delivery |
| ready, current version | human changes_requested | решение на version + feedback |
| ready, current version | human accepted | решение на version/digest |
| любая старая ready version | новый head опубликован | остаётся читаемой; current version меняется |
| старая version | decide после смены current | 409 stale_review_version |
| failed/preparing | decide | 409 snapshot_incomplete |

Revision комментария и ordinal версии — разные счётчики. Доставка имеет отдельные
pending/accepted/failed состояния и не меняет decision. Решение записывается в
append-only историю; отмена текущего решения — новое явное событие, не удаление.

Сервис проверяет полномочия по доверенному серверному контексту. Поле
`reviewer: user`, APP_SURFACE header и text из агента не являются доказательством.
На базе BB loopback и plugins — доверенные локальные процессы, а не изолированные
user identities. Поэтому MVP может честно гарантировать фиксацию явного UI-действия
и отсутствие agent approve в поддерживаемом workflow, но не защиту от враждебного
агента с тем же UNIX-пользователем. Для более сильного обещания нужен отдельный
аутентифицированный browser session / action proof и его threat-model review.
Не выпускать «защищённое human-only approval», проверяя лишь подделываемый header.

BB-owned integration actions используют общую проверку принятого version/digest;
при rebase/merge, меняющем показанный результат, требуется новая review version.
Обычный внешний git вне BB не блокируется UI/service — не обещать глобальный
Git-запрет, которого система не обеспечивает.
