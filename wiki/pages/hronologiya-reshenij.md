# Хронология решений пользователя

| | |
|---|---|
| **Рубрика** | `infrastruktura` (страница синтеза, охватывает все четыре рубрики) |
| **Обновлена** | 10 октября 2026 |
| **Источники** | [20261010-resheniya-polzovatelya.md](../raw/20261010-resheniya-polzovatelya.md), [20261009-tui-plan.md](../raw/20261009-tui-plan.md), [20261010-infrastruktura-zhurnal.md](../raw/20261010-infrastruktura-zhurnal.md), [20261010-tui-evil-otchety.md](../raw/20261010-tui-evil-otchety.md), [20261010-tui-organizaciya-sajdbara-otchety.md](../raw/20261010-tui-organizaciya-sajdbara-otchety.md), [20261010-spike-deno-runtime.md](../raw/20261010-spike-deno-runtime.md), [20261010-server-rs-plan-v1.md](../raw/20261010-server-rs-plan-v1.md), [20261010-server-rs-plan-v2.md](../raw/20261010-server-rs-plan-v2.md), [20261010-server-rs-plan-v3.md](../raw/20261010-server-rs-plan-v3.md) |

## Суть

Все решения пользователя по проекту приняты за два дня, 9 и 10 октября 2026, и
записаны дословно в [журнале решений](../raw/20261010-resheniya-polzovatelya.md).
9 октября задан TUI: максимальный паритет, клиент без правок сервера, свой форк,
волны по эпикам, bb connect сразу. 10 октября пошли форк и ключ, evil-навигация,
режимы сайдбара, CI на self-hosted runner и первый релиз, а затем перенос сервера,
который за день сменил три плана (v1 → v2 → v3) и был остановлен на стадии
анализа. Страница — указатель: решение, дата и страницы, которые на нём стоят;
разбор последствий — на самих страницах.

## Что говорят источники

Журнал решений сообщает, что записи идут «в хронологическом порядке»; времени
внутри дня у записей нет, поэтому порядок ниже — порядок журнала
([решения](../raw/20261010-resheniya-polzovatelya.md)).

### 9 октября 2026 — Rust TUI

| Вопрос | Ответ пользователя | Что из этого вышло | Страницы |
|---|---|---|---|
| Запуск проекта | «сделать tui на rust… Запусти workflow для анализа и реализации» | План эпиков E0–E17 ([tui-plan](../raw/20261009-tui-plan.md)) | [[tui-volny-i-epiki]], [[tui-arhitektura]] |
| Объём | «Максимальный паритет» | Цель сравнения с web | [[tui-paritet-i-probely]] |
| Как говорить с bb | «Напрямую HTTP/WS» | Клиент по `/api/v1` и `/ws` | [[tui-arhitektura]] |
| Где код | «apps/tui в этом репо» | cargo-workspace в `apps/tui` | [[tui-arhitektura]] |
| Менять сервер | «Нет, только клиент» | Серверные предложения плана сняты, часть пробелов паритета упирается в сервер | [[tui-arhitektura]], [[tui-paritet-i-probely]] |
| Upstream или форк | «Свой форк» | Форк `BaZzoOZzZa/bb` | [[fork-i-vetki]] |
| Как реализовывать | «Волнами по эпикам» | Три волны и две доработки | [[tui-volny-i-epiki]] |
| bb connect | «Сразу» | E16 сделан в волне 1 | [[tui-arhitektura]], [[tui-volny-i-epiki]] |

### 10 октября 2026 — форк, ключ, навигация, сайдбар

| Вопрос | Ответ пользователя | Что из этого вышло | Страницы |
|---|---|---|---|
| Форк | «нужно сделать форк bb в гитхаб аккаунте и уже туда запушить» | Форк создан, remote `fork` ([журнал](../raw/20261010-infrastruktura-zhurnal.md)) | [[fork-i-vetki]] |
| Ключ | «давай добавим твой ключ для гитхаба» | Ключ агента `~/.ssh/claude_github`, только для этого репо ([журнал](../raw/20261010-infrastruktura-zhurnal.md)) | [[fork-i-vetki]], [[pesochnica-agenta]] |
| Навигация | «как в emacs evil», стиль «Doom Emacs»; модально — композер normal/insert/visual, окна через `C-w`, таймлайн и сайдбар как буферы, ex-команды `:` | Спека и четыре шага реализации с ревью ([evil](../raw/20261010-tui-evil-otchety.md)) | [[tui-evil-raskladka]] |
| Организация тредов | «да делай» | Три режима сайдбара на настройках плагина thread-list ([сайдбар](../raw/20261010-tui-organizaciya-sajdbara-otchety.md)) | [[tui-sajdbar-organizaciya]] |

