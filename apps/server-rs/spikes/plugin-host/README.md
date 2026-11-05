# Rust plugin-host spike

Embeds `deno_runtime` and loads unmodified bb plugin bundles through a stub plugin API implemented in `js/host.js` over Rust ops. `cargo run -- <mode>` is also a check runner: its exit code says whether the checks that ran passed. It does not say that the assets were complete, so read the `[summary]` line.

Modes: `suite`, `sweep`, `services <plugin>...`, `boot`, `bridge [plugin]`. Environment: `BB_SPIKE_ASSETS` (default `./assets`), `BB_SPIKE_DATA`, `BB_SPIKE_EXPECTED_PLUGINS`.

## Outcomes

| Outcome | Meaning | Exit code |
| --- | --- | --- |
| `PASS` | The call succeeded. A CLI call that returns `thrown: true` is not a success. | unaffected |
| `EXPECTED-REJECTION` | The step declared `Expect::Rejection("<fragment>")` and was rejected with a message containing it. | unaffected |
| `UNSUPPORTED` | The shim stubs the API. A plugin call recorded as `unimplemented` (`agents`, `ui`, `http`, `experimental_hooks`, `experimental_environments`, `experimental_machines`, `experimental_serverAccess`, `experimental_aiServices`, `status`, `server.info`), or a node probe listed in `KNOWN_UNSUPPORTED_PROBES`. | unaffected, verdict `PASSED_WITH_UNSUPPORTED` |
| `FAIL` | Everything else: a failed required call, an expected rejection that did not happen or happened for another reason, a missing bundle or required plugin, a node probe that errors or returns another value, a runtime that did not boot. | 1 |

Exit codes: `0` when there is no `FAIL` and at least one `PASS`; `1` otherwise (a run without any `PASS` verified nothing); `2` when the runner itself failed (unknown mode, unreadable data directory, `bridge` setup error), message on stderr. Runtime boot is reported as `[boot]` and is not counted as a `PASS`.

A run ends with `[summary] mode=... pass=N expected_rejection=N unsupported=N failure=N verdict=...` and one `[summary] failed: <label>` line per failure.

`KNOWN_UNSUPPORTED_PROBES` is empty: no node API is known to be missing without a runtime run, so any probe error is a `FAIL`. Add a probe there only together with the run output that shows the limitation.

The only `Expect::Rejection` step is `thread-list.rpc.setPreference(invalid)`, which sends a number for a string preference and expects `input failed validation` from the plugin's RPC schema.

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

Preparing the inputs of `build-assets.sh` from the worktree root with Turbo (not run yet):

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

`cargo test` runs the unit tests in `src/outcome.rs` and `tests/runner_contract.rs`, which drives the built binary against fixture plugins in a temporary directory: valid plugin, broken import, missing required bundle, missing `provider-claude-code` host bundle, server-only required plugin, empty plugin directory and empty expected set. Building compiles V8 and `deno_runtime`, needs network for the prebuilt V8 and the pnpm store, and counts as the heavy build slot. Wall time and disk use have not been measured.

## Evidence and gaps

Done without the heavy slot:

- unit tests of the classification, probe contract, inventory and bundle rules pass in a scratch crate that includes `src/outcome.rs` through `#[path]` (`serde_json` only, `cargo test --offline`);
- a mutation of the expected-rejection check makes the unit test fail;
- the runner logic type-checks against a stubbed `Host`.

Not done:

- `cargo build`, `cargo test` and `tests/runner_contract.rs` have not run, so no runtime result is claimed;
- `suite` and `sweep` have not run against real bundles; steps such as `secrets.cli.request` may reveal failures the old runner hid;
- plugin `api.log.*` output goes to stderr only, so a service that logs `crashed` is not detected; `js/host.js` swallows unhandled rejections; detecting either needs changes in `host_ops.rs` or `host.js`;
- `bridge` runs until the event loop ends and has no verdict;
- `build-assets.sh` and the SDK and runtime versions are out of scope here (BB-3).
