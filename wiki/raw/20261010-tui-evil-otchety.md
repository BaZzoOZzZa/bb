| | |
|---|---|
| **Откуда** | результат workflow wz9nl1vbx (bb thread thr_s5c5qm3src) |
| **Получен** | 2026-10-10 |
| **Кем опубликован** | агенты реализации и ревью workflow Claude Code |
| **Редакция** | evil/Doom-раскладка: спека, движок, композер, буферы, ex + ревью |
| **Язык** | отчёты агентов — английский, планы — русский |

## spec

I wrote the evil keymap spec and committed it on tui-rs as 9a4cf647a. Nothing was built or tested, because this step only adds docs. The README Keys section now links to the spec and says its tables still describe the current keymap until the new one is built.

**Files**
- `/home/bazzoozza/work/tui/bb/apps/tui/docs/keymap-evil.md` (new, 22 sections)
- `/home/bazzoozza/work/tui/bb/apps/tui/README.md` (link added)

**Inputs used**
- The whole current keymap: `keymap.rs` defaults, every `APP_COMMAND_IDS` mapping, and the view-local keys from the README and source (`panel.rs`, `terminal.rs`, `notifications.rs`, `palette.rs`, `new_thread.rs`, `interact.rs`, `typeahead.rs`).
- The user's Doom config, read only: `config.el`, `init.el`, `packages.el` and the `modules/aimacs` modules.

**What the spec defines**
- **Modes and modeline:** normal, insert, visual, visual-line, operator-pending, replace and command-line, shown as `<N>/<I>/<V>/<L>/<O>/<R>/<E>`, each with its own colour. The tag sits at the right end of the status bar, as in the user's mini-echo setup. The status bar also shows pending keys, as vim's showcmd does, and cursor shape follows the mode.
- **Doom concepts mapped to bb:** threads are buffers, split panes are windows, right-panel tabs are tabs (`gt`/`gT`), projects are workspaces, and the palette is `M-x`.
- **Leader map:** `SPC SPC`, `.`, `,`, `<`, `/`, `:`, `;`, `'`, `` ` ``, `1-4`, `x`, plus the groups `a b f g h m n o p q s t w TAB`. `SPC m` is the local leader for the focused thread, and `M-SPC` reaches the leader from any mode.
- **Windows:** `C-w` h/j/k/l, w/W, p, v/s, n, q/c, o, =, x/r, H/L and `{N}C-w w`.
- **Motions and navigation:** the full motion set, counts, `/ ? n N * #` search (smart-case regex with highlighting), local and global marks plus a jump list, `C-d/C-u/C-e/C-y`, `zz/zt/zb`, and folding with `TAB`, `za`, `zo/zc/zR/zM`.
- **Sidebar:** dired/treemacs-style keys: `R` rename, `dd`/`x` archive, `u` undo archive, `!` read, `+` pin, `o`/`O` new thread, `g/` filter, `gr` reload, visual-line batch actions.
- **Timeline:** a line-and-column cursor over the rendered text, with `]m`/`[m`, `]]`, `]e`, `gy` (copy the message source), `gx`, `gf` and text objects including `` i` ``/`` a` `` for code blocks and `im`/`am` for a whole message.
- **Composer:** the full editing subset you listed, including `R`, `U`, `gJ`, case operators and atomic mention chips.
  - Sending: `RET` in normal mode, `:w`, `C-c C-c`, `C-RET` or `M-RET`.
  - Steer is `C-c C-s`; stop the turn is `C-c C-k`.
  - `RET` in insert mode makes a newline by default.
- **Registers:** the usual set. Yanks also go to the system clipboard via OSC52, as Doom does.
- **Minibuffers (vertico-style):** `C-j/C-k`, `C-n/C-p`, `C-;` for actions on a candidate (embark), `SPC '` to reopen the last one.
- **Ex commands:** about 60 of them, plus `:set` options.
- **Which-key:** popup after 300ms on a prefix, with paging, `Bksp` to go back a level, and register and mark previews.
- **Server overrides:** an override gives a command a direct key that wins over the evil binding in normal mode; leader and ex paths always remain. A table covers every mapped command id.
- **Mouse:** behaviour is kept, and dragging makes a visual selection.
- **Russian layout:** Cyrillic keys act as their Latin positions outside insert mode, matching the user's reverse-im setup.
- **Migration table and conflict resolutions:** every old key and where it went, plus how each clash was settled (`SPC`, `C-k/C-p/C-o/C-r/C-b/C-c/C-s`, `TAB` vs `C-i`, `q`, `/`, digits, `n`).

