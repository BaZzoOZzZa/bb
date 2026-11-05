# Rust plugin-host spike

Embeds `deno_runtime` and loads unmodified bb plugin bundles through a stub plugin API implemented in `js/host.js` over Rust ops. `cargo run -- <mode>` is also a check runner: its exit code says whether the checks that ran passed. It does not say that the assets were complete, so read the `[summary]` line.

Modes: `suite`, `sweep`, `services <plugin>...`, `boot`, `bridge [plugin]`. Environment: `BB_SPIKE_ASSETS` (default `./assets`), `BB_SPIKE_DATA`, `BB_SPIKE_EXPECTED_PLUGINS`.

## Outcomes

| Outcome | Meaning | Exit code |
| --- | --- | --- |
| `PASS` | The call succeeded. A CLI call that returns `thrown: true` or a non-zero `exitCode` is not a success. | unaffected |
| `EXPECTED-REJECTION` | The step declared `Expect::Rejection("<fragment>")` and was rejected with a message containing it. | unaffected |
| `UNSUPPORTED` | The shim stubs the API. A plugin call recorded as `unimplemented` (`agents`, `ui`, `http`, `experimental_hooks`, `experimental_environments`, `experimental_machines`, `experimental_serverAccess`, `experimental_aiServices`, `status`, `server.info`), a node probe listed in `KNOWN_UNSUPPORTED_PROBES`, or a step that declares `Expect::Unsupported("<fragment>")` and fails with exactly that message. | unaffected, verdict `PASSED_WITH_UNSUPPORTED` |
| `FAIL` | Everything else: a failed required call, an expected rejection that did not happen or happened for another reason, a missing bundle or required plugin, a node probe that errors or returns another value, a runtime that did not boot. | 1 |

Exit codes: `0` when there is no `FAIL` and at least one `PASS`; `1` otherwise (a run without any `PASS` verified nothing); `2` when the runner itself failed (unknown mode, unreadable data directory, `bridge` setup error), message on stderr. Runtime boot is reported as `[boot]` and is not counted as a `PASS`.

A run ends with `[summary] mode=... pass=N expected_rejection=N unsupported=N failure=N verdict=...` and one `[summary] failed: <label>` line per failure.

`KNOWN_UNSUPPORTED_PROBES` is empty: no node API is known to be missing without a runtime run, so any probe error is a `FAIL`. Add a probe there only together with the run output that shows the limitation.

Declared steps:

- `thread-list.rpc.setPreference(invalid)` is an `Expect::Rejection`: it sends `42` for `chronologicalSort` and expects `PreferenceValidationError: Invalid value for chronologicalSort`, which is the plugin handler's own error observed in the first real run.
- `secrets.cli.request` is an `Expect::Unsupported("bb.sdk.threads.get is not served by the spike host")`: `op_bb_sdk_call` in `host_ops.rs` serves only `system.config`, `system.uiPreferences.list`, `hosts.list` and `providers.list` and rejects every other SDK path with that message, and the CLI reports it as `exitCode: 1`. If the shim starts serving the call, the step fails so that the declaration is removed.

## Dependent steps

`<plugin>.load` must pass before that plugin's RPC, CLI, event and service steps run. A failed load, or a missing `dist/server.js`, is recorded once and the dependent steps are skipped. Services are stopped only if their `startServices` step passed.

## Sweep and expected plugins

`sweep` loads every directory under `assets/plugins` and fails when:

- `assets/plugins` is unreadable or has no plugin directory;
- a plugin from the expected set has no directory or no `dist/server.js`;
- `provider-claude-code` has no `dist/host.js` (it is the only default plugin whose host artifact is required; server-only plugins do not need one);
- any other plugin has neither `dist/server.js` nor `dist/host.js`;
- a bundle fails to import or load.

The expected set defaults to `thread-list,automations,secrets,provider-claude-code`. `BB_SPIKE_EXPECTED_PLUGINS=a,b` replaces it; names outside the defaults require `dist/server.js` only, and an empty list is a `FAIL`. Plugins on disk outside the expected set are swept too.

## Assets and commands

