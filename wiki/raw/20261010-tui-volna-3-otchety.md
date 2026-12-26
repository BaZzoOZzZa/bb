| | |
|---|---|
| **Откуда** | результат workflow wtyy38c61 (bb thread thr_s5c5qm3src) |
| **Получен** | 2026-10-10 |
| **Кем опубликован** | агенты реализации и ревью workflow Claude Code |
| **Редакция** | волна 3: E9–E17 + ревью |
| **Язык** | отчёты агентов — английский, планы — русский |

## E9-palette

The command palette, thread search, project switcher, quick open and plugin commands are built and committed on `tui-rs` as 7496fced4. `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` (with and without `--all-features`) and `cargo test` are all green.

**Built**
- **Keys:**
  - `C-k` (or `:`) opens the command palette.
  - `C-p` opens quick open.
  - `f` opens thread search.
  - `P` opens the project switcher.
  - `C-k` and `C-p` also work from the composer, the request panel and the new-thread form.
- **Command IDs:** the palette keys use the web IDs `palette.open`, `file.quickOpen` and `thread.search`, so server keybinding overrides rebind them. `thread.search` now belongs to the new thread search; `/` is still the sidebar filter but no longer has an app command ID.
- **Fuzzy matching:** a port of `packages/fuzzy-match` on nucleo-matcher, covering both text and path ranking, with that package's test cases ported.
- **Command palette:** lists every TUI command grouped like the web palette, with its bound keys, plus plugin CLI commands from `/plugins/contributions`. Ties go to recently run commands, which come first when the query is empty. Recents are saved in `$XDG_STATE_HOME/bb-tui/palette-recents.json`.
- **Thread search:** shows the 20 most recent threads when the query is empty. Otherwise it merges local title and project-name matches with `/threads/search` results (150 ms debounce). It includes an Archived group and an excerpt around the match.
- **Project switcher:** Enter expands that project in the sidebar and selects it.
- **Quick open:** searches the files of the open or selected thread's environment, or the project's files if there is no environment (120 ms debounce). The previous request is cancelled, and older results are re-ranked locally until the new ones arrive. Enter previews the file with syntax highlighting.
- **Plugin commands:** choosing one opens an argument line prefilled from its usage (quotes work like a shell). It runs `POST /plugins/:id/cli` with the thread and project as context. Output goes to a scrollable pane: `j`/`k` scroll, `h`/`l` pan, `y` copies, `o` opens a previewed file, `Esc` closes. `--read-only` refuses to run them.

**Files** (under `/home/bazzoozza/work/tui/bb/apps/tui/`)
- New: `crates/bb-tui/src/fuzzy.rs`, `palette.rs`, `palette_ui.rs`, `crates/bb-tui/tests/palette.rs`
- Changed: `crates/bb-tui/src/{app,keymap,api,runtime,platform,ui,lib}.rs`, `crates/bb-tui/tests/{runtime,live}.rs`, `tests/support/mod.rs`, `README.md` (new section "Command palette and search")

**Tests**
- Unit tests: the fuzzy matching port (11), plus parsing of plugin usage and arguments, offset and highlight conversion, excerpts, ranking and recents, thread-search merging, saved recents and rendering helpers.
- 11 integration tests against the fake backend, one per mode, plus:
  - stale results being ignored
  - keybinding overrides
  - read-only refusal
- One runtime test: only the last thread-search query reaches the server, and a plugin command runs through the API.
- Live read-only test `renders_live_palette_read_only`, run against 127.0.0.1:38886. It loaded 57 plugin commands, ran a thread search, searched an environment's files and previewed one (2324 lines). It only sends GET requests and never runs plugin commands. Nothing was saved to disk; my temp files were deleted.

**Gaps**
- Not built from the web palette: the settings and plugin-page entries, the archived-thread recents list, sorting threads by date, and the thread-view submenu.
- Plugin commands are sent without a working directory, so arguments that use relative paths (for example `--write-env`) resolve on the server side.
- `o` in a file preview only works once the thread's workspace path is known. When you quick-open from a sidebar thread that was never opened, the path is unknown and `o` is unavailable.
- `cargo fmt` also rewrote formatting in some existing files.
- Untracked dotfiles (`.bashrc`, `.gitconfig`, …) appeared in the repository root during the session. I did not create them and did not commit them.

## E10-mentions

Mentions, `/`/`$` command completion and attachments now work in the bb-tui composer and in the new-thread prompt. Committed on `tui-rs` as 03964a038. `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` (with and without `--all-features`) and `cargo test` all pass (511 tests). A read-only live test against 127.0.0.1:38886 also passed. One gap: chips show their serialized text, not the label the web pill shows.

**Built**
- **Triggers:**
  - `@` searches workspace files and folders, thread-storage files, threads, projects, sections and plugin items.
  - `#`, `$`, `!`, `~` search only the plugins that registered that trigger.
  - `/` and `$` list provider commands and skills, plus the provider's plan/goal actions; `$` shows skills only.
  - Trigger detection, ranking and grouping are ports of `client-core/src/prompt/mentions/*` and the web suggestion builders.