**Choices from the user's Doom config**
- `C-h/j/k/l` move between windows.
- `SPC a` uses the user's own Claude keys (start, continue, resume, prompt, mention, sessions, status, stop, menu).
- `SPC 1-9` selects windows, from window-select with numbers.
- `SPC h ,` opens settings.
- `C-;` acts on the selected candidate, as embark does.

**Changes you might not expect**
- **`submit_key`:** keeps its two values but its default flips to `ctrl-enter`, so `RET` in insert mode makes a newline. `enter` restores sending with `RET` in insert mode.
- **`q`:** no longer quits from the sidebar, timeline or composer; it shows a hint. Quit with `SPC q q`, `:q`, `ZZ` or `ZQ`.
- **`C-c`:** is now only a prefix and never quits.

**Gaps (section 21, out of scope for the first cut)**
- Macros and visual-block mode.
- `:s` substitution, and number increment with `C-a`/`C-x`.
- Horizontal splits: `C-w s` and `:sp` open a side-by-side split.
- Reading the system clipboard over OSC52; `"+p` pastes only what bb-tui itself copied.
- Rebinding evil keys from the settings file; only the web app's overrides apply.

The spec also adds one thing not in your list: an `[evil]` table in the settings file (which-key delay, clipboard, relative numbers, scrolloff).

## engine

I built step 1 of the evil keymap and committed it on `tui-rs` as `d2d685e9a`. Format check, clippy with `-D warnings` and the full workspace test suite all pass: 656 tests, 0 failures. The live tests, which only read from the server, also pass against 127.0.0.1:38886 (all except `doctor_live`, which I skipped). I also ran the real binary with `--read-only` in tmux to check the leader popup, the modeline and composer editing by eye. All captured data was deleted afterwards.

**What works now**
- **Key engine:** one key tree per buffer kind plus a global one; counts (`3j`, `2dd`, `{N}gt`, `2 C-w w`); registers; keys that take a character (`f t r "`); `M-SPC` reaches the leader from any state; Cyrillic letters act as their Latin keys in normal state.
- **Server keybinding overrides:** they still work. They give a command a direct chord that takes priority over evil keys in normal state, and they only apply in insert state when they use Ctrl or Alt and aren't an editing key.
- **Which-key and help:** the popup opens after 300 ms, pages with `C-n`/`C-p`, steps back with `Bksp`, and reports "SPC b z is undefined". `SPC h b b`/`F1`, `SPC h ?`, `SPC h k`, `SPC h e`, `:registers` and `:set` open in a scrollable pane.
- **Leader:** the spec's `SPC` map is bound, apart from a few entries listed under gaps.
- **Windows:** `C-h/j/k/l` and `C-w h/j/k/l w W p t b v s n q c o = x r H L < >` move by layout across the sidebar, split panes (timeline above composer) and right panel. `gt`/`gT` switch panel tabs, or settings sections when settings are open.
- **Modeline:** coloured state tag (`<N> <I> <V> <L> <O> <E>`), pending keys, buffer name and position. A new line under the status bar shows messages, the ex line, or dim key hints when idle.
- **Composer:** normal/insert/visual/visual-line with vim motions, operators with motions and text objects, `x X s S r ~ J gJ D C Y p P u C-r`. Each command or insert session is one undo step. Insert keys include `C-w C-u C-n C-p C-r C-o`, `C-c C-c/C-s/C-k/C-a` and `C-RET`/`M-RET`. The new-thread prompt uses the same editor.
- **Ex commands:** about 60, with abbreviations, `TAB` completion and history.
- **Views:** the sidebar dired-style keys, timeline row keys (`]m`, `gy`, `gx`, `zz/zt/zb`, `H/M/L`, folds) and the panel, terminal, notifications, settings, automations and output-pane keys are mapped onto the existing actions. The palette uses vertico-style keys, and `SPC '` reopens the last one.
- **Behaviour changes users will notice:**
  - The default `submit_key` is now `ctrl-enter`, so `RET` in insert state makes a new line.
  - `q` and `C-c` no longer quit.
  - `RET` in the sidebar opens a thread but leaves focus there; `go` moves focus to it.
  - Settings get a new `[evil]` table with `which_key_delay_ms` and `clipboard`.

