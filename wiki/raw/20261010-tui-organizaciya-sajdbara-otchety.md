| | |
|---|---|
| **Откуда** | результат workflow wlx7vwbju (bb thread thr_s5c5qm3src) |
| **Получен** | 2026-10-10 |
| **Кем опубликован** | агенты реализации и ревью workflow Claude Code |
| **Редакция** | режимы организации сайдбара + ревью |
| **Язык** | отчёты агентов — английский, планы — русский |

## impl

The sidebar now follows the web Thread list plugin, and it's committed on `tui-rs` as `1cee3269a`. `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` all pass, and a read-only run against the live server showed the sidebar in your saved `machine` mode.

**What it does**
- **Loading and live updates:** preferences come from the plugin's `listPreferences` call at startup and again after a reconnect. Changes made in the web list, with `bb thread-list prefs set` or in another bb-tui apply as soon as the plugin's change signal arrives. Bad values fall back key by key, the way the web plugin does. The sidebar shows "Loading…" until preferences arrive. If the plugin is missing, its defaults apply.
- **Layout:** the project, chronological (bb sections) and machine modes are ported from the web list: group order, pinned threads with their children, nesting, sort field and direction, unread-first grouping, worktree environment rows, and hidden groups moved into a "More" group. Group labels also match the web: in project mode projectless threads appear under "Threads" (it was "Personal"), and threads without a host appear under "No machine".
- **Archived threads:** when shown, they load 50 at a time with a "Show more" row, appear dimmed, and reload when the thread list changes.
- **Folding:** collapse state now lives in the plugin's preferences, and folding with keys or the mouse writes it back like the web. Child threads are now open by default, as on the web; before they started closed. Revealing a thread and searching the sidebar open the folds above it.
- **Changing settings:** `SPC t o` cycles organization, `SPC t r` sort, `SPC t R` sort direction, and `SPC t a` toggles archived threads. All four are in which-key. The matching ex options are `:set organization=…`, `sort`, `sortdir`, `lifecycle`, `archived`, `envgroup` and `readgroup`, with value completion; `option!` cycles. These write the shared server value. Read-only mode refuses them with an error; folding still works there but isn't saved.
- **Docs:** `README.md` has a new "Sidebar organization" section, and the old sidebar gap entry is replaced with what is still missing. `docs/keymap-evil.md` lists the new keys and options.

**Changes to existing behaviour**
- `toggle_group` now returns effects.
- `sidebar_entry` also finds archived threads.
- Opening a project from the palette in machine or chronological mode selects that project's first thread instead.
- `SPC t o` cycles the organization rather than opening a picker.
- Test helpers now start in project mode (both `loaded_state` and the fake API).

**Files**
- New: `crates/bb-wire/src/thread_list.rs`, `crates/bb-tui/src/thread_list.rs`, `crates/bb-tui/tests/thread_list.rs`
- `crates/bb-tui/src/sidebar.rs` is rewritten.
- Wired into `app.rs`, `runtime.rs`, `ex.rs`, `ex_complete.rs`, `bindings.rs`, `ui.rs`, `rbuf.rs`, `palette.rs`, `new_thread.rs`, `mouse.rs`, plus the existing tests and `tests/support/mod.rs` (which gains a fake thread-list plugin).

**Tests**
- 4 tests for preference parsing, 2 for option values and fold bookkeeping, and 20 sidebar tests ported from the web tests: modes, cross-project children, group order, hidden groups, sort and direction, unread-first, environment grouping, archived, pin order, cycles and machine grouping.
- 8 fake-backend tests in `tests/thread_list.rs`:
  - the exact `setPreference` payloads;
  - read-only refusal;
  - fold writes;
  - change signals, including that a signal is ignored while a write for the same key is in flight;
  - a signal reaching the app through the event stream;
  - a failed write that reloads the server value;
  - archived paging and refresh.
- The live test in `tests/live.rs` now loads preferences read-only and fails if anything tries to write. Nothing was written to the live server and no data was captured.

**Not done yet**
- Drag and drop, creating, renaming or removing sections, and hiding, restoring or reordering groups from the TUI. Group order and hidden groups are respected but still have to be changed on the web or with the CLI.
- Row action buttons and provider icons are not drawn.
- Title sorting compares case-insensitively rather than with the browser's locale rules, so a few titles may order differently.
- After a refresh, archived threads are fetched in one request covering all loaded pages, not page by page like the web.

