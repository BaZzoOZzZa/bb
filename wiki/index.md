# Каталог вики

Что в вики есть. Обновляется в каждом приёме источника; страница, которой нет
здесь, для запроса не существует, потому что поиск начинается с этого файла.

Хронология операций — в [журнале вики](log.md). Конвенции — в
[схеме](README.md).

## Страницы

Рубрика из таблицы [схемы](README.md) получает здесь подраздел вида
`` ### `imya` — название `` вместе с первой своей страницей. Строка страницы:
ссылка, тире, суть одной фразой, число источников и дата обновления.

### `tui` — Rust TUI

- [tui-arhitektura](pages/tui-arhitektura.md) — пять крейтов в `apps/tui`, прямой HTTP/WS к серверу без его правок, TEA-цикл, realtime только инвалидациями с перезапросом (9 источн., 10.10.2026)
- [tui-volny-i-epiki](pages/tui-volny-i-epiki.md) — план E0–E17 и как он прошёл тремя волнами и двумя доработками за 9–10 октября: коммиты, тесты (3 → 757), ревью (7 источн., 10.10.2026)
- [tui-evil-raskladka](pages/tui-evil-raskladka.md) — переход на модальную evil/Doom-раскладку: решение, спека, шаги реализации, отступления от спеки; клавиши — в `keymap-evil.md` (6 источн., 10.10.2026)
- [tui-sajdbar-organizaciya](pages/tui-sajdbar-organizaciya.md) — сайдбар как порт плагина thread-list: режим project из E4, затем три режима на общих настройках плагина (7 источн., 10.10.2026)
- [tui-paritet-i-probely](pages/tui-paritet-i-probely.md) — что из web сделано, что сознательно не переносится и что упирается в неизменяемый сервер (8 источн., 10.10.2026)

### `port-servera` — Перенос сервера на Rust

- [port-servera-evolyuciya-planov](pages/port-servera-evolyuciya-planov.md) — как план за 10 октября прошёл v1 (deno_runtime) → v2 (без веба и JS) → v3 (Flutter, только claude-code) и был остановлен на анализе (5 источн., 10.10.2026)
- [spike-deno-runtime](pages/spike-deno-runtime.md) — spike встроенного JS-рантайма: GO по всем бандлам, цена в размере и памяти, и почему v2 от него отказался (5 источн., 10.10.2026)
- [port-servera-ohvat](pages/port-servera-ohvat.md) — действующий охват (v2 с правками v3): один процесс, встроенные Rust-плагины, один провайдер, что выброшено и отложено (4 источн., 10.10.2026)
- [port-servera-volny-i-ocenki](pages/port-servera-volny-i-ocenki.md) — строки и инж.-мес. по v1/v2/v3, волны, треки M и F и кратчайшие пути к пользе (4 источн., 10.10.2026)
- [port-servera-riski](pages/port-servera-riski.md) — действующие риски (протокол claude-code, проекция, миграции, auth) и какие риски v1 сняты (4 источн., 10.10.2026)

### `flutter-klient` — Flutter-клиент

- [flutter-klient-obzor](pages/flutter-klient-obzor.md) — Flutter-приложение для Android, iOS и Web вместо RN и web SPA: экраны v1, трек F, оценки; реализация остановлена (3 источн., 10.10.2026)
- [flutter-rust-yadro-frb](pages/flutter-rust-yadro-frb.md) — логика клиента на Rust-крейтах TUI через FRB-фасад `bb_core`, правки под мобилку и wasm, однопоточный FRB на Web (3 источн., 10.10.2026)
- [flutter-push-unifiedpush](pages/flutter-push-unifiedpush.md) — push через Web Push с VAPID с сервера и UnifiedPush/ntfy на клиенте, ограничения iOS (3 источн., 10.10.2026)
- [flutter-tuling-i-dostavka](pages/flutter-tuling-i-dostavka.md) — раскладка `apps/bb_flutter`, CI на том же runner, iOS без подписи, доставка Android через apkd (3 источн., 10.10.2026)

### `infrastruktura` — Форк и инфраструктура

