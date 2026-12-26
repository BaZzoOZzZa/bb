| | |
|---|---|
| **Откуда** | Действия агента Claude Code в bb thread thr_s5c5qm3src и их наблюдаемый результат (вывод команд gh, git, systemctl, df) |
| **Получен** | 2026-10-10 |
| **Кем опубликован** | Агент Claude Code (записано по выводу команд) |
| **Редакция** | состояние на 2026-10-10 |

Журнал того, что настроено в инфраструктуре форка, с наблюдённым результатом.

## Репозиторий и форк

- Upstream: `git@github.com:get-bb/bb.git` (remote `origin`), публичный.
- Форк создан `gh repo fork get-bb/bb --default-branch-only`: https://github.com/BaZzoOZzZa/bb. Remote `fork`.
- Ветки: `tui-rs` (TUI, с 2026-10-10 — ветка по умолчанию форка), `server-rs` (перенос сервера, ответвлена от tui-rs), `main` (зеркало upstream).
- Сырые наблюдения: пуш по SSH ключом `id_ed25519` отклонён (`Permission denied (publickey)`): ключ на GitHub есть, но защищён паролем, ssh-agent агенту недоступен.
- Заведён ключ агента `~/.ssh/claude_github` (ed25519, без пароля), добавлен в GitHub `gh ssh-key add --title claude@homepc`. Подключён только к этому репо: `git config core.sshCommand 'ssh -i ~/.ssh/claude_github -o IdentitiesOnly=yes'`. Проверка: `ssh -T` → `Hi BaZzoOZzZa!`.
- Песочница агента: `gh` внутри неё не видит токен из keyring, git/gh-команды к GitHub выполняются вне песочницы; cargo в песочнице работает с `CARGO_HOME=$TMPDIR/cargo-home` и, как правило, `--offline` (crates.io через прокси недоступен).

## CI

- Self-hosted runner `homepc-bb-tui` (actions/runner 2.338.0), каталог `~/actions-runner/bb-tui`, labels `self-hosted, Linux, X64, bb-tui`, сервис `systemctl --user gh-runner-bb-tui` (linger включён).
- Workflow:
  - `tui-ci.yml` — fmt, clippy (с features и без), test на push/PR, меняющий `apps/tui/**`. Первый прогон 2м20с, зелёный.
  - `tui-release.yml` — по тегу `tui-v*`: тесты, `cargo build --release -p bb-tui --features keyring,notifications`, tar.gz + sha256 в GitHub Release.
  - `tui-upstream-sync.yml` — ежедневно 04:17 UTC и вручную: отключает чужие workflow, `merge-upstream` для main форка, пробное слияние main в tui-rs и тесты; tui-rs не меняет. Первый прогон: main подтянул 51 коммит, слияние чистое, тесты зелёные.
- Ошибка первого запуска: контекст `runner.temp` нельзя использовать в `env` уровня job («workflow file issue»); заменён на `github.workspace`.
- Чужие workflow upstream отключены через API (`actions/workflows/<id>/disable`), файлы не удалены. Version Lockstep успел стартовать, отменён.
- Политика одобрения PR из форков: `all_external_contributors` (была `first_time_contributors`). Первая попытка сменить её и ветку по умолчанию была заблокирована классификатором auto mode; после явного «Делай» пользователя выполнена.
- Ветка по умолчанию форка: `tui-rs` (иначе cron синка не срабатывает).

## Релизы

- `tui-v0.1.0`: версия workspace поднята 0.0.1 → 0.1.0; release-run 2м55с; ассеты `bb-tui-0.1.0-x86_64-linux.tar.gz` (10.7 МБ) и `.sha256`; заметки к релизу заполнены вручную (автоматические были пустыми). Только linux x86_64.

## Диск и кэши

- 2026-10-10: `/home` заполнен на 100% (2.5 ГБ свободно). Кэши runner `~/actions-runner/bb-tui/_work/tui-target`: ci 26 ГБ, release 13 ГБ, sync 13 ГБ. Spike держал ~15 ГБ артефактов в tmpfs `/tmp/claude-1000` и `node_modules/.pnpm` симлинком туда же.
- Пользователь почистил /home («сборки дебага жрали много»); агент удалил кэши runner (52 ГБ) → 69 ГБ свободно; удалил артефакты spike из tmpfs (≈9 ГБ RAM).
- Workflow изменены: `CARGO_INCREMENTAL=0`, `CARGO_PROFILE_DEV_DEBUG=0`, `CARGO_PROFILE_TEST_DEBUG=0`; ci и sync делят `tui-target/dev` с лимитом 8 ГиБ (больше — удаляется перед прогоном); release-target удаляется после релиза. Проверка: кэш ci после прогона 2.3 ГБ вместо 26 ГБ.
- Остановленная волна 0 удалила симлинк `node_modules/.pnpm`; `node_modules` в корне репо неполный, перед работой с TS-кодом нужна переустановка.
- В корне репо лежат пустые файлы `.bashrc`, `.gitconfig`, `.idea`, `.vscode` и т.п. — следы bind-mount песочницы; в коммиты не попадают.
