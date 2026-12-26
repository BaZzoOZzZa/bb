| | |
|---|---|
| **Откуда** | результат workflow wmepk65sg, коммит f97dd9ea4 (apps/server-rs/spikes/plugin-host) |
| **Получен** | 2026-10-10 |
| **Кем опубликован** | агент spike workflow Claude Code |
| **Редакция** | spike встроенного JS-рантайма |
| **Язык** | отчёты агентов — английский, планы — русский |

**Verdict: GO.** All 41 bb plugin server bundles, unchanged, load inside a Rust binary that embeds `deno_runtime` 0.267 (V8 150 with Node compatibility). So do all 7 host artifacts that plugins ship for the host daemon. Node is used only at build time to bundle the plugins. The spike is committed on `server-rs` as `f97dd9ea4`.

Before the results, two environment problems you should know about:
- **Disk was full.** The root filesystem was down to 323 MB, and my first `pnpm install` used up the rest. I deleted the pnpm store I had created and moved `node_modules/.pnpm` (4.4 GB) to `/tmp/claude-1000/nm/.pnpm`, with a symlink back. `/tmp` is tmpfs, so those links will break after a reboot. Root now has about 2.5 GB free.
- **Cargo home is not the default.** A `cargo fetch` into `~/.cargo` was refused because the disk was nearly full, so I used `CARGO_HOME=/tmp/claude-1000/cargo-home`. The build output is at `/tmp/claude-1000/spike-target-snap`.

**How it's built** (`apps/server-rs/spikes/plugin-host`)
- **Embedding:** `MainWorker` with Node compatibility switched on, a custom module loader, and a Rust extension of plugin-host ops.
- **Inputs:** `build-assets.sh` stages the `.bundled-runtime/dist/server.js` and `host.js` files that `prepare:bundled` already produces. It also builds a zod bundle and embeds the plugin SDK runtime, which bb supplies to plugins at load time.
- **Stub plugin API:** a JS layer in `js/host.js` over Rust ops in `src/host_ops.rs`. It covers KV storage, plugin SQLite, settings, registration of RPC methods, CLI, events, background services and providers, the logger, and a `bb.sdk` proxy routed to an async Rust op.
- **Plugin SQLite:** plugins call `storage.database()`, which in Node returns a `better-sqlite3` native addon. The spike replaces it with a small JS shim over `rusqlite` and supports prepare/run/get/all, pragma, transactions with savepoints, and the `_bb_migrations` logic.
- **Modes:** `suite`, `sweep`, `services`, `bridge`, `boot`.

**What worked**
- **thread-list:** set/list preferences round-trip through KV, zod validation errors come back correctly, and the `prefs get/list` CLI commands work.
- **automations:**
  - Migrations create real tables in WAL mode, and `automations_overview` / `automations_list` return correct results.
  - The `thread.deleted` handler runs, the background service runs with timers and an abort signal until stopped, and the CLI runs.
- **secrets:** the CLI is registered and returns a proper error envelope, because the stub SDK doesn't serve `threads.get`.
- **provider-claude-code server side:** registers its settings, provider declaration and usage RPC methods.
- **provider-claude-code host artifact (2 MB):** imports and exports `experimental_providerBridge`, and `resolveNativeRoots` runs.
- **The provider bridge** runs under the SDK's own worker entry, speaking JSON-RPC over stdin/stdout:
  - `initialize` answers.
  - `provider/installation/status` spawned `claude --version` through `node:child_process`.
  - `model/list` ran the Claude Agent SDK's `query()`, which spawns the `claude` CLI and streams over stdio. I used a fake HOME and the sandbox blocked network, so no credentials were touched and no turn ran.
- **Node APIs used by the bundles** worked: `node:fs`, `child_process` (`spawn`, `execFile`), crypto, os, path, util, stream, `string_decoder`, `createRequire`, Buffer, fetch, timers and AbortController.
- **Sweep:** 41 of 41 server entries load and 7 host artifacts import, including the acp, codex and pi bridges. The 6 early failures were all gaps in my stub API (missing `server.experimental_dataDir` and the `hosts.experimental_client` subscription methods), not runtime problems.
- **Services check:** workflows (QuickJS/wasm) and push-notifications (undici) ran until stopped. github's service actually spawned `gh` and reported "not authenticated".