- [fork-i-vetki](pages/fork-i-vetki.md) — форк `BaZzoOZzZa/bb`, ветки `tui-rs`/`server-rs`/`main`, ключ агента и стратегия upstream (6 источн., 10.10.2026)
- [ci-i-runner](pages/ci-i-runner.md) — self-hosted runner `homepc-bb-tui` и три workflow TUI: проверка, релиз, синк с upstream (6 источн., 10.10.2026)
- [relizy-tui](pages/relizy-tui.md) — единственный релиз `tui-v0.1.0`: только linux x86_64, tar.gz с sha256 (5 источн., 10.10.2026)
- [disk-i-kesh-sborok](pages/disk-i-kesh-sborok.md) — переполнение диска 10 октября, чистка и ограничение кэшей сборок (6 источн., 10.10.2026)
- [pesochnica-agenta](pages/pesochnica-agenta.md) — как песочница агента (offline cargo, gh и ssh вне песочницы, классификатор) влияет на сборку и зависимости (7 источн., 10.10.2026)
- [hronologiya-reshenij](pages/hronologiya-reshenij.md) — синтез: все решения пользователя 9–10 октября по порядку со ссылками на страницы, которые на них стоят (9 источн., 10.10.2026)

## Источники

Файлы в [raw/](raw/). Строка на источник: имя, происхождение, какие страницы на
нём стоят. Нетекстовый источник несёт происхождение только здесь.