**Where I changed the spec** (recorded in `docs/keymap-evil.md`, plus a new section 23 listing what is built and what isn't):
- The spec gave `C-u` both "page up" and "delete to start" in minibuffers. I kept delete; paging is `C-d`/`PgDn`/`PgUp`.
- `C-w q` on the last window shows `E444` instead of quitting, so quitting stays explicit.
- Idle key hints now live in the echo line.

**Files**
- New in `/home/bazzoozza/work/tui/bb/apps/tui/crates/bb-tui/src/`: `bindings.rs`, `evil.rs`, `vi.rs`, `edit.rs`, `ex.rs`, `window.rs`, `which_key.rs`.
- Rewritten: `keymap.rs`, and the key dispatch and command handling in `app.rs`.
- Updated: composer, palette, panel, settings, automations, new thread, mouse, ui, config, runtime and the hint strings.
- Docs: `/home/bazzoozza/work/tui/bb/apps/tui/README.md` (the Keys section and every feature section's keys) and `/home/bazzoozza/work/tui/bb/apps/tui/docs/keymap-evil.md`.

**Tests**
- All 17 existing test files are moved to the new keys, including the ignored live tests.
- New: `tests/evil.rs` with 14 tests covering motions, operators, counts, undo/redo, registers, visual, insert keys, which-key timing and paging, describe-key, override priority, `M-SPC` and `C-c` sequences, ex commands, explicit quit, the Russian layout and the operator modeline. One new test in `tests/split.rs` covers window moves.
- New unit tests in `vi`, `evil`, `ex`, `keymap`, `config` and `composer`.

**Gaps (left for later steps)**
- Search (`/ ? n N * #`), marks and the jump list.
- The timeline line-and-column cursor: `h/l`, visual selection over rendered text, `yy`, text objects, `]]`, `]e`, `gf`.
- Visual-line batch actions in the sidebar.
- Composer `.`, `R`, `U`, `gv`, `C-v`.
- Embark actions (`C-;`) and minibuffer history.
- Which-key lists of registers and marks.
- Cursor shape per state, relative line numbers and `scrolloff`.
- Mouse drag selection, and click-to-position in the composer.
- A few leader entries: `SPC f r`, `SPC h x`, `SPC s s/b/i/r/c`, `SPC t h`, `SPC g o P`. `SPC ,` searches all projects, not just the current one.
- Diff `gy`; terminal `yy` yanks the whole screen rather than the line.
- The automations form keeps its own keys (`C-s` to save, no `:w`).

## composer-evil

I built step 2 and committed it on `tui-rs` as `8b8b16152`. The composer is now a full evil buffer. The format check and clippy with `-D warnings` both pass, and the workspace test suite passes: 686 tests, 0 failures (it was 656). The live tests that only read from the server are ignored by default, and I did not re-run them for this step because nothing they cover changed. I ran the real binary with `--read-only` against 127.0.0.1:38886 in tmux, sending its drafts and config to a temporary folder. In a real thread, `dw .` repeated the delete and `R` overwrote text with the `<R>` tag showing. The temporary folder is deleted.

**What works now**
- **Composer:** I kept ratatui-textarea for storage and drawing and built the modal editing on top of it.
- **Dot repeat:** `.` repeats the last change, including the text typed in an insert session, and a count given to `.` replaces the original one. It covers `c`, `s`, `i`, `a`, `A`, `o`, `R`, `x`, `r` and `~`, operators with any motion, find or text object, and visual operations on one line or on whole lines.
- **Replace state** (`R`): typed characters overwrite, `Bksp` puts back the character that was overwritten, and the hints and send label change to match.
- **Undo:** `U` restores the last changed line, and a second `U` swaps back. Undo and redo now also restore the composer's marks. Undo is still a simple linear list with redo, not a tree.
- **`gv` and marks:** `gv` reselects the last visual selection. `m{a-z}` sets a mark, and `'`/`` ` `` jump to it or act as an operator target (`d'a`). The special marks `'[ '] '< '> '. '^ ''` work, and marks move with edits made before them.
- **New motions and objects:** `(` `)` with `is`/`as`, `{N}%`, and counts after an operator (`2d3w` deletes six words).
- **Unicode:** `h l x X r ~ a s` and the ends of selections treat a letter with combining marks, or a joined emoji, as one character. Word motions work on Cyrillic and CJK text.
- **Mention chips:** a chip counts as one word for `w`/`W`, motions never stop inside one, and deleting, changing or yanking part of a chip takes the whole chip. Mention offsets stay correct UTF-16 offsets after edits before the chip.
- **Registers:** `".`, `":` and `"/` can be put but not written to (error E354). A bracketed paste is a single undoable change in every state, replaces a visual selection, and also fills `"+`.
- **Insert keys:** `C-a` goes to the first non-blank character, `C-v` inserts the next key literally, and `TAB` inserts a tab when the mention popup is closed.
- **Mouse:** clicking the thread composer puts the cursor at the click, and dragging makes a visual selection.

**Where I changed the spec** (each recorded in `docs/keymap-evil.md`):
- **`gj`/`gk`:** in the composer these move by logical line, because the composer's line wrapping is only known while it is drawn.
- **`TAB` in the new-thread prompt:** it still moves between the form fields instead of inserting a tab.
- **`"+p`:** it can also put the last bracketed paste, not only the last text bb-tui itself copied.
- **What `.` doesn't repeat:** visual selections spanning several lines and visual `p`. `U` refuses if lines were added or removed since the change.

Section 23 (implementation status) and the README composer tables are updated to match.

**Tests**
- 10 new unit tests in `vi.rs` for motions, objects, find and case changes on Cyrillic, CJK, emoji, combining characters and joined emoji, plus mention chips, sentences and `{N}%`.
- A new test file, `tests/composer_evil.rs`, with 20 tests that drive the whole app through key presses, pastes and mouse events. No existing tests needed changes.

**Gaps**
- The new-thread prompt doesn't take click-to-position or drag selection.
- Marks outside the composer, global marks, the jump list (`C-o`/`C-i`), `:marks`, `:delm` and search are still not built.
- Cursor shape by state, visual-block (`C-v` in normal state) and macros are still not built; the last two are out of scope in the spec.
- When a repeated insert contains a mention, `.` inserts it as plain text, not as a chip.
- A yank of an empty selection still shows the message "Copied 0 characters".

Files are in /home/bazzoozza/work/tui/bb/apps/tui:
- crates/bb-tui/src/vi.rs
- crates/bb-tui/src/composer.rs
- crates/bb-tui/src/edit.rs
- crates/bb-tui/src/evil.rs
- crates/bb-tui/src/bindings.rs
- crates/bb-tui/src/app.rs
- crates/bb-tui/src/compose.rs
- crates/bb-tui/src/new_thread.rs
- crates/bb-tui/src/mouse.rs
- crates/bb-tui/src/composer_ui.rs
- crates/bb-tui/src/ui.rs
- crates/bb-tui/tests/composer_evil.rs (new)
- docs/keymap-evil.md
- README.md

## buffers

I built step 3 and committed it on `tui-rs` as `63a018b4d`: the sidebar, timeline, Diff and File tabs, terminal scrollback and output panes (help, registers, marks, plugin output) now behave as read-only evil buffers. Format check, clippy with `-D warnings` and the workspace tests all pass: 702 passed, 0 failed (686 before). The 11 read-only live tests also pass against 127.0.0.1:38886; I skipped `doctor_live`. I ran the real binary with `--read-only` in tmux, with its config and state in a temporary folder, and checked by eye:
- sidebar search, with the match highlighted and the wrap message;
- timeline cursor, search on Cyrillic text, `v e e y` and `:reg`;
- Diff tab search and column cursor;
- `F1` help pane, and quitting with `SPC q q`.

The temporary folder and all logs are deleted.

**What works now**
- **One engine for all six views** (`rbuf.rs`): the cursor lives in each view's own state, and motions reuse the composer's `vi.rs` over each view's rendered text.
- **Cursor and motions:** a line and column cursor (the sidebar has lines only), `h j k l w b e ge W B E 0 ^ $ g_ f F t T ; , %` with counts, `gg G {N}G`, `C-d C-u C-f C-b C-e C-y`, `zz zt zb z. z- z RET` and `H M L`. The Diff, File and output views pan sideways to keep the cursor in sight.
- **Search:**
  - `/ ? n N * # g* g#` search as you type, are smart-case regular expressions, and highlight matches until `:noh` or `ESC`.
  - The echo line shows `[i/N]`, wrap messages and E486 / E35 errors.
  - Search has history, fills the `"/` register, and `:set [no]wrapscan` / `:set [no]hlsearch` work.
  - Sidebar search opens collapsed groups that contain a match.
- **Selection and yank:**
  - `v V gv o` and text objects in visual state; `yy`, `Y`, `y{motion}`, `y{object}`, `y'a`, and visual `y`/`Y`.
  - Yanks go to the registers and to `"+` through OSC 52.
  - Timeline only: `` yi` `` / `` ya` `` yank the code block under the cursor (`` a` `` adds the fences), and `yim` / `yam` yank the row body or the whole row.
- **Marks and jumps:** `m{a-z}`, `'`/`` ` ``, `''`, `C-o`/`C-i`, `:marks`, `:delm`, `:delm!`. In the timeline, marks are tied to the row, so they survive reloads; uppercase marks there open their thread.
- **Timeline:** `j`/`k` now move by rendered line, and `{`/`}` move by row. New keys: `]]`/`[[` (turns), `]e`/`[e` (errors and failed rows), `gf` (preview the file name under the cursor), and `gx` opens a URL under the cursor before falling back to the row's links. `G` resumes following and keeps the cursor on the newest line. A mouse click puts the cursor on the clicked character.
- **Sidebar:** visual-line `d`/`x`/`Del` archive, `!` marks read, `+` pins and `y` yanks titles, all for every selected thread.
- **Other views:** Diff `gy` yanks the file path. In the terminal, `yy` yanks the line and `SPC b y` the visible screen. In output panes, `yy` yanks the line and `gy` the whole output; `q` closes. The mouse wheel scrolls output panes.
- **Status bar:** shows `<V>`, `<L>` and `<O>` in these views and `<E>` on the search line. The help list hides the long `y{motion}` entries behind a one-line summary.
- **Tests:** `tests/read_only_evil.rs` (9 tests) plus new tests in `panel.rs` and `terminal.rs` and 5 unit tests in `rbuf.rs`. I changed two palette tests because `yy` in an output pane now yanks the line and `gy` yanks the whole output.

**Where I changed the spec** (recorded in section 23 of the spec):
- In the sidebar, search moves by line, `[i/N]` counts lines, and `v` starts visual-line selection, because the sidebar has no columns.
- `*` and `#` use smart-case like `/` rather than vim's plain ignore-case.
- When a search highlight or a selection is showing, the first `ESC` only clears it; the next `ESC` does what section 4 lists.
- Submitting a sidebar search opens every collapsed group that has a match, not only the group of the one it lands on.

**Gaps**
- Global marks last only for the session; the spec wants them saved to `marks.json`.
- `:marks` is a list pane, not a picker that jumps on `RET`.
- `zj`/`zk` are not built.
- Search, marks and the jump list don't work in the composer yet.
- Timeline search can't find text inside a collapsed row's unloaded content.
- Sidebar search doesn't open collapsed parent threads, only groups.
- The Info tab, notifications, settings and automations keep their list keys.
- Mouse drag selection works in the composer only, not in the timeline or panel.
- In a very long timeline, the first motion lays out every loaded row once. With 3,000 rows in a release build that took 47 ms, then about 2 ms per key; drawing the screen still only lays out the visible rows.

Files (all under `/home/bazzoozza/work/tui/bb/apps/tui/`):
- New: `crates/bb-tui/src/rbuf.rs`, `crates/bb-tui/tests/read_only_evil.rs`
- Changed in `crates/bb-tui/src`: `app.rs`, `bindings.rs`, `keymap.rs`, `evil.rs`, `edit.rs`, `ex.rs`, `timeline.rs`, `ui.rs`, `panel.rs`, `panel_ui.rs`, `palette.rs`, `palette_ui.rs`, `terminal.rs`, `terminal_ui.rs`, `mouse.rs`, `lib.rs`
- Changed tests: `crates/bb-tui/tests/panel.rs`, `terminal.rs`, `palette.rs`
- Docs: `docs/keymap-evil.md` (section 7, section 23 status and changes), `README.md` (Keys, timeline, Diff, File and Terminal tables)
- Dependency: `regex` was already in `Cargo.lock`, so I added it to `Cargo.toml` and `crates/bb-tui/Cargo.toml`; `Cargo.lock` gains one line.

## ex

I built step 4 and committed it on `tui-rs` as `60e77ec89`. The ex line now completes command names and their arguments, filters history by what you've typed, shows errors in the echo line, and `:help` opens the keymap spec. Format check, clippy with `-D warnings` and the workspace tests all pass: 715 passed, 0 failed (702 before). I did not re-run the live tests against the server; nothing they cover changed.

I also ran the real binary with `--read-only` against 127.0.0.1:38886 in tmux, with its config and state in a temporary folder, and checked by eye:
- the completion popup for `:se TAB` and for thread titles with `:b TAB`;
- `:e READ TAB`, which searched the workspace on the server and listed four `README.md` paths;
- `:help :bd`, which opened the spec at the `:bd` row;
- `:pin`, which was refused with `E45`.

The temporary folder is deleted.

**What works now**
- **Completion:** `TAB` completes the command name, then its argument:
  - thread titles for `:b`, `:sp`, `:vs`, `:bd`, `:unarchive`, `:pin`, `:unpin`, `:read`, `:unread`;
  - workspace files for `:e` and `:find`, using the same server search as quick open;
  - project names, settings sections, `:set` options and their values, `:help` topics, panel tabs, terminal subcommands, merge methods, and the model, reasoning and permission choices.
- **Popup:** one match is inserted directly. With several, the first `TAB` inserts their shared prefix if that adds anything, otherwise the first match. A bordered popup above the echo line lists them and shows `[i/N]` when there are more than 10. `TAB` / `S-TAB`, or `C-n` / `C-p` while the popup is open, cycle through them and back to what you typed.
- **History:** `↑` / `↓` and `C-p` / `C-n` only show entries that start with what you typed first, as vim does.
- **`@:`** repeats the last ex command, and `3@:` repeats it three times. With no previous command it prints `E30`.
- **Errors:** they show in red in the echo line (E492, E518, E519, E474, E521, E475, E149, E45, E30). Every echo-line error is now also kept in `:messages`.
- **Read-only mode:** commands that would change data are refused with `E45: Read-only mode: :{cmd} would change data`. That covers `:w`, `:wq`, `:x`, `:wa`, `:bd`, `:bu`, `:unarchive`, `:pin`, `:unpin`, `:read`, `:unread`, `:rename {title}`, `:stop`, `:steer`, `:commit`, `:merge`, `:ready`, `:draft` and `:term new` / `:term close`.
- **`:help [topic]`:** opens `docs/keymap-evil.md` in a read-only evil buffer, so `/` search works in it. The topic can be:
  - a section number;
  - a section name such as `sidebar`, `search` or `set`;
  - a key such as `gx`, `C-w` or `SPC b`;
  - an ex command such as `:bd`, `:bn` or `:5`;
  - an option such as `'hlsearch'`.
- **Arguments that were accepted but ignored now work:** `:model x`, `:reasoning x` and `:permission x` pick the matching choice directly, and `:merge squash|merge|rebase` preselects the method in the confirmation.
- **`:set`:**
  - takes several options at once, plus `inv`, `!`, `?` and `=` forms;
  - new options `incsearch`, `ignorecase` and `smartcase`; changing the case options updates the current search pattern straight away;
  - `hlsearch` now stays set for later searches;
  - bare `:set` lists the options set this session;
  - `:set all` lists every option.
- **README:** the Keys section explains completion, history, `@:`, `E45` and `:help`, and the Read-only section mentions `E45`.

**Files**
- New: `/home/bazzoozza/work/tui/bb/apps/tui/crates/bb-tui/src/ex_complete.rs` (completion), `/home/bazzoozza/work/tui/bb/apps/tui/crates/bb-tui/src/ex_help.rs` (spec built into the binary, topic lookup).
- Changed: `ex.rs`, `ui.rs` (popup), `palette.rs` (sends file results to the ex line), `rbuf.rs` (search options), `input.rs`, `keymap.rs` and `bindings.rs` (the `ExRepeat` command on `@ :`), `app.rs`, `lib.rs`, all under `/home/bazzoozza/work/tui/bb/apps/tui/crates/bb-tui/src/`.
- Docs: `/home/bazzoozza/work/tui/bb/apps/tui/docs/keymap-evil.md` (section 13 rewritten, section 23 updated), `/home/bazzoozza/work/tui/bb/apps/tui/README.md`.

**Tests**
- New file `/home/bazzoozza/work/tui/bb/apps/tui/crates/bb-tui/tests/ex.rs` with 8 tests: command-name completion and cycling, completion of threads, options, values and help topics, file completion through the server search, prefix history, `:set` values and errors, `:help` topics with the error recorded in `:messages`, `E45` in read-only mode, and `@:` with a count.
- New unit tests in `ex_complete` and `ex_help`; the search test in `rbuf` is extended to cover `ignorecase` and `smartcase`.

**Where I changed the spec** (each recorded in `docs/keymap-evil.md`):
- **`:files`:** the spec lists it under both the thread list and quick open; it opens the thread list.
- **Bare `:set`:** it lists options set this session, not options that differ from their defaults, because some start-up values come from the settings file and the layout.
- **`:e TAB` on an empty argument:** it shows a hint, because the server's file search needs at least one typed character.
- **`:help`:** it opens the spec itself; `F1`, `SPC h b b` and `SPC h ?` still list the live bindings.

**Gaps**
- Ex ranges (`:1,3`, `{N}:`), `:set option&`, and `C-r {reg}` in the ex line are not built.
- `number`, `relativenumber`, `scrolloff` and `mouse` answer `E519: Option not supported`.
- The repository root has untracked files I didn't create (`.bashrc`, `.zshrc`, `.gitconfig`, `.idea`, `.vscode` and others). I left them out of the commit.

## review

I committed the review fixes on `tui-rs` as `10b219315`. Format check and clippy with `-D warnings` are clean, and the workspace tests pass: 727 passed, 0 failed (715 before). I didn't re-run the ignored live tests. I added no code comments and changed nothing outside `apps/tui`.

**Your four checks**
1. **Spec keys:** a new test, `tests/spec_keymap.rs`, reads the key tables in sections 4–10 and 14 of `docs/keymap-evil.md` and checks that every key listed is bound where the spec puts it. It also runs about 40 leader, window and ex sequences through the app and checks what each one does. It found six leader keys with no binding (fixed below).
2. **Old features:** every command from before the rewrite still exists and can be reached by a key or an ex command. Six movement commands had lost their key labels in the palette (fixed below).
3. **Composer, Unicode and mention chips:** I tried about 35 edge cases. Two were wrong (fixed below); the rest already behaved correctly.
4. **Live run against 127.0.0.1:38886:** I ran the release binary with `--read-only` in tmux, with its config and state in a temporary folder that I deleted afterwards. These worked:
   - `SPC` which-key, `SPC b b`, `SPC p p`.
   - `C-w v` from the sidebar, `C-w h/l/j/k`.
   - Search with `/`, `n`, `N` and the wrap messages.
   - `v e e y` then `:reg`, and `za` folding.
   - In the composer: `ESC`, `i`, `ciw` on an emoji, `dd`, `u`, `.`, and a mention chip added with `@` and `TAB`.
   - `:b` with `TAB` completion, `:help gx`, `:q` closing a split, and `:q` quitting.

   Nothing was changed on the server and no external app was opened.

**Fixed**
- **Missing leader keys:** `SPC s s`, `SPC s b` (search the focused view), `SPC s c` (`:noh`), `SPC s r` (`:marks`), `SPC t h` (toggle `hlsearch`) and `SPC h x` (opens the ex line with `help :`) now work.
- **`"a` before a yank in a read-only view** (for example `"ayy` in the timeline) was ignored, so the following `a` jumped into the composer and started typing. It now names the register.
- **`gUU` and other case changes over a mention chip** turned the chip into plain text and lost the mention. They now change only the text around the chip.
- **`e` on a mention chip** stopped on the space after it, so `ve y` also copied that space. It now treats the chip as one character, as vim does with a one-letter word. This changed one existing test, which now uses `yiw` to copy just the chip.
- **Cursor shape now follows the mode:** block in normal and visual, bar in insert and on the ex line, underline in replace. The terminal's default comes back on exit and while a terminal is attached full screen.
- **The palette shows keys again** for go to top/bottom and page/half-page up and down.
- New tests cover each fix. The spec's status section and the README are updated.

**Remaining gaps**
- `SPC f r`, `SPC s i` and `SPC g o P` are not built.
- `SPC ,`, `SPC b b` and `SPC a r` search all projects, not just the current one.
- `yy` on timeline text includes the row symbols at the start of the line (`● `, `❯ `). `gy` copies the message without them.
- Pasting text that contained a mention chip inserts plain text, not a chip.
- `C-w v` on a thread that is already open does nothing except show a brief notice; you have to pick another thread in the sidebar first.
- The position in the status bar counts timeline rows, not lines.
- Still open from earlier steps: relative line numbers, `scrolloff`, `:marks` as a picker that jumps, embark-style `C-;` actions, minibuffer history, ex ranges, `zj`/`zk`, mouse-drag selection in the timeline and panel, and evil keys for the Info tab, notifications, settings and automations lists.

**Live capture: which-key popup after `SPC`, and the modeline**
```
╭ SPC- ────────────────────────────────────────────────────────────────────────────────────────────────────────────────────╮
│  a → +agent                             o → +open                              1 → Focus split pane 1                 . → Quick open a file                  │
│  b → +buffer                            p → +project                           2 → Focus split pane 2                 / → Search threads                     │
│  f → +file                              q → +quit                              3 → Focus split pane 3                 : → Command palette                    │
│  g → +git                               s → +search                            4 → Focus split pane 4                 ; → Ex command line                    │
│  h → +help                              t → +toggle                          SPC → Quick open a file                  < → Search threads                     │
│  m → +thread                            w → +window                            ' → Reopen the last minibuffer         ` → Alternate thread                   │
│  n → +notifications                     x → New thread                         , → Search threads                   TAB → +workspace                         │
╰──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────╯
 http://127.0.0.1:38886  ● connected  read-only  *threads*                                                        SPC 3/25  <N>
j/k move · RET open · go focus · / search · V select · dd archive · SPC leader
```
After `SPC s` (new entries):
```
╭ SPC s- ──────────────────────────────────────────────────────────────────────────────────────────────────╮
│b → Search the focused buffer          f → Narrow the list to a filter        r → List marks             │
│c → Clear the search highlight         p → Search threads                     s → Search the focused buffer│
╰──────────────────────────────────────────────────────────────────────────────────────────────────────────╯
 http://127.0.0.1:38886  ● connected  read-only  Проверь работу демона                       SPC s Bot  <N>
```
Composer in insert state:
```
 http://127.0.0.1:38886  ● connected  read-only  Проверь работу демона [message]                      1:19  <I>
C-RET send · RET newline · ESC normal · C-c C-s steer · C-c C-k stop · @ mention
```

Files are in `/home/bazzoozza/work/tui/bb/apps/tui/`:
- New test: `crates/bb-tui/tests/spec_keymap.rs`
- Code (`crates/bb-tui/src/`): `bindings.rs`, `keymap.rs`, `ex.rs`, `app.rs`, `edit.rs`, `evil.rs`, `platform.rs`, `runtime.rs`
- Tests: `crates/bb-tui/tests/composer_evil.rs`, `read_only_evil.rs`, `runtime.rs`, `support/mod.rs`
- Docs: `docs/keymap-evil.md`, `README.md`