### 10 октября 2026 — CI и runner

| Вопрос | Ответ пользователя | Что из этого вышло | Страницы |
|---|---|---|---|
| Локальный агент | «Self-hosted runner» | Runner `homepc-bb-tui` ([журнал](../raw/20261010-infrastruktura-zhurnal.md)) | [[ci-i-runner]] |
| Чужие workflow upstream | «Отключить» | Отключены через API, файлы оставлены | [[ci-i-runner]] |
| Что делает CI | «fmt + clippy + test», «Релизные бинарники», «Синк с upstream» | `tui-ci`, `tui-release`, `tui-upstream-sync` | [[ci-i-runner]], [[relizy-tui]] |
| `tui-rs` по умолчанию, строже одобрение PR, релиз `tui-v0.1.0` | «Делай» | Выполнено после блока классификатора auto mode; вышел `tui-v0.1.0` | [[fork-i-vetki]], [[ci-i-runner]], [[relizy-tui]], [[pesochnica-agenta]] |
| Диск | «home почистил сборки дебага жрали много надо их очищать» | Чистка кэшей runner, сборки без debug-информации, лимит кэша | [[disk-i-kesh-sborok]] |

### 10 октября 2026 — перенос сервера на Rust

| Вопрос | Ответ пользователя | Что из этого вышло | Страницы |
|---|---|---|---|
| Запуск | «надо перенести сервер на rust на сколько это будет объёмный проект» | Анализ и план v1 | [[port-servera-evolyuciya-planov]] |
| Зачем | «Память/скорость», «Один бинарник без Node», «Полный контроль/свой продукт» | Цели плана | [[port-servera-evolyuciya-planov]] |
| Плагины | «Встроенный JS-рантайм» | Spike `deno_runtime` с вердиктом GO ([spike](../raw/20261010-spike-deno-runtime.md)), план v1 на нём ([v1](../raw/20261010-server-rs-plan-v1.md)) | [[spike-deno-runtime]], [[port-servera-evolyuciya-planov]] |
| Host-daemon | «Да, вместе» | Демон в объёме порта | [[port-servera-ohvat]] |
| Анализ и spike | «Давай» | Spike и v1 | [[spike-deno-runtime]] |
| Сокращение | «функционал web платформы не нужен нужны только tui на компьютере и мобильное приложение» | План v2: без веба и JS-рантайма, один процесс ([v2](../raw/20261010-server-rs-plan-v2.md)) | [[port-servera-evolyuciya-planov]], [[port-servera-ohvat]] |
| Мобильное приложение | «B: нативная» | Трек M — восстановление RN | [[flutter-klient-obzor]], [[port-servera-volny-i-ocenki]] |
| Провайдеры | «claude-code» | Учтено только в v3 | [[port-servera-ohvat]], [[port-servera-volny-i-ocenki]] |
| Доступ с телефона | «Tailscale/LAN» | Работа на одной машине | [[port-servera-ohvat]] |
| Остальные рекомендации v2 | «Согласен» | Без JS-рантайма, один процесс, встроенные плагины, текущая `bb.db`, жёсткий форк после перехода, linux+macOS сначала | [[port-servera-evolyuciya-planov]], [[fork-i-vetki]], [[relizy-tui]] |
| Клиент | «клиент на мобилку лучше сделаем через fluter… и в будущем web версию» | План v3 ([v3](../raw/20261010-server-rs-plan-v3.md)) | [[flutter-klient-obzor]], [[port-servera-evolyuciya-planov]] |
| Ядро клиента | «Rust-ядро через FRB» | Фасад `bb_core` над крейтами TUI | [[flutter-rust-yadro-frb]] |
| Push | «UnifiedPush/ntfy» | Web Push с VAPID на сервере | [[flutter-push-unifiedpush]] |
| Платформы | «Android», «iOS», «Web» | Web с первой версии | [[flutter-klient-obzor]], [[flutter-tuling-i-dostavka]] |
| Остановка | «пока что не делаем прост оанализ» | Остановлены волна 0 сервера и F0 Flutter | [[port-servera-evolyuciya-planov]], [[disk-i-kesh-sborok]] |