- [20261009-tui-maps.json](raw/20261009-tui-maps.json) — карты подсистем от 6 агентов-читателей, workflow wxq9juovr, bb thread thr_s5c5qm3src, 2026-10-09 (JSON без блока происхождения — происхождение только здесь). Страницы: [[tui-arhitektura]], [[tui-paritet-i-probely]], [[tui-sajdbar-organizaciya]].
- [20261009-tui-plan.md](raw/20261009-tui-plan.md) — план эпиков E0–E17 агента-архитектора, bb thread thr_s5c5qm3src, 2026-10-09. Страницы: [[ci-i-runner]], [[disk-i-kesh-sborok]], [[fork-i-vetki]], [[hronologiya-reshenij]], [[relizy-tui]], [[tui-arhitektura]], [[tui-evil-raskladka]], [[tui-paritet-i-probely]], [[tui-sajdbar-organizaciya]], [[tui-volny-i-epiki]].
- [20261009-tui-volna-1-otchety.md](raw/20261009-tui-volna-1-otchety.md) — отчёты реализации и ревью волны 1 (E0–E3, E16), workflow w9xeok5p5, 2026-10-09. Страницы: [[ci-i-runner]], [[pesochnica-agenta]], [[tui-arhitektura]], [[tui-paritet-i-probely]], [[tui-volny-i-epiki]].
- [20261009-tui-volna-2-otchety.md](raw/20261009-tui-volna-2-otchety.md) — отчёты реализации и ревью волны 2 (bb-view, E4–E8), workflow waw08esjv, 2026-10-09. Страницы: [[fork-i-vetki]], [[pesochnica-agenta]], [[tui-arhitektura]], [[tui-evil-raskladka]], [[tui-paritet-i-probely]], [[tui-sajdbar-organizaciya]], [[tui-volny-i-epiki]].
- [20261010-infrastruktura-zhurnal.md](raw/20261010-infrastruktura-zhurnal.md) — журнал агента по выводу команд gh, git, systemctl, df: форк, CI, релиз, диск; состояние на 2026-10-10. Страницы: [[ci-i-runner]], [[disk-i-kesh-sborok]], [[fork-i-vetki]], [[hronologiya-reshenij]], [[pesochnica-agenta]], [[relizy-tui]], [[tui-arhitektura]].
- [20261010-resheniya-polzovatelya.md](raw/20261010-resheniya-polzovatelya.md) — дословная запись ответов пользователя 2026-10-09 — 2026-10-10, bb thread thr_s5c5qm3src. Страницы: [[ci-i-runner]], [[disk-i-kesh-sborok]], [[flutter-klient-obzor]], [[flutter-push-unifiedpush]], [[flutter-rust-yadro-frb]], [[flutter-tuling-i-dostavka]], [[fork-i-vetki]], [[hronologiya-reshenij]], [[pesochnica-agenta]], [[port-servera-evolyuciya-planov]], [[port-servera-ohvat]], [[port-servera-volny-i-ocenki]], [[relizy-tui]], [[spike-deno-runtime]], [[tui-arhitektura]], [[tui-evil-raskladka]], [[tui-paritet-i-probely]], [[tui-sajdbar-organizaciya]], [[tui-volny-i-epiki]].
- [20261010-server-rs-plan-v1.md](raw/20261010-server-rs-plan-v1.md) — план переноса сервера v1 (плагины в deno_runtime), агент-архитектор, 2026-10-10. Страницы: [[ci-i-runner]], [[disk-i-kesh-sborok]], [[fork-i-vetki]], [[hronologiya-reshenij]], [[pesochnica-agenta]], [[port-servera-evolyuciya-planov]], [[port-servera-ohvat]], [[port-servera-riski]], [[port-servera-volny-i-ocenki]], [[relizy-tui]], [[spike-deno-runtime]].
- [20261010-server-rs-plan-v2.md](raw/20261010-server-rs-plan-v2.md) — план v2 (только TUI и мобилка, без JS-рантайма), агент-архитектор, 2026-10-10. Страницы: [[flutter-klient-obzor]], [[flutter-push-unifiedpush]], [[flutter-rust-yadro-frb]], [[flutter-tuling-i-dostavka]], [[fork-i-vetki]], [[hronologiya-reshenij]], [[port-servera-evolyuciya-planov]], [[port-servera-ohvat]], [[port-servera-riski]], [[port-servera-volny-i-ocenki]], [[relizy-tui]], [[spike-deno-runtime]].
- [20261010-server-rs-plan-v3.md](raw/20261010-server-rs-plan-v3.md) — план v3 (Flutter-клиент на Rust-ядре через FRB), агент-архитектор, 2026-10-10. Страницы: [[ci-i-runner]], [[disk-i-kesh-sborok]], [[flutter-klient-obzor]], [[flutter-push-unifiedpush]], [[flutter-rust-yadro-frb]], [[flutter-tuling-i-dostavka]], [[hronologiya-reshenij]], [[port-servera-evolyuciya-planov]], [[port-servera-ohvat]], [[port-servera-riski]], [[port-servera-volny-i-ocenki]], [[spike-deno-runtime]].
- [20261010-spike-deno-runtime.md](raw/20261010-spike-deno-runtime.md) — итог spike встроенного JS-рантайма, workflow wmepk65sg, коммит f97dd9ea4, 2026-10-10. Страницы: [[disk-i-kesh-sborok]], [[hronologiya-reshenij]], [[pesochnica-agenta]], [[port-servera-evolyuciya-planov]], [[port-servera-riski]], [[spike-deno-runtime]].
- [20261010-tui-evil-otchety.md](raw/20261010-tui-evil-otchety.md) — отчёты спеки, реализации и ревью evil/Doom-раскладки, workflow wz9nl1vbx, 2026-10-10. Страницы: [[hronologiya-reshenij]], [[tui-arhitektura]], [[tui-evil-raskladka]], [[tui-paritet-i-probely]], [[tui-sajdbar-organizaciya]], [[tui-volny-i-epiki]].
- [20261010-tui-organizaciya-sajdbara-otchety.md](raw/20261010-tui-organizaciya-sajdbara-otchety.md) — отчёты реализации и ревью режимов организации сайдбара, workflow wlx7vwbju, 2026-10-10. Страницы: [[hronologiya-reshenij]], [[tui-arhitektura]], [[tui-evil-raskladka]], [[tui-paritet-i-probely]], [[tui-sajdbar-organizaciya]], [[tui-volny-i-epiki]].
- [20261010-tui-volna-3-otchety.md](raw/20261010-tui-volna-3-otchety.md) — отчёты реализации и ревью волны 3 (E9–E17), workflow wtyy38c61, 2026-10-10. Страницы: [[pesochnica-agenta]], [[tui-arhitektura]], [[tui-evil-raskladka]], [[tui-paritet-i-probely]], [[tui-sajdbar-organizaciya]], [[tui-volny-i-epiki]].

## Дыры

Названные места, где знания нет, а нужно. Список ведёт линт; сюда он попадает,
только если дыра пережила один проход и осталась.