**What failed, and why**
- **Missing pieces of the stub SDK** (`sdk.subscribe`, `theme.catalog`, `threads.list`). In the real port, the actual SDK client would talk to the Rust server over fetch and WebSocket, which the runtime supports natively.
- **Unhandled promise rejections leak into unrelated calls.** One plugin's unhandled rejection surfaced as a failure of the next call. Installing a global `unhandledrejection` handler fixed it; the real host must do the same.
- **Snapshot build quirks:**
  - The leftover lazy-loaded TS sources have to be transpiled in `build.rs`.
  - The build needs an explicit `--target`. Without it, the host and target V8 builds both write the same `librusty_v8.a` at once and corrupt it.
- **Not found:** no missing Node APIs, no native addons needed (`better-sqlite3` is the only one, and it's shimmed), and no ESM/CJS problems.

**Measurements** (32 cores, release, prebuilt V8)

| | No snapshot | With snapshot |
|---|---|---|
| Binary (stripped, includes ICU) | 139 MB | 139 MB |
| Boot to first eval | 165 ms | 43 ms |
| RSS at boot | 68 MB | 60 MB |
| RSS, 4-plugin suite | 147 MB | 147 MB |
| RSS, all 41 plugins + 7 host artifacts | — | 253 MB |

- **Build time:** a clean build with snapshot takes 236 s and a 5.2 GB target dir; `deno_runtime` is compiled twice. Incremental builds take 56–64 s.
- **Bridge first response:** 297 ms embedded against 240 ms under Node, compared on `initialize` only. Parsing and compiling the 2 MB `host.js` takes about 200 ms; a V8 code cache should reduce that.
- **Node startup**, for reference: 21 ms.
- **Binary size floor:** the 139 MB includes webgpu, ffi, kv, canvas and similar extensions. The Node-compat layer depends on fs, io, net, crypto and fetch, so a hand-trimmed runtime would probably still be around 90–110 MB.

**Risks to resolve next**
- **SQLite shim gaps:** `Database.function`/`aggregate`, `bind`, BigInt/safeIntegers, and Buffer blobs (returned as number arrays today).
- **Hot reload:** the module map can't evict modules, so reloads need versioned URLs (the loader must strip the query) or one isolate per plugin, which costs about 60 MB RSS each.
- **Not exercised:** `node:http2`/grpc (modal), the `ws` tunnel in connect, real turns, and HTTP route bridging.

**Size of the host-API bridge**
- The spike glue is about 1.6k lines (JS 634, Rust 941).
- The full plugin API is about 22 namespaces and roughly 45 methods. Today it is implemented in about 10.7k lines of TS: `plugin-api.ts`, `plugin-registration.ts`, `plugin-runtime.ts`, `plugin-service.ts` and the SDK's `host-policy.ts`.
- **Recommended approach:** keep that TS layer and the real SDK client running inside the embedded runtime, and give it about 30–40 Rust ops (KV, plugin SQLite, realtime, event dispatch, cron, provider registry, settings, host RPC, HTTP routes, UI input, agent tools, logs). I estimate 2–3k lines of Rust plus 1–2k lines of TS changes.
- **Alternative:** reimplementing the plugin API in Rust would be about 6–8k lines with a high risk of behaviour drift.
- **Daemon side:** provider bridges and host entries become a `bb provider-bridge` subcommand that re-runs the same binary with the embedded runtime. The `bridge` mode shows this works.

Side effects during runs: the github plugin tried to reach `api.github.com` (blocked by the sandbox) and ran `gh` read-only; `resolveNativeRoots` listed paths under `~/.claude`. Nothing touched `~/.bb` or port 38886.

Key files, all in `/home/bazzoozza/work/tui/bb/apps/server-rs/spikes/plugin-host/`:
- `src/main.rs`
- `src/loader.rs`
- `src/host_ops.rs`
- `js/host.js`
- `js/bootstrap.js`
- `build.rs`
- `build-assets.sh`
- `Cargo.toml`