## review

I reviewed commit `1cee3269a` and found two real bugs in how preferences are saved. Both are fixed and committed on `tui-rs` as `e083df969`. The grouping and sorting logic matches the web plugin in all three modes, and the live read-only run matched `bb thread-list prefs list --json`. Format check, clippy with warnings as errors, and the full test suite all pass (757 tests, 0 failed).

**Fixed**
1. **Fast changes to the same setting could undo each other.** Two quick folds of the same kind each started their own `setPreference` call at the same time. Whichever reply came back last was applied, so an older reply could revert a newer fold on screen, and the server could keep the older value. Now only one write per setting runs at a time; a change made meanwhile is sent with the latest value once the first write answers. This is in `crates/bb-tui/src/thread_list.rs`.
2. **A missing thread-list plugin made every fold fail.** With the plugin unavailable at startup, each fold or `:set` showed an error toast and reloaded. Now its defaults apply and changes stay local to the session, with `:set` saying "not saved". Separately, if a reload fails after an earlier successful load, saving stays on instead of switching off.
3. Two new fake-backend tests in `crates/bb-tui/tests/thread_list.rs` cover these: one checks that the second write waits and then sends both projects; the other checks the missing-plugin case (no writes, no toasts, local change). The fake backend in `tests/support/mod.rs` gained a "plugin unavailable" switch, and `README.md` documents both behaviours.

**Checked and found correct**
- **Grouping and sorting**, compared against the web code (`project-thread-groups.ts`, `machine-thread-groups.ts`, `pinned-sidebar-threads.ts`, `sidebar-section-order.ts`, `ProjectList.tsx`, `ThreadListVisibility.tsx`):
  - which threads are included, and the archived-then-active merge order;
  - child threads placed under their root thread's project;
  - pinned threads together with their children;
  - environment grouping, including inside sections;
  - section-order reconciliation and hidden groups;
  - machine order: server hosts first, then hosts seen only on threads (labelled by their id), then "No machine";
  - the sort field and direction rule that keeps running threads first;
  - read-status grouping;
  - the keys used for collapsed sections.
- **`setPreference` payloads**: they are `{key, value}` and match the plugin's strict schema. Every value the TUI can send passes its validation, including at least one lifecycle.

**Live run** (`--read-only`, tmux, 160x45)
- Mode is `machine`. Hosts from `/hosts` are bazzoozza-pc and aleksandr-dolgov, with 7 and 4 active threads. The thread order matches a Python re-run of the web comparator on the sidebar data.
- `SPC t o` and `:set organization=project` were both refused, and `:set organization?` printed `organization=machine`.
- `za` folded a group locally. Afterwards the CLI still showed `organizationMode` as `machine` and `collapsedMachines` as `[]`. Nothing was written, and the captured files in `/tmp/live` were deleted.

```
┃▾ bazzoozza-pc                       7┃
┃ ⠋ l2_fork_fary_tail                7m┃
┃ ≋ Rust TUI for project            39m┃
┃   Настройка doom emacs            15h┃
┃   ...                                ┃
┃▾ aleksandr-dolgov                   4┃
┃   Doom emacs                      14h┃
┃   Групповые пины                  21h┃
┃   Rebase main here                 1d┃
┃   Review MRA 1236 and 1309         2d┃
 http://127.0.0.1:38886  ● connected  read-only  *threads*   2/13  <N>
Read-only mode: cannot change thread list preferences
```

**Still not done**
- If the first preference load fails, it is only retried after a reconnect; until then the defaults (chronological) apply.
- Archived threads are re-fetched on every sidebar update (one request at a time, never overlapping) rather than when archive events arrive.
- Chains of child threads deeper than 64 levels are cut off; the web list has no limit.
- When only archived threads are shown, the sidebar shows the groups plus a "Loading archived threads…" row instead of the web's loading skeleton.
- Title sorting is case-insensitive rather than locale-aware, and untitled threads sort as "Untitled thread" rather than by short id.
- Still from the original report: drag and drop, creating or editing sections, hiding or reordering groups, row action buttons and provider icons.
- Untracked dotfiles appeared at the repo root (`.bashrc`, `.zshrc`, `.idea`, `.mcp.json`, and others). I did not create them and left them out of the commit.