### 10 октября 2026 — вики

«теперь обнови всю вики потом продолжим» → завести LLM Wiki в репо, четыре
рубрики, ветка «tui-rs + влить в server-rs»
([решения](../raw/20261010-resheniya-polzovatelya.md)).

## Что из этого следует

Вывод из страниц [[port-servera-evolyuciya-planov]] и [[tui-volny-i-epiki]]: все
решения по TUI доведены до кода за 9–10 октября, а по серверу до кода дошёл только
spike, который потом сам вышел из плана; работу остановили на анализе.

Вывод из таблиц выше: два решения 10 октября сняты более поздними решениями того
же дня — «Встроенный JS-рантайм» (согласием с v2) и «B: нативная» (выбором
Flutter). Ещё одно, «Свой форк», уточнено: v2 добавил жёсткий форк после перехода.
Подробно — в разделе «Расхождения».

Решения, которых пользователь ещё не дал (раздел 8 плана v3), разнесены по
страницам Flutter-рубрики в их «Открытое»: [[flutter-rust-yadro-frb]],
[[flutter-push-unifiedpush]], [[flutter-tuling-i-dostavka]],
[[flutter-klient-obzor]].

## Расхождения

**Расхождение: JS-рантайм.** 10 октября пользователь выбрал «Встроенный
JS-рантайм», spike дал GO
([spike](../raw/20261010-spike-deno-runtime.md)), на нём построен v1
([v1](../raw/20261010-server-rs-plan-v1.md)). Позже в тот же день v2 отказался от
рантайма ([v2](../raw/20261010-server-rs-plan-v2.md)), и пользователь ответил
«Согласен» ([решения](../raw/20261010-resheniya-polzovatelya.md)). Действует
отказ; см. [[spike-deno-runtime]].

**Расхождение: мобильный клиент.** Пользователь выбрал «B: нативная» (v2
рекомендовал восстановить RN), затем «через fluter»; v3 отменил трек M
([v2](../raw/20261010-server-rs-plan-v2.md),
[v3](../raw/20261010-server-rs-plan-v3.md),
[решения](../raw/20261010-resheniya-polzovatelya.md)). Действует Flutter; см.
[[flutter-klient-obzor]].

**Расхождение: провайдеры.** Пользователь ответил «claude-code», но v2 продолжал
оценивать волну 4 с codex; пересчитано только в v3
([v2](../raw/20261010-server-rs-plan-v2.md),
[v3](../raw/20261010-server-rs-plan-v3.md)). См. [[port-servera-volny-i-ocenki]].

**Расхождение: bb connect.** План TUI ставил bb connect отдельным эпиком вне MVP
([tui-plan](../raw/20261009-tui-plan.md), 9 октября); пользователь ответил
«Сразу» ([решения](../raw/20261010-resheniya-polzovatelya.md)), и E16 вошёл в
волну 1. См. [[tui-volny-i-epiki]].

**Расхождение: upstream.** «Свой форк» (9 октября) и v1 предлагали следить за
upstream постоянно; v2 предложил жёсткий форк после перехода, пользователь
согласился (10 октября), при этом ежедневный синк `main` для TUI продолжает
работать ([v1](../raw/20261010-server-rs-plan-v1.md),
[v2](../raw/20261010-server-rs-plan-v2.md),
[журнал](../raw/20261010-infrastruktura-zhurnal.md)). См. [[fork-i-vetki]].

**Расхождение: распространение TUI.** Вопрос 2 плана TUI о дистрибуции прямого
ответа не получил ([tui-plan](../raw/20261009-tui-plan.md)); выбор отдельного
бинарника в GitHub Releases сделан на практике через «Релизные бинарники» и
«Делай» ([решения](../raw/20261010-resheniya-polzovatelya.md)). См.
[[relizy-tui]].

## Открытое

- Решения раздела 8 плана v3 — Web сразу или позже, ntfy.sh или свой ntfy, Apple
  Developer, application id, ключ подписи Android, deep links, привязка
  устройств, вынос логики из bb-tui в bb-app-core, удаление `apps/mobile` и
  `apps/app`, коммит сгенерированного FRB — на 10 октября не приняты
  ([решения](../raw/20261010-resheniya-polzovatelya.md)).
- Когда и чем продолжится работа после «пока что не делаем прост оанализ» —
  источника нет.
- Время решений внутри дня в журнале не записано; порядок известен, интервалы —
  нет.