- **Popup:** groups like the web menu. `↑`/`↓` or `C-n`/`C-p` move, `Enter`/`Tab` insert, `Esc` dismisses until the cursor leaves the trigger. Path and plugin searches wait 120 ms and cancel the previous request. A `/` that matches no command stays plain text, and `Enter` still sends when the popup has no rows.
- **Chips:** inserted mentions are highlighted, the cursor jumps over them, and `Backspace`, `Delete` or any edit that touches one removes the whole chip. This includes word-delete and cut, because each edit is compared with the previous text. Ranges are stored in UTF-16 units and survive send, prompt history, queued edits and drafts.
- **UTF-16 check:** the expected offsets were computed with node's `String.length` (the editor's units) for 8 prefixes × 5 serialized forms: Cyrillic, emoji, ZWJ family, flag, combining mark, CJK. That matrix round-trips through send, history and drafts. This is a comparison with JS string lengths, not with TipTap itself.
- **Attachments:**
  - `C-o` (or `:attach` alone, or the palette's "Attach file") opens a path prompt with `Tab` completion.
  - `:attach <paths…>` as the whole draft attaches directly; quote paths with spaces.
  - Pasting text that is only existing file paths (absolute, `~/`, `file://`, quoted or escaped) uploads them instead of inserting text.
  - Uploads go through multipart `POST /projects/:id/attachments`; the 35 MB limit is checked before reading the file.
  - Attachments show as chips above the editor, with uploads in progress shown as `… name`. `M-a` lists them, and `d`/`x`/`Del` removes one.
  - `--read-only` refuses uploads.
- **Drafts:** keep mentions and attachments in the web draft format. Mentions that are invalid or overlap are dropped on load.
- **Live check:** in a thread with an environment, typing "Привет 😀 @Груп" offered a thread, and inserting it gave range 10..32. `/` listed 40 commands, and the Taskboard plugin's `@`/`#` triggers were picked up. Only GETs were sent, and the captured logs are deleted.

**Files** (under `/home/bazzoozza/work/tui/bb/apps/tui/`)
- New: `crates/bb-tui/src/chips.rs`, `mentions.rs`, `typeahead.rs`, `typeahead_ui.rs`, `attach.rs`, `crates/bb-tui/tests/mentions.rs`
- Changed: `crates/bb-tui/src/{api,app,compose,composer,composer_ui,keymap,lib,new_thread,new_thread_ui,palette,prompt,runtime,ui}.rs`, `crates/bb-tui/tests/{live.rs,support/mod.rs}`, `README.md`

**Tests**
- Unit tests for UTF-16 conversion, edit reconciliation, cursor snapping, trigger detection, ranking, path, thread and command ordering, plugin triggers, paste parsing, `:attach` parsing and path completion.
- 17 integration tests in `tests/mentions.rs` covering the flows above, the new-thread prompt, chip rendering, and file reading and type detection in the runtime.
- New ignored live test `renders_live_mentions_read_only`. It panics on any change, upload or external open.

**Gaps**
- **Chip text:** chips show their serialized text (`@thread:thr_…`), not the label the web pill shows.
- **Undo:** undo after deleting a chip brings the text back but not the chip.
- **Mention sources:**
  - Thread mentions come from the sidebar threads, not the web's full thread query.
  - Thread-title alias resolution isn't ported.
  - The sources' loading and error states are simplified.
- **Not built:**
  - Image previews of attachments.
  - Turning pasted thread links into mentions.
  - Dragging threads into the composer.
  - Loading more commands page by page.
- **Command list refresh:** the command list is fetched once per project, provider and environment and not refreshed after that.
- **File type:** comes from a small extension table rather than the `mime_guess` crate. The server only uses it to decide image vs file.

## E11-right-panel

The right panel is in and committed on `tui-rs` as 24fc5332a. It has three tabs (Info, Diff, File) plus git actions behind a confirmation dialog. `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` (with and without `--all-features`) and `cargo test` all pass: 530 tests, 0 failed, 10 ignored (the live tests).

One gap against the task: the server's actions API has no "commit with a message", push or create-PR action. I built the four actions it does have:
- **Commit:** the server stages everything and writes the message itself.
- **Mark PR ready.**
- **Convert PR to draft.**
- **Merge PR**, with squash, merge or rebase.

**Built**
- **Keys:** `i` shows or hides the panel, `D` opens it on the Diff tab, `>`/`<` switch tabs and `Z` maximizes it. Inside the panel, `1`/`2`/`3` pick a tab, `r` reloads and `Esc` steps back. The keys use the web command IDs (`diff.toggle`, `panel.nextTab`, `panel.previousTab`, `panel.fullScreen.toggle`), so server keybinding overrides rebind them.
- **Info** ports `ThreadMetadataContent`:
  - Thread details: status, project, environment, machine (with an offline marker), directory, branch or detached HEAD, merge base and how far ahead/behind, the PR's state and next step.
  - Execution details: provider, model and reasoning level, context usage, created and updated times.
  - Lists: commits ahead of the merge base, the files they changed, and uncommitted files with line counts. `Enter` on a commit opens its diff; on a file it reveals the file in the diff.
  - If the environment has no merge base, the status is fetched again against the default branch.
- **Diff:**
  - Scopes are all changes, committed, uncommitted, or one commit, following the web selector rules; `s`/`S` cycle them.
  - With more than 10 files, every file starts collapsed.
  - Patches load lazily: the server's inline patches first, then only expanded "auto" files near the viewport, at most 50 paths per request. Large files load on `Enter`; files over 20,000 changed lines are never fetched.
  - Only visible rows are rendered, with syntax highlighting, old/new line numbers and tinted `+`/`-` lines.
  - `n`/`N` move between hunks, `]`/`[` between files, `a` folds all, `h`/`l` scroll sideways.
- **File preview** comes from `diff/file` at the selected line. `e` suspends the TUI and opens `$VISUAL`/`$EDITOR` at that line, then redraws; this only works when the workspace path exists on this machine.
- **Git actions:** `C`, `M`, `R`, `W`, also listed in the command palette. Each needs confirmation; afterwards status and PR are reloaded. `--read-only` refuses them.
- The panel reloads when the server reports a work-status or git-refs change for the environment.

**Live check (read-only):** `renders_live_panel_read_only` passed against 127.0.0.1:38886. It went through the Info, Diff and preview of 5–8 threads, including file lists of 141, 174 and 279 files and a non-git environment. It only sends GET requests and refuses mutations or the editor. The 136-file file list came back in about 64 ms and a frame renders in about 5 ms. My probe captures in `$TMPDIR` are deleted and none were committed.

**Files** (under `/home/bazzoozza/work/tui/bb/apps/tui/`)
- New: `crates/bb-tui/src/git_diff.rs`, `crates/bb-tui/src/panel.rs`, `crates/bb-tui/src/panel_ui.rs`, `crates/bb-tui/tests/panel.rs`
- Changed: `crates/bb-tui/src/{api,app,keymap,lib,main,palette,palette_ui,platform,runtime,ui}.rs`, `crates/bb-tui/tests/{app,live,support/mod}.rs`, `README.md`

**Tests:** 13 integration tests in `tests/panel.rs` cover the Info contents, the merge-base re-fetch, lazy patch loading near the viewport, on-demand and too-large files, scope cycling, commit to diff, file to diff, preview and editor line, confirmations and merge method, read-only refusal, refresh on environment change with stale responses dropped, and diff keys not falling through to thread commands (such as archive) while the diff loads. There are 5 unit tests for the diff model and 1 for the editor command.

**Gaps**
- **Batch patch request untested live:** it is a POST that changes nothing, but the live test skips it to stay GET-only, so only the fake-backend tests cover it.
- **No cost in Info:** the server does not report cost.
- **Not built:**
  - picking another merge base branch
  - the diff file filter
  - expanding context around hunks
  - image previews
  - forks and thread-storage sections in Info

## E12-notifications

E12 (notifications) is built and committed on `tui-rs` as a7d49f4b9. `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` (with and without `--all-features`) and `cargo test` all pass: 554 passed, 0 failed, 11 ignored (the live tests). A new read-only live test and a short `--read-only` run against 127.0.0.1:38886 both worked; the run only read data and pressed `q`. Temporary configs and captures were deleted.

**Built**
- **What triggers a notification:** the TUI compares each thread-list update with the previous one. It notifies when a thread gets a pending request, when its status becomes `error`, or when a top-level thread goes from running to `idle`.
- **Rules ported from the push-notifications plugin:**
  - Events on one thread are merged for 2 seconds, and only the most important is shown (needs input, then error, then finished).
  - Nothing is shown if the thread was read in the meantime, or if it is archived, deleted or hidden.
  - "Needs input" fetches `GET /threads/:id/interactions` to describe the request (e.g. `Approve command: …`); the other kinds use the plugin's fallback texts.
  - Titles are cut to 80 characters and bodies to 180.
- **Focused thread:** no notification for the thread you have open while the terminal has focus. Focus comes from terminal focus reporting (`CSI ? 1004`); terminals that don't report it count as focused. Focus reporting is turned off while `$EDITOR` runs.
- **Plugin signals:** `plugin-signal` messages from push-notifications on channel `notification` are now passed into the app. They are dropped if the ID was already seen, if no channel is listed, if it's the focused thread, or if the TUI handled that thread in the last 30 seconds (even when it chose not to show it). Test notifications with no thread are still shown.
- **Delivery:**
  - an in-app toast, with a new yellow level for "needs input";
  - the terminal bell;
  - a desktop notification via OSC 9, OSC 777, or `notify-rust` behind the `notifications` feature, wrapped for tmux when `TMUX` is set.
  - With the default `desktop_when = "unfocused"`, desktop notifications are sent only while the terminal is unfocused.
- **Notification center:** `!` (or "Show notifications" in the palette) opens a list, newest first, and marks everything read. `j`/`k` move, `Enter` opens the thread (focusing the request panel if it's waiting), `d`/`x`/`Del` delete one, `C` clears all, `Esc` closes. Opening a thread also marks its notifications read.
- **Badges:** the status bar shows `! N new` for unread notifications. It shows `⚑` alone when `/system/attention` reports attention but no listed thread needs it. As an option, the terminal title shows `bb`, `(N) bb` or `● bb`, and the previous title is restored on exit.
- **Settings file:** `~/.config/bb-tui/config.toml`, or `--config` / `BB_TUI_CONFIG`.
  - The `toml` crate isn't in the offline cache, so the file is parsed with `toml_edit` (parse feature only), which was already in the lockfile.
  - It holds `submit_key` (the CLI flag and env var override it), `theme` (the syntax highlighting theme, checked against the available themes) and a `[notifications]` table.
  - Unknown keys and bad values show as toasts at startup and fall back to defaults.
  - `bb-tui config` prints the file path, any warnings and the effective settings.
- **Fix to existing code:** the first store snapshot's effects used to be thrown away in `run`; they are now dispatched, which the title needed.

**Files** (under `/home/bazzoozza/work/tui/bb/apps/tui/`)
- New: `crates/bb-tui/src/config.rs`, `crates/bb-tui/src/notifications.rs`, `crates/bb-tui/src/notifications_ui.rs`, `crates/bb-tui/tests/notifications.rs`
- Changed: `crates/bb-tui/src/{app,api,runtime,platform,main,startup,highlight,keymap,palette,interact,ui,lib}.rs`, `crates/bb-tui/tests/{live.rs,support/mod.rs}`, `Cargo.toml`, `Cargo.lock`, `crates/bb-tui/Cargo.toml`, `README.md` (new "Notifications" and "Settings file" sections)

**Tests**
- Unit tests for settings parsing, warnings, round-trip and desktop auto-detection; request descriptions; truncation; priority; desktop gating by focus; escape-sequence output, including tmux wrapping and stripping control characters.
- `tests/notifications.rs` (13 tests) covers:
  - background completion after the 2-second wait (bell, OSC 9, toast, status badge);
  - the focused thread staying silent until the terminal loses focus;
  - reading the thread elsewhere cancelling the notification;
  - "needs input" outranking completion and fetching the request text;
  - errors and disabled kinds;
  - archived threads and the first load being ignored;
  - plugin-signal dedupe;
  - every key in the notification center;
  - the terminal title;
  - an end-to-end event loop with plugin signals, the interactions fetch and the mock platform's alerts;
  - realtime filtering;
  - a skipped local notification also suppressing the plugin's copy.
- Live test `renders_live_notifications_read_only` (GET only): simulates a completion on a local copy of real data. The server had no waiting threads, so describing real pending requests wasn't exercised.

**Gaps**
- No real notification was triggered end to end, because that would need mutations on the live server. The plugin-signal path is tested with a fake backend only.
- `auto` terminal detection is a heuristic. In particular, kitty is assumed to support OSC 9, and that wasn't checked. Unknown terminals get the bell only.
- Notifications are not kept between sessions.
- The "finished" body is the plugin's fallback text, not the last assistant message (background threads have no timeline loaded).
- A second request on a thread that is already waiting doesn't notify again, because detection only sees the "has a pending request" flag turn on.
- `theme` only sets the syntax highlighting theme; there are no UI colour themes.
- `docs/cli-guide-and-skill.md` and the other repo-wide discoverable surfaces were not updated, because the task limited changes to `apps/tui`.
- Untracked dotfiles (`.bashrc`, `.idea`, `.mcp.json`, …) are showing up at the repository root. I didn't create them and left them out of the commit.

## E13-terminal

Terminals are built and committed on `tui-rs` as dd075807f. `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` (with and without `--all-features`) and `cargo test` all pass: 567 passed, 0 failed, 12 ignored (the live tests). Only `apps/tui` changed.

**Live server check**
- The live server has no terminals at all (I checked the thread, environment and host lists). So against it I only verified listing and the empty state. Attaching, input, reconnect and fullscreen are covered by the mock-socket tests only.
- A new ignored live test passed. It lists a real thread's terminals in `--read-only` and renders "No terminals for this thread".
- A short scripted `--read-only` run of the binary (Enter, `T`, `q`) showed the Terminal tab and its loading text. It sent only GET requests and never opened a terminal socket. The captured files were deleted.

**Built**
- **Terminal tab:** `T` (the web `terminal.open` ID) opens a 4th right-panel tab. It lists the thread's terminals plus the environment's terminals that belong to no thread, merged, with exited ones hidden. The selected terminal attaches over the websocket with `TerminalConnection`.
- **Rendering:** the `vt100` screen is drawn straight into the ratatui buffer: indexed and RGB colours, bold, dim, italic, underline, inverse, wide characters, the cursor, the program's window title, and 2,000 lines of scrollback.
- **Typing:** while the tab is focused, keys go to the terminal. Cursor keys follow the program's cursor mode, plus Ctrl and Alt combinations, F1–F12, and paste (bracketed when the program asks for it). `Ctrl-\` stops typing; `Shift-PgUp`/`Shift-PgDn` scroll back.
- **Other keys** (after `Ctrl-\`): `Enter`/`i` type again, `n` new terminal, `x` close after a confirm, `[`/`]` switch, `A` fullscreen, `j`/`k`/`PgUp`/`g`/`G` scroll, `y` copy the screen.
- **Resize:** the panel size is sent whenever it changes. The screen follows the size the server reports, because only the most recently attached client may resize a terminal.
- **Flow control:** each output chunk is acknowledged only after it has been parsed. A hidden tab tells the server it is not visible, so it never holds up the shell.
- **Reconnect and replay:** a dropped socket reconnects from the next unseen output and the server replays from there. Switching terminals keeps each screen and resumes it the same way. If the server no longer has the missing output, the screen is cleared with a notice, as in the web app. Opening another thread closes the sockets.
- **Fullscreen attach:** `A` (or the palette) suspends the TUI like `bb terminal attach`. It repaints the current screen, sends raw stdin bytes, writes output straight to stdout and passes on window size changes. `Ctrl-\` or `Ctrl-B d` detaches, then the modes the program set are reset and the TUI redraws.
- **`--read-only`:** lists and watches terminals, but never types, resizes, creates or closes them.

**Files** (under `/home/bazzoozza/work/tui/bb/apps/tui/`)
- New: `crates/bb-tui/src/{terminal,terminal_input,terminal_ui}.rs`, `crates/bb-tui/tests/terminal.rs`, `crates/bb-tui/tests/support/ws.rs` (mock websocket server)
- Changed: `crates/bb-tui/src/{api,app,keymap,palette,panel,panel_ui,platform,runtime,ui,lib}.rs`, `crates/bb-tui/tests/{app,live}.rs`, `crates/bb-tui/tests/support/mod.rs`, `README.md` (new Terminals section), `Cargo.toml`, `crates/bb-tui/Cargo.toml`, `Cargo.lock`
- Dependencies: `rustix` (unix only, already in the lockfile) reads stdin during fullscreen; `tokio-tungstenite` is now a test dependency.

**Tests** (13 new)
- Key encoding, paste and detach-chord unit tests.
- Nine integration tests with the fake backend: listing and attaching, rendered colours and attributes, typing and the escape chord, resize, read-only refusals, reconnect gaps and stale connections, exit, scrollback, create/close/switch with replay offsets, and hiding the tab.
- One runtime test against a mock websocket server covers acks, typed input, a dropped socket reconnecting from the right point, and fullscreen (raw input, raw output, resize, detach, mode reset).
- Two existing `tests/app.rs` assertions changed because of the 4th tab and the longer help list.

**Gaps**
- Not built: mouse reporting to the program, mouse selection, opening links printed in the terminal, renaming and restarting terminals, and machine terminals or environment terminals outside a thread.
- Global `A` and `Alt-T` bindings were dropped because the help overlay overflowed at 100×40. "New terminal" and "Attach fullscreen" are in the palette, and `A`/`n` work inside the tab.
- The panel's tab bar cuts off "4 Terminal" when the panel is narrow (Info width).

## E14-settings

The settings view (E14) is built and committed on `tui-rs` as d63af9f3d. `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` (with and without `--all-features`) and `cargo test` all pass: 583 passed, 0 failed, 13 ignored (the live tests). Only `apps/tui` changed.

**Live server check**
- A new ignored live test, `renders_live_settings_read_only`, ran against 127.0.0.1:38886 in `--read-only` and passed. It goes through every section and opens one machine and one plugin. It panics if any change request is attempted, and it checks that Space on a General toggle is refused.
- It only sent GET requests. Real data was printed to the terminal only. The probe JSON in `$TMPDIR` has been deleted.
- I did not run the binary itself; the live test drives the same code through the real client.

**Built**
- **Opening it:** `,` (the web `settings.open` ID, so server keybinding overrides rebind it) or "Open settings" in the palette. The palette also has one entry per section. Running any other command from the palette closes settings first. `--read-only` refuses every change with a toast and sends nothing.
- **General:**
  - Shows server URL, bb version (plus the upgrade command when an update is out), data directory and server machine.
  - Toggles: follow-up behaviour, Git changes, archive confirmation, history after a context clear, streamer mode, usage data and diagnostic events. A toggle only appears if the server's settings contain that key.
  - Text fields: new branch prefix (validated with a port of `isValidGitBranchName`, max 64 characters) and machine server URL (must be http(s) without credentials).
  - Saving sends the whole settings object with the one change merged in, as the web app does.
- **Providers:** list from the provider catalog with Default / Unavailable / Disabled badges. `Space` enables or disables, `d` sets the default, `c` toggles collapsing finished turns, `Enter` lists the provider's models, and "Allow faster service tiers" toggles.
- **Keyboard:** every command with its keys and web command ID, filterable with `/`. `Enter` runs the command; it does not rebind.
- **Projects:** list with remote, how many machines have a checkout, and thread count. The detail view shows name, remote, ID, created date, checkouts per machine and thread defaults. `r` renames, `D` deletes after a confirm.
- **Machines:** list with online/offline, server, lifecycle and needs-update badges, plus last seen. The detail view shows the permission limit (changed through a picker), update state, projects with a checkout there, and installed provider CLI versions (fetched only while the machine is online). `r` renames.
- **Installed plugins:**
  - `Space` enables or disables.
  - The detail view builds a settings form from the plugin's setting descriptors, in the server's field order:
    - boolean toggles;
    - select and project fields use a picker;
    - numbers must be finite;
    - multiline strings are edited on one line with `\n` escapes;
    - secrets are masked, an empty input keeps the stored value, and they are redacted from debug output;
    - unknown types are read-only.
  - A value the plugin rejects shows its error under the field.
- **Archived threads:** pages of 50 grouped by project, with a `child` badge. `t` cycles all/root/child, `p` cycles the project, `/` searches the loaded titles. "Load more" fetches the next page. `Enter` opens the thread, `u` unarchives, `D`/`x`/`Del` deletes; the confirm shows the child-thread count and sends `childThreadsConfirmed`.
- Rows show `[saving…]` until the server answers, and a second change to the same row waits. `C-r` reloads the section and `C-k` opens the palette.

**Files**
- New: `crates/bb-tui/src/settings.rs`, `settings_form.rs`, `settings_ui.rs`, `crates/bb-tui/tests/settings.rs`.
- Changed:
  - `crates/bb-tui/src/{app,api,keymap,palette,runtime,ui,lib}.rs`
  - `crates/bb-tui/tests/{support/mod.rs,live.rs,app.rs}`
  - `crates/bb-client/src/api.rs`
  - `crates/bb-wire/src/{system,environment,plugin,routes}.rs` and `crates/bb-wire/tests/fixtures.rs`
  - `README.md` (new "Server settings" section).
- The wire changes add the provider catalog and enable request, host rename / permission limit / provider CLI status, and new routes. Plugin setting schemas now keep the server's order instead of sorting by key.
- In `tests/app.rs` I raised the help overlay test from 40 to 44 rows: the new `,` binding added one help entry, which pushed the overlay into three columns at 40 rows.

**Tests**
- 14 new tests in `tests/settings.rs` against a fake backend, plus 2 wire parsing tests and the live test.
- All changes were tested against the fake backend only. The tests cover the whole-object save, validation errors, read-only refusal, each section's changes, paging and filters, the plugin form (including secret redaction and plugin rejection), and palette behaviour.

**Gaps**
- Projects have no archive on the server, so the project view offers delete, as the web app does.
- Not built:
  - the other web sections (appearance, AI services, browser, files, mobile, environment variables, updates, marketplaces, experiments, community);
  - reordering providers;
  - adding checkouts on other machines;
  - removing, suspending or resuming machines, and retrying updates;
  - installing and updating plugins;
  - rebinding keys.
- Archived search only filters the titles already loaded; it does not call `/threads/search`.
- "Needs update" on a machine means it is disconnected and the server once rejected its protocol version. The TUI cannot compare against the server's own protocol version.

## E15-automations

The automations view and split panes are built and committed on `tui-rs` as 3bccdc6d9. `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` (with and without `--all-features`) and `cargo test` all pass: 607 passed, 0 failed, 13 ignored (the live tests). Only `apps/tui` changed.

**Live server check**
- The live server has 0 automations. Against it I only saw the overview call work and the empty list render; details, run history and the form are covered by fake-backend tests only.
- A short `--read-only` run of the binary in a private tmux opened the automations view, then split two real threads side by side. Both panes showed their timelines and `M-h` switched focus.
- The binary loads automations with `POST /plugins/automations/rpc/automations_overview`. That method only reads, but it is a POST, not a GET. Nothing was changed and no terminals or threads were created.
- I added no live test that calls the plugin, because it would also send POST requests.
- Captured screens and the temporary state, config and cache folders were deleted.

**Automations**
- **Opening it:** `A`, or "Open automations" / "New automation" in the palette. Running any other command from the palette closes it.
- **List:** sorted by name, with a status glyph, project, schedule (a port of the web formatter, e.g. `9AM Mon-Fri`), next run or one-shot state, and paused/script/needs-prompt/invalid badges. `/` filters, `R` or `C-r` reloads.
- **Detail:** schedule, last run, run count and the last run's thread; for agents provider, model, reasoning, permission, environment, target thread and prompt; for scripts interpreter, timeout, working directory and script; the last error. Run history loads in pages (`m` for more), and `Enter` on a run opens its thread.
- **Actions:** `Space` pause/resume (finished or expired one-time runs can't be toggled), `r` run now, `e` edit, `d` delete after a confirm, `n` new.
- **Form:** name, project, recurring cron with timezone or one time, prompt, provider, model, reasoning, permission mode, environment (project default, new worktree, or reuse an environment from one of the project's threads) and start paused.
  - The cron is checked field by field and its schedule is shown next to it.
  - One-time runs accept `YYYY-MM-DD HH:MM`, an ISO time or a delay like `2h`.
  - Provider and model are prefilled from the project's defaults.
  - Editing sends only the fields you changed; saving with no changes sends nothing.
- **Live refresh:** the plugin's `automations` signals refetch the list, the open automation, and its run history on run changes. Refetches are merged while one is in flight.
- **`--read-only`:** every change is refused with a toast and nothing is sent.

**Split panes**
- `V` opens the thread selected in the sidebar to the right of the focused pane, up to 4 panes.
- `M-h`/`M-l` (or `M-←`/`M-→`) move focus between panes. `Tab` cycles through each pane and its composer. `X` closes a pane, `M-z` shows only the focused one. These use the web IDs `pane.focus.left`, `pane.focus.right`, `pane.close`, `pane.maximize.toggle` and `pane.focus.1`–`4`, so server keybinding overrides rebind them.
- Opening a thread from anywhere replaces the focused pane, or focuses the pane that already shows it.
- Panes that aren't focused stay live: the TUI keeps watching every pane's thread. Their composer is shown but inactive, and a waiting request shows a one-line notice.

**Files** (under `/home/bazzoozza/work/tui/bb/apps/tui/`)
- New: `crates/bb-tui/src/{automation_data,automations,automations_ui,split}.rs`, `crates/bb-tui/tests/{automations,split}.rs`
- Changed: `crates/bb-tui/src/{api,app,keymap,palette,runtime,ui,composer_ui,lib}.rs`, `crates/bb-tui/tests/support/mod.rs`, `crates/bb-tui/Cargo.toml` (adds `serde` from the workspace), `Cargo.lock`, `README.md`

**Tests**
- 11 automations tests against a fake plugin: rendering, pause/resume/run, delete, create, one-time runs, edit, signals, read-only, failures and unreadable entries, palette entries.
- 8 split tests, including a runtime test that the store keeps every pane's thread watched.
- Unit tests for the schedule formatter (the web cases), cron checking, run-time parsing, one-time status labels and environment labels.

**Gaps**
- **Automations:** no creating script automations or editing a script's body, interpreter, timeout or working directory. No picking a target thread or a workspace path, no service tiers, no status/project filters or sort modes. Run output shows only its last line, and the web's "create via chat" shortcut is missing.
- **Split panes:** vertical only, at most 4. The server's `thread-open` request with a split is not handled. The sidebar doesn't mark which threads are in panes.

## E17-polish

All seven E17 polish items are built and committed on `tui-rs` as d0e8616d7. `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` (with and without `--all-features`) and `cargo test` all pass: 623 passed, 0 failed, 14 ignored (the live tests). Only `apps/tui` changed. The repo-wide doc surfaces planned for E17 (`docs/cli-guide-and-skill.md`, the bb-guide templates, SKILL.md) are outside `apps/tui`, so they were not touched.

**Live server check**
- `bb-tui --read-only doctor` against 127.0.0.1:38886 passed every check: health, version 0.45.0 and the websocket upgrade. The new ignored test `doctor_live_read_only` also passed.
- I ran the binary briefly with `--read-only` in a private tmux and pressed only `q`. The sidebar showed the duplicate names told apart, for example `doom (bazzoozza/.config/doom)` and `doom (aleksandr.dolgov/.config/doom)`.
- Only GET requests and one websocket upgrade were sent. Screens were printed to the terminal only; logs and temp files were deleted.

**Built**
- **(a) Deny / plan feedback:** the web banner sends only the decision, so the TUI now does the same. The `r`/`f` reason input and the steer message sent after a denial are removed.
- **(b) Duplicate project names:** a name that appears more than once gets a suffix: the remote's `owner/repo`, else the shortest path tail that is unique, else a short id. The web app doesn't do this at all, so this is the path-tail fallback you suggested. It applies in the sidebar, project switcher, thread search, new-thread form and automations form.
- **(b) Empty projects:** the Personal group is hidden while it has no threads unless there are no other projects, as in the web list. Empty projects stay listed and show `no threads`.
- **(c) Mouse:**
  - Clicking a sidebar thread opens it; clicking a project header folds it.
  - Clicking the timeline focuses that pane (or split pane) and selects the row.
  - Clicking the composer, request panel or right panel focuses it.
  - The wheel moves the sidebar selection, scrolls the timeline (stops following new output, resumes at the end), scrolls the right panel and terminal scrollback, and moves the selection in the palette, settings and dialogs.
  - It's on by default; `mouse = false` in the config or `--no-mouse` turns it off. It is released while `$EDITOR` runs and during fullscreen attach.
- **(d) Cancel key:** the help overlay said `C-x` but the plugin request footer said `x`. It is now `C-x` everywhere and the bare `x` binding is gone. The help line now says that approvals and plan reviews can't be cancelled.
- **(e) Colors:**
  - `NO_COLOR` removes all colors; selections, toasts and banners stay visible as reverse video.
  - `appearance = auto|dark|light` (also `--appearance`) picks the scheme. `auto` reads `COLORFGBG`; in light mode text and diff colors are swapped and the syntax theme defaults to `InspiredGitHub`.
- **(f) README:** rewritten with all the sections you listed, plus a feature-by-feature comparison with the web app. The default key table was generated from the code. It also states that denials send only the decision.
- **(g) `bb-tui doctor`:** prints how the server URL was found and which source won, then checks `GET /health`, `GET /system/version` and the realtime websocket (opened and closed without subscribing). It also prints the config file, saved profiles, colors and mouse setting, and exits with status 1 if a check fails.

**Tests**
- New: `tests/mouse.rs` (7) and `tests/doctor.rs` (3, against a small local server, checking that only GET requests are sent).
- Unit tests for the theme, the project-name suffixes and the Personal group, plus new config keys.
- Updated tests that assumed the empty Personal group was shown or used the old deny/feedback keys.

**Files**
- New: `crates/bb-tui/src/doctor.rs`, `mouse.rs`, `theme.rs`, `tests/doctor.rs`, `tests/mouse.rs`
- Changed: `crates/bb-client/src/{lib,realtime}.rs` (new `probe_realtime`), `crates/bb-tui/src/{app,automations,compose,config,interact,interaction_ui,keymap,lib,main,new_thread,palette,platform,runtime,sidebar,startup,timeline,ui}.rs`, `tests/{app,interaction,live}.rs`, `README.md`

**Gaps**
- Light background detection only reads `COLORFGBG`; it does not ask the terminal (OSC 11). Terminals that don't set it need `--appearance light`.
- In split panes the mouse only scrolls and focuses panes; it does not resize them. Mouse events are not passed through to programs running in a terminal.
- A saved "active" profile is still not picked automatically at startup; you need `--profile` or `BB_TUI_PROFILE`. The README says so.
- Sidebar sections and the web's other ways of organizing the list are still not built.

## review

Review of wave 3 is done. I found and fixed nine problems, with no crashes in the live run, and committed the fixes on `tui-rs` as e1ca5db80. Only `apps/tui` changed. `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` (with and without `--all-features`) are clean, and `cargo test` passed 626, failed 0, with 14 ignored (the live tests). There are no code comments.

**Fixed**
1. **Mention offsets on unusual whitespace:** the TUI trimmed the prompt with Rust's whitespace rules, but the web uses JavaScript's. Rust treats U+0085 as whitespace and not U+FEFF; JavaScript does the opposite. A prompt starting with U+FEFF would have sent shifted mention ranges. The TUI now trims the JavaScript way, in both the sent text and the inserted mention text. A new unit test checks the result against what node gives for `"\uFEFF\u3000@x\u0085"`.
2. **Mention popup:** projects with the same name showed as `doom` twice. The project rows and the thread rows' project names now use the same names as the sidebar, e.g. `doom (bazzoozza/.config/doom)`. The label sent to the server is still the plain name, as in the web app.
3. **`--no-mouse` / `mouse = false`:** mouse events were still handled; an injected click opened a thread. They are now dropped when the mouse is off.
4. **Layout at 100 columns with the Diff or Terminal tab open:** the timeline was squeezed to 18 columns. If the timeline would get less than 40 columns, the sidebar is now hidden until it gets focus, and the panel shrinks to fit. New test in `tests/panel.rs`.
5. **Settings:** `1`-`7` only switched sections from the section list, but settings opens with focus on a section's content. They now also work from a section's list. New test in `tests/settings.rs`.
6. **Small text fixes:** the project switcher said "1 threads"; it now says "1 thread". In `--read-only` the Terminal tab no longer says "Press n to start one".
7. **README:** updated for items 4 and 5.

**Checks that found nothing to fix**
- **Request payloads:** every new change request matches the server's schemas (field names, which fields are optional, HTTP method and path). That covers:
  - settings: general settings, provider on/off, machine rename and permission limit, plugin enable and settings, project rename and delete;
  - thread delete with `childThreadsConfirmed`;
  - git actions, terminal create and close, plugin commands, attachment upload;
  - all the automations calls.
- **Automation edits** send only the changed fields, and never combine edits of different kinds (agent, script, execution) in one call, as the plugin's schema requires.
- **Terminal flow control:** it matches the web transport: the same socket address, ignoring old output, gap handling, reconnect delays, heartbeat and input queue limit, and resending size and visibility after a reconnect. One difference: the TUI acknowledges every chunk instead of batching them. That only means more small messages; the server ignores repeated acknowledgements.
- **Live run** of the release binary in a private tmux, `--read-only`, against 127.0.0.1:38886: I went through the command palette, thread search, quick open, the project switcher, the mention popup (inserting and deleting a mention), the Info and Diff tabs (164 files, expanded, maximized), the Terminal tab (empty), every settings section (the read-only refusal works), the automations list and new form, the notifications list, two split panes with switching, window sizes 30×8, 60×15, 100×40 and 200×50, clicks and scrolling, and `--no-mouse`. It exited with status 0 and wrote nothing to stderr. I opened no external apps, created no terminals and changed nothing. Two requests in that run were reads sent as POST: the automations list and the batch diff request. The QA folder and logs are deleted.

**Remaining gaps**
- Mentions show their serialized text (`@thread:thr_…`) instead of the web's label, and undo doesn't bring a deleted mention back.
- Plugin commands are sent without a working directory.
- The server has no commit-with-message, push or create-PR action.
- Untested against the live server, because it has no data for them or they would need changes: terminal attach, automation details and the form, and a real notification.
- If the path search fails, the mention popup shows the server's raw error (an EPERM message for one remote machine), but only when nothing else matches.
- In `--read-only` the Terminal tab footer still lists `n new` and `x close`.
- The help files outside `apps/tui` (`docs/cli-guide-and-skill.md`, the bb-guide, SKILL.md) are not updated.
- The untracked dotfiles in the repository root (`.bashrc`, `.idea`, …) are still there and were not committed.

**Parity with the web UI**

| Feature area | Status |
|---|---|
| Sidebar and thread list | Mostly there; sidebar sections and the other ways of organizing the list are missing |
| Timeline | Done |
| Composer (send, queue, steer, stop, pickers, drafts) | Done |
| Mentions, `/` commands, attachments | Mostly there; mentions show serialized text, no image previews, no dragging threads in |
| Approvals and questions | Done (denials send only the decision, as on the web) |
| New thread | Done |
| Command palette, search, quick open, plugin commands | Mostly there; no settings or plugin-page entries |
| Right panel (Info, Diff, File) | Mostly there; no choosing the merge base, file filter or expanding context |
| Git actions | Only what the server offers (commit, PR ready/draft/merge) |
| Notifications | Done in the terminal (bell, OSC, native); not kept between sessions |
| Terminals | Mostly there; no mouse passthrough, rename or restart |
| Settings | Partial: 7 sections; no appearance, marketplaces or rebinding keys |
| Automations | Partial: agent automations only, not script ones |
| Split panes | Partial: side by side only, at most 4 |
| Mouse, colors, `doctor` | Done (light background detection only reads `COLORFGBG`) |
| Read-only safety | Done |

Changed files (under `/home/bazzoozza/work/tui/bb/apps/tui/`): `README.md`, `crates/bb-tui/src/{main,mentions,palette,prompt,settings,terminal_ui,typeahead_ui,ui}.rs`, `crates/bb-tui/tests/{panel,settings}.rs`.