`loader.rs` embeds `assets/plugin-sdk.mjs`, `assets/zod.mjs` and `assets/provider-bridge-worker-entry.mjs` with `include_str!`, so the binary does not build until `build-assets.sh` has produced them. `assets/` and `target/` are gitignored.

Preparing the inputs of `build-assets.sh` from the worktree root with Turbo:

```sh
pnpm install --frozen-lockfile
pnpm exec turbo run build --filter=@get-bb/plugin-sdk
pnpm exec turbo run prepare:bundled \
  --filter=bb-plugin-thread-list --filter=bb-plugin-automations \
  --filter=bb-plugin-secrets --filter=bb-plugin-provider-claude-code
```

`build` of the SDK writes `packages/plugin-sdk/dist/index.js` and `dist/provider-bridge-worker-entry.mjs` (`scripts/runtime-entries.mjs`). `prepare:bundled` writes `plugins/<name>/.bundled-runtime` and depends on `^build` of the plugin's workspace dependencies. For a full sweep replace the four filters with `--filter='bb-plugin-*'` (48 plugins declare `prepare:bundled`). Then:

```sh
export CARGO_TARGET_DIR=/run/media/bazzoozza/Games/bb-targets/bb-2-rust-spike-checks/plugin-host
cd apps/server-rs/spikes/plugin-host
bash build-assets.sh
cargo test
cargo run -- suite
cargo run -- sweep
```

`cargo test` runs the unit tests in `src/outcome.rs` and `tests/runner_contract.rs`, which drives the built binary against fixture plugins in a temporary directory: valid plugin, broken import, missing required bundle, missing `provider-claude-code` host bundle, server-only required plugin, empty plugin directory and empty expected set. Building compiles `deno_runtime` and needs the prebuilt V8 and the pnpm store, so it counts as the heavy build slot.

## Evidence and gaps

Run on 2026-11-05 at base `a7bb17401` plus the BB-2 commits, node v26.10.0, pnpm 9.15.0, cargo/rustc 1.99.0, `CARGO_TARGET_DIR=/run/media/bazzoozza/Games/bb-targets/bb-2-rust-spike-checks/plugin-host`, one stage at a time:

| Stage | Result |
| --- | --- |
| `pnpm install --frozen-lockfile` | exit 0, 225 s |
| `turbo run build --filter=@get-bb/plugin-sdk` | exit 0, 21 s |
| `turbo run prepare:bundled` for the four plugins | exit 0, 16 s |
| `bash build-assets.sh` | exit 0 |
| `cargo test --locked` (first build from scratch) | exit 0, 77 s; 8 unit tests and `runner_contract` passed |
| `cargo run --locked -- suite` (first run) | exit 1: `thread-list.rpc.setPreference(invalid)` rejected with a message other than the one first declared; the same run showed `secrets.cli.request` reporting `exitCode: 1` as a `PASS` |
| `cargo test --locked` after fixing both | exit 0, 13 s |
| `cargo run --locked -- suite` | exit 0: pass=26, expected_rejection=1, unsupported=1, failure=0, `PASSED_WITH_UNSUPPORTED` |
| `cargo run --locked -- sweep` (four plugins) | exit 0: pass=4, `PASSED` |

Negative runs of the built binary: `suite` with a missing assets directory exits 1 with four `<plugin>.bundle` failures; `sweep` over the real assets with `BB_SPIKE_EXPECTED_PLUGINS=thread-list,absent` exits 1; `sweep` with a missing assets directory exits 1; an unknown mode exits 2.

Not done or not covered:

- the full sweep of all 48 bundled plugins has not been run; the sweep above covers the four expected plugins only;
- plugin `api.log.*` output goes to stderr only, so a service that logs `crashed` is not detected (for example the `automations` warning about `bb.sdk.projects.list` is visible only in the log); `js/host.js` swallows unhandled rejections; detecting either needs changes in `host_ops.rs` or `host.js`;
- `automations.rpc.overview` returns an empty list because `bb.sdk.projects.list` is not served, so it passes without exercising project data;
- `bridge` runs until the event loop ends and has no verdict;
- `build-assets.sh` and the SDK and runtime versions are out of scope here (BB-3).
