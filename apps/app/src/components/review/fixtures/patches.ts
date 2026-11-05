export const BB2_README_PATCH = `diff --git a/apps/server-rs/spikes/plugin-host/README.md b/apps/server-rs/spikes/plugin-host/README.md
new file mode 100644
index 000000000..46e7892a7
--- /dev/null
+++ b/apps/server-rs/spikes/plugin-host/README.md
@@ -0,0 +1,94 @@
+# Rust plugin-host spike
+
+Embeds \`deno_runtime\` and loads unmodified bb plugin bundles through a stub plugin API implemented in \`js/host.js\` over Rust ops. \`cargo run -- <mode>\` is also a check runner: its exit code says whether the checks that ran passed. It does not say that the assets were complete, so read the \`[summary]\` line.
+
+Modes: \`suite\`, \`sweep\`, \`services <plugin>...\`, \`boot\`, \`bridge [plugin]\`. Environment: \`BB_SPIKE_ASSETS\` (default \`./assets\`), \`BB_SPIKE_DATA\`, \`BB_SPIKE_EXPECTED_PLUGINS\`.
+
+## Outcomes
+
+| Outcome | Meaning | Exit code |
+| --- | --- | --- |
+| \`PASS\` | The call succeeded. A CLI call that returns \`thrown: true\` or a non-zero \`exitCode\` is not a success. | unaffected |
+| \`EXPECTED-REJECTION\` | The step declared \`Expect::Rejection("<fragment>")\` and was rejected with a message containing it. | unaffected |
+| \`UNSUPPORTED\` | The shim stubs the API. A plugin call recorded as \`unimplemented\` (\`agents\`, \`ui\`, \`http\`, \`experimental_hooks\`, \`experimental_environments\`, \`experimental_machines\`, \`experimental_serverAccess\`, \`experimental_aiServices\`, \`status\`, \`server.info\`), a node probe listed in \`KNOWN_UNSUPPORTED_PROBES\`, or a step that declares \`Expect::Unsupported("<fragment>")\` and fails with exactly that message. | unaffected, verdict \`PASSED_WITH_UNSUPPORTED\` |
+| \`FAIL\` | Everything else: a failed required call, an expected rejection that did not happen or happened for another reason, a missing bundle or required plugin, a node probe that errors or returns another value, a runtime that did not boot. | 1 |
+
+Exit codes: \`0\` when there is no \`FAIL\` and at least one \`PASS\`; \`1\` otherwise (a run without any \`PASS\` verified nothing); \`2\` when the runner itself failed (unknown mode, unreadable data directory, \`bridge\` setup error), message on stderr. Runtime boot is reported as \`[boot]\` and is not counted as a \`PASS\`.
+
+A run ends with \`[summary] mode=... pass=N expected_rejection=N unsupported=N failure=N verdict=...\` and one \`[summary] failed: <label>\` line per failure.
+
+\`KNOWN_UNSUPPORTED_PROBES\` is empty: no node API is known to be missing without a runtime run, so any probe error is a \`FAIL\`. Add a probe there only together with the run output that shows the limitation.
+
+Declared steps:
+
+- \`thread-list.rpc.setPreference(invalid)\` is an \`Expect::Rejection\`: it sends \`42\` for \`chronologicalSort\` and expects \`PreferenceValidationError: Invalid value for chronologicalSort\`, which is the plugin handler's own error observed in the first real run.
+- \`secrets.cli.request\` is an \`Expect::Unsupported("bb.sdk.threads.get is not served by the spike host")\`: \`op_bb_sdk_call\` in \`host_ops.rs\` serves only \`system.config\`, \`system.uiPreferences.list\`, \`hosts.list\` and \`providers.list\` and rejects every other SDK path with that message, and the CLI reports it as \`exitCode: 1\`. If the shim starts serving the call, the step fails so that the declaration is removed.
+
+## Dependent steps
+
+\`<plugin>.load\` must pass before that plugin's RPC, CLI, event and service steps run. A failed load, or a missing \`dist/server.js\`, is recorded once and the dependent steps are skipped. Services are stopped only if their \`startServices\` step passed.
+
+## Sweep and expected plugins
+
+\`sweep\` loads every directory under \`assets/plugins\` and fails when:
+
+- \`assets/plugins\` is unreadable or has no plugin directory;
+- a plugin from the expected set has no directory or no \`dist/server.js\`;
+- \`provider-claude-code\` has no \`dist/host.js\` (it is the only default plugin whose host artifact is required; server-only plugins do not need one);
+- any other plugin has neither \`dist/server.js\` nor \`dist/host.js\`;
+- a bundle fails to import or load.
+
+The expected set defaults to \`thread-list,automations,secrets,provider-claude-code\`. \`BB_SPIKE_EXPECTED_PLUGINS=a,b\` replaces it; names outside the defaults require \`dist/server.js\` only, and an empty list is a \`FAIL\`. Plugins on disk outside the expected set are swept too.
+
+## Assets and commands
+
+\`loader.rs\` embeds \`assets/plugin-sdk.mjs\`, \`assets/zod.mjs\` and \`assets/provider-bridge-worker-entry.mjs\` with \`include_str!\`, so the binary does not build until \`build-assets.sh\` has produced them. \`assets/\` and \`target/\` are gitignored.
+
+Preparing the inputs of \`build-assets.sh\` from the worktree root with Turbo:
+
+\`\`\`sh
+pnpm install --frozen-lockfile
+pnpm exec turbo run build --filter=@get-bb/plugin-sdk
+pnpm exec turbo run prepare:bundled \\
+  --filter=bb-plugin-thread-list --filter=bb-plugin-automations \\
+  --filter=bb-plugin-secrets --filter=bb-plugin-provider-claude-code
+\`\`\`
+
+\`build\` of the SDK writes \`packages/plugin-sdk/dist/index.js\` and \`dist/provider-bridge-worker-entry.mjs\` (\`scripts/runtime-entries.mjs\`). \`prepare:bundled\` writes \`plugins/<name>/.bundled-runtime\` and depends on \`^build\` of the plugin's workspace dependencies. For a full sweep replace the four filters with \`--filter='bb-plugin-*'\` (48 plugins declare \`prepare:bundled\`). Then:
+
+\`\`\`sh
+export CARGO_TARGET_DIR=/run/media/bazzoozza/Games/bb-targets/bb-2-rust-spike-checks/plugin-host
+cd apps/server-rs/spikes/plugin-host
+bash build-assets.sh
+cargo test
+cargo run -- suite
+cargo run -- sweep
+\`\`\`
+
+\`cargo test\` runs the unit tests in \`src/outcome.rs\` and \`tests/runner_contract.rs\`, which drives the built binary against fixture plugins in a temporary directory: valid plugin, broken import, missing required bundle, missing \`provider-claude-code\` host bundle, server-only required plugin, empty plugin directory and empty expected set. Building compiles \`deno_runtime\` and needs the prebuilt V8 and the pnpm store, so it counts as the heavy build slot.
+
+## Evidence and gaps
+
+Run on 2026-11-05 at base \`a7bb17401\` plus the BB-2 commits, node v26.10.0, pnpm 9.15.0, cargo/rustc 1.99.0, \`CARGO_TARGET_DIR=/run/media/bazzoozza/Games/bb-targets/bb-2-rust-spike-checks/plugin-host\`, one stage at a time:
+
+| Stage | Result |
+| --- | --- |
+| \`pnpm install --frozen-lockfile\` | exit 0, 225 s |
+| \`turbo run build --filter=@get-bb/plugin-sdk\` | exit 0, 21 s |
+| \`turbo run prepare:bundled\` for the four plugins | exit 0, 16 s |
+| \`bash build-assets.sh\` | exit 0 |
+| \`cargo test --locked\` (first build from scratch) | exit 0, 77 s; 8 unit tests and \`runner_contract\` passed |
+| \`cargo run --locked -- suite\` (first run) | exit 1: \`thread-list.rpc.setPreference(invalid)\` rejected with a message other than the one first declared; the same run showed \`secrets.cli.request\` reporting \`exitCode: 1\` as a \`PASS\` |
+| \`cargo test --locked\` after fixing both | exit 0, 13 s |
+| \`cargo run --locked -- suite\` | exit 0: pass=26, expected_rejection=1, unsupported=1, failure=0, \`PASSED_WITH_UNSUPPORTED\` |
+| \`cargo run --locked -- sweep\` (four plugins) | exit 0: pass=4, \`PASSED\` |
+
+Negative runs of the built binary: \`suite\` with a missing assets directory exits 1 with four \`<plugin>.bundle\` failures; \`sweep\` over the real assets with \`BB_SPIKE_EXPECTED_PLUGINS=thread-list,absent\` exits 1; \`sweep\` with a missing assets directory exits 1; an unknown mode exits 2.
+
+Not done or not covered:
+
+- the full sweep of all 48 bundled plugins has not been run; the sweep above covers the four expected plugins only;
+- plugin \`api.log.*\` output goes to stderr only, so a service that logs \`crashed\` is not detected (for example the \`automations\` warning about \`bb.sdk.projects.list\` is visible only in the log); \`js/host.js\` swallows unhandled rejections; detecting either needs changes in \`host_ops.rs\` or \`host.js\`;
+- \`automations.rpc.overview\` returns an empty list because \`bb.sdk.projects.list\` is not served, so it passes without exercising project data;
+- \`bridge\` runs until the event loop ends and has no verdict;
+- \`build-assets.sh\` and the SDK and runtime versions are out of scope here (BB-3).
`;

export const BB2_MAIN_PATCH_FIRST_THREE_HUNKS = `diff --git a/apps/server-rs/spikes/plugin-host/src/main.rs b/apps/server-rs/spikes/plugin-host/src/main.rs
index af6481077..7652f162a 100644
--- a/apps/server-rs/spikes/plugin-host/src/main.rs
+++ b/apps/server-rs/spikes/plugin-host/src/main.rs
@@ -1,8 +1,10 @@
 mod host_ops;
 mod loader;
+mod outcome;
\x20
 use std::borrow::Cow;
 use std::path::{Path, PathBuf};
+use std::process::ExitCode;
 use std::rc::Rc;
 use std::sync::Arc;
 use std::time::Instant;
@@ -25,6 +27,7 @@ use node_resolver::cache::NodeResolutionSys;
 use node_resolver::{
     DenoIsBuiltInNodeModuleChecker, NodeResolver, NodeResolverOptions, PackageJsonResolver,
 };
+use outcome::{classify, Expect, Outcome, Report};
 use sys_traits::impls::RealSys;
\x20
 type Sys = RealSys;
@@ -204,132 +207,242 @@ fn js_str(value: &str) -> String {
     serde_json::to_string(value).unwrap()
 }
\x20
-fn plugin_entry(assets: &Path, plugin: &str) -> Result<String> {
-    let path = assets.join("plugins").join(plugin).join("dist").join("server.js");
+fn bundle_path(assets: &Path, plugin: &str, file: &str) -> PathBuf {
+    assets.join("plugins").join(plugin).join("dist").join(file)
+}
+
+fn bundle_url(assets: &Path, plugin: &str, file: &str) -> Result<String> {
+    let path = bundle_path(assets, plugin, file);
     let path = path
         .canonicalize()
         .with_context(|| format!("missing {}", path.display()))?;
-    Ok(url::Url::from_file_path(path).unwrap().to_string())
+    let url = url::Url::from_file_path(&path)
+        .map_err(|_| anyhow!("not an absolute path: {}", path.display()))?;
+    Ok(url.to_string())
+}
+
+fn require_bundle(report: &mut Report, assets: &Path, plugin: &str, file: &str) -> Option<String> {
+    match bundle_url(assets, plugin, file) {
+        Ok(url) => Some(url),
+        Err(error) => {
+            report.record(
+                &format!("{plugin}.bundle"),
+                Outcome::Failure,
+                &format!("{error:#}"),
+            );
+            None
+        }
+    }
 }
\x20
-async fn step(host: &mut Host, label: &str, expression: &str) -> serde_json::Value {
+async fn call(host: &mut Host, expression: &str) -> (Result<serde_json::Value, String>, f64) {
     let started = Instant::now();
-    let result = host.eval_json(expression).await;
-    let elapsed = started.elapsed().as_secs_f64() * 1000.0;
-    match result {
-        Ok(value) => {
+    let result = host
+        .eval_json(expression)
+        .await
+        .map_err(|error| format!("{error:#}"));
+    (result, started.elapsed().as_secs_f64() * 1000.0)
+}
+
+async fn step(
+    host: &mut Host,
+    report: &mut Report,
+    label: &str,
+    expect: Expect<'_>,
+    expression: &str,
+) -> Outcome {
+    let (result, elapsed) = call(host, expression).await;
+    let (outcome, detail) = classify(&expect, &result);
+    report.record(label, outcome, &format!("{elapsed:.1}ms {detail}"));
+    outcome
+}
+
+async fn pump(host: &mut Host, report: &mut Report, label: &str, duration: std::time::Duration) {
+    let started = Instant::now();
+    match host.run_event_loop_for(duration).await {
+        Ok(()) => report.record(
+            label,
+            Outcome::Pass,
+            &format!(
+                "event loop pumped for {:.0}ms",
+                started.elapsed().as_secs_f64() * 1000.0
+            ),
+        ),
+        Err(error) => report.record(label, Outcome::Failure, &format!("{error:#}")),
+    }
+}
+
+fn record_unsupported(report: &mut Report, host: &mut Host) {
+    let records = host_ops::take_records(&mut host.worker.js_runtime);
+    println!("[records]");
+    for record in &records {
+        println!("  {}", outcome::truncate(record, 400));
+    }
+    for api in outcome::unimplemented_apis(&records) {
+        report.record(
+            &format!("unsupported.{api}"),
+            Outcome::Unsupported,
+            "API is not implemented by the spike host shim",
+        );
+    }
+}
+
+async fn boot(report: &mut Report, data_dir: PathBuf) -> Option<Host> {
+    let started = Instant::now();
+    match Host::new(data_dir, vec![]).await {
+        Ok(host) => {
             println!(
-                "[{label}] ok in {elapsed:.1}ms: {}",
-                truncate(&value.to_string(), 1200)
+                "[boot] runtime ready in {:.1}ms, rss={:?}kB",
+                started.elapsed().as_secs_f64() * 1000.0,
+                rss_kb()
             );
-            value
+            Some(host)
         }
         Err(error) => {
-            println!("[{label}] FAILED in {elapsed:.1}ms: {error:#}");
-            serde_json::Value::Null
+            report.record("boot", Outcome::Failure, &format!("{error:#}"));
+            None
         }
     }
 }
\x20
-fn truncate(text: &str, max: usize) -> String {
-    if text.len() <= max {
-        text.to_string()
-    } else {
-        format!("{}... ({} bytes)", &text[..max], text.len())
-    }
+async fn load_plugin(host: &mut Host, report: &mut Report, assets: &Path, plugin: &str) -> bool {
+    let Some(entry) = require_bundle(report, assets, plugin, "server.js") else {
+        return false;
+    };
+    let outcome = step(
+        host,
+        report,
+        &format!("{plugin}.load"),
+        Expect::Success,
+        &format!(
+            "globalThis.__bb.loadPlugin({}, {})",
+            js_str(plugin),
+            js_str(&entry)
+        ),
+    )
+    .await;
+    outcome != Outcome::Failure
 }
\x20
-async fn run_suite(assets: PathBuf, data_dir: PathBuf) -> Result<()> {
-    let boot = Instant::now();
-    let mut host = Host::new(data_dir, vec![]).await?;
-    println!(
-        "[boot] runtime ready in {:.1}ms, rss={:?}kB",
-        boot.elapsed().as_secs_f64() * 1000.0,
-        rss_kb()
-    );
+async fn run_suite(assets: PathBuf, data_dir: PathBuf) -> Result<Report> {
+    let mut report = Report::default();
+    let Some(mut host) = boot(&mut report, data_dir).await else {
+        return Ok(report);
+    };
\x20
-    step(&mut host, "node-probe", "globalThis.__bb.probeNode()").await;
+    let (probe, elapsed) = call(&mut host, "globalThis.__bb.probeNode()").await;
+    match &probe {
+        Ok(value) => {
+            for (key, outcome, detail) in
+                outcome::probe_entries(value, outcome::KNOWN_UNSUPPORTED_PROBES)
+            {
+                report.record(&format!("node-probe.{key}"), outcome, &detail);
+            }
+        }
+        Err(_) => {
+            let (outcome, detail) = classify(&Expect::Success, &probe);
+            report.record("node-probe", outcome, &format!("{elapsed:.1}ms {detail}"));
+        }
+    }
     println!("[rss] after node probe: {:?}kB", rss_kb());
\x20
-    let thread_list = plugin_entry(&assets, "thread-list")?;
-    step(
-        &mut host,
-        "thread-list.load",
-        &format!("globalThis.__bb.loadPlugin('thread-list', {})", js_str(&thread_list)),
-    )
-    .await;
-    step(&mut host, "thread-list.rpc.listPreferences", "globalThis.__bb.invokeRpc('thread-list', 'listPreferences', null)").await;
-    step(&mut host, "thread-list.rpc.setPreference", "globalThis.__bb.invokeRpc('thread-list', 'setPreference', { key: 'chronologicalSort', value: 'created' })").await;
-    step(&mut host, "thread-list.rpc.setPreference(invalid)", "globalThis.__bb.invokeRpc('thread-list', 'setPreference', { key: 'chronologicalSort', value: 42 })").await;
-    step(&mut host, "thread-list.cli.prefs-get", "globalThis.__bb.invokeCli('thread-list', ['prefs', 'get', 'chronologicalSort', '--json'], {})").await;
-    step(&mut host, "thread-list.cli.prefs-list", "globalThis.__bb.invokeCli('thread-list', ['prefs', 'list'], {})").await;
-
-    let automations = plugin_entry(&assets, "automations")?;
-    step(
-        &mut host,
-        "automations.load",
-        &format!("globalThis.__bb.loadPlugin('automations', {})", js_str(&automations)),
-    )
-    .await;
-    step(&mut host, "automations.rpc.overview", "globalThis.__bb.invokeRpc('automations', 'automations_overview', null)").await;
-    step(&mut host, "automations.rpc.list", "globalThis.__bb.invokeRpc('automations', 'automations_list', { projectId: 'proj_spike' })").await;
-    step(&mut host, "automations.event.thread.deleted", "globalThis.__bb.emitEvent('automations', 'thread.deleted', { thread: { id: 'thr_spike' } })").await;
-    step(&mut host, "automations.services.start", "globalThis.__bb.startServices('automations')").await;
-    let loop_started = Instant::now();
-    host.run_event_loop_for(std::time::Duration::from_millis(1500)).await?;
-    println!("[automations.services] event loop pumped for {:.0}ms", loop_started.elapsed().as_secs_f64() * 1000.0);
-    step(&mut host, "automations.services.stop", "globalThis.__bb.stopServices('automations')").await;
-    step(&mut host, "automations.cli.help", "globalThis.__bb.invokeCli('automations', ['list', '--project', 'proj_spike', '--json'], {})").await;
-
-    let secrets = plugin_entry(&assets, "secrets")?;
-    step(
-        &mut host,
-        "secrets.load",
-        &format!("globalThis.__bb.loadPlugin('secrets', {})", js_str(&secrets)),
-    )
-    .await;
-    step(&mut host, "secrets.cli.request", "globalThis.__bb.invokeCli('secrets', ['request', 'API_KEY', '--write-env', '.env'], { cwd: '/tmp', threadId: 'thr_spike' })").await;
+    if load_plugin(&mut host, &mut report, &assets, "thread-list").await {
+        step(
+            &mut host,
+            &mut report,
+            "thread-list.rpc.listPreferences",
+            Expect::Success,
+            "globalThis.__bb.invokeRpc('thread-list', 'listPreferences', null)",
+        )
+        .await;
+        step(&mut host, &mut report, "thread-list.rpc.setPreference", Expect::Success, "globalThis.__bb.invokeRpc('thread-list', 'setPreference', { key: 'chronologicalSort', value: 'created' })").await;
+        step(&mut host, &mut report, "thread-list.rpc.setPreference(invalid)", Expect::Rejection("PreferenceValidationError: Invalid value for chronologicalSort"), "globalThis.__bb.invokeRpc('thread-list', 'setPreference', { key: 'chronologicalSort', value: 42 })").await;
+        step(&mut host, &mut report, "thread-list.cli.prefs-get", Expect::Success, "globalThis.__bb.invokeCli('thread-list', ['prefs', 'get', 'chronologicalSort', '--json'], {})").await;
+        step(
+            &mut host,
+            &mut report,
+            "thread-list.cli.prefs-list",
+            Expect::Success,
+            "globalThis.__bb.invokeCli('thread-list', ['prefs', 'list'], {})",
+        )
+        .await;
+    }
\x20
-    let claude = plugin_entry(&assets, "provider-claude-code")?;
-    step(
-        &mut host,
-        "provider-claude-code.load",
-        &format!("globalThis.__bb.loadPlugin('provider-claude-code', {})", js_str(&claude)),
-    )
-    .await;
-    let host_artifact = assets
-        .join("plugins/provider-claude-code/dist/host.js")
-        .canonicalize()?;
-    let host_url = url::Url::from_file_path(host_artifact).unwrap().to_string();
-    step(
-        &mut host,
-        "provider-claude-code.host-artifact.import",
-        &format!(
-            "import({}).then((m) => ({{ exports: Object.keys(m), bridgeApiVersion: m.experimental_providerBridge?.experimental_apiVersion, bridgeHandlers: Object.keys(m.experimental_providerBridge ?? {{}}), defaultKeys: Object.keys(m.default ?? {{}}) }}))",
-            js_str(&host_url)
-        ),
-    )
-    .await;
-    step(
-        &mut host,
-        "provider-claude-code.host-artifact.resolveNativeRoots",
-        &format!(
-            "import({}).then((m) => m.default.handlers.resolveNativeRoots({{ cwd: '/tmp' }}))",
-            js_str(&host_url)
-        ),
-    )
-    .await;
+    if load_plugin(&mut host, &mut report, &assets, "automations").await {
+        step(
+            &mut host,
+            &mut report,
+            "automations.rpc.overview",
+            Expect::Success,
+            "globalThis.__bb.invokeRpc('automations', 'automations_overview', null)",
+        )
+        .await;
+        step(&mut host, &mut report, "automations.rpc.list", Expect::Success, "globalThis.__bb.invokeRpc('automations', 'automations_list', { projectId: 'proj_spike' })").await;
+        step(&mut host, &mut report, "automations.event.thread.deleted", Expect::Success, "globalThis.__bb.emitEvent('automations', 'thread.deleted', { thread: { id: 'thr_spike' } })").await;
+        let started = step(
+            &mut host,
+            &mut report,
+            "automations.services.start",
+            Expect::Success,
+            "globalThis.__bb.startServices('automations')",
+        )
+        .await;
+        if started != Outcome::Failure {
+            pump(
+                &mut host,
+                &mut report,
+                "automations.services.pump",
+                std::time::Duration::from_millis(1500),
+            )
+            .await;
+            step(
+                &mut host,
+                &mut report,
+                "automations.services.stop",
+                Expect::Success,
+                "globalThis.__bb.stopServices('automations')",
+            )
+            .await;
+        }
+        step(&mut host, &mut report, "automations.cli.list", Expect::Success, "globalThis.__bb.invokeCli('automations', ['list', '--project', 'proj_spike', '--json'], {})").await;
+    }
\x20
-    println!("[records]");
-    for record in host_ops::take_records(&mut host.worker.js_runtime) {
-        println!("  {}", truncate(&record, 400));
+    if load_plugin(&mut host, &mut report, &assets, "secrets").await {
+        step(&mut host, &mut report, "secrets.cli.request", Expect::Unsupported("bb.sdk.threads.get is not served by the spike host"), "globalThis.__bb.invokeCli('secrets', ['request', 'API_KEY', '--write-env', '.env'], { cwd: '/tmp', threadId: 'thr_spike' })").await;
     }
-    println!(
-        "[done] total {:.1}ms, rss={:?}kB",
-        boot.elapsed().as_secs_f64() * 1000.0,
-        rss_kb()
-    );
-    Ok(())
+
+    if load_plugin(&mut host, &mut report, &assets, "provider-claude-code").await {
+        if let Some(host_url) =
+            require_bundle(&mut report, &assets, "provider-claude-code", "host.js")
+        {
+            step(
+                &mut host,
+                &mut report,
+                "provider-claude-code.host-artifact.import",
+                Expect::Success,
+                &format!(
+                    "import({}).then((m) => ({{ exports: Object.keys(m), bridgeApiVersion: m.experimental_providerBridge?.experimental_apiVersion, bridgeHandlers: Object.keys(m.experimental_providerBridge ?? {{}}), defaultKeys: Object.keys(m.default ?? {{}}) }}))",
+                    js_str(&host_url)
+                ),
+            )
+            .await;
+            step(
+                &mut host,
+                &mut report,
+                "provider-claude-code.host-artifact.resolveNativeRoots",
+                Expect::Success,
+                &format!(
+                    "import({}).then((m) => m.default.handlers.resolveNativeRoots({{ cwd: '/tmp' }}))",
+                    js_str(&host_url)
+                ),
+            )
+            .await;
+        }
+    }
+
+    record_unsupported(&mut report, &mut host);
+    println!("[done] rss={:?}kB", rss_kb());
+    Ok(report)
 }
\x20
 async fn run_bridge(assets: PathBuf, data_dir: PathBuf, plugin: String) -> Result<()> {
`;

export const BB2_RUNNER_CONTRACT_PATCH = `diff --git a/apps/server-rs/spikes/plugin-host/tests/runner_contract.rs b/apps/server-rs/spikes/plugin-host/tests/runner_contract.rs
new file mode 100644
index 000000000..7601f7760
--- /dev/null
+++ b/apps/server-rs/spikes/plugin-host/tests/runner_contract.rs
@@ -0,0 +1,114 @@
+use std::path::PathBuf;
+use std::process::{Command, Output};
+
+const VALID_PLUGIN: &str = "export default function (api) {}\\n";
+const BROKEN_IMPORT_PLUGIN: &str =
+    "import './does-not-exist.js';\\nexport default function (api) {}\\n";
+
+struct Case {
+    name: &'static str,
+    plugins: &'static [(&'static str, &'static str)],
+    expected: &'static str,
+    exit_code: i32,
+    stdout_contains: &'static [&'static str],
+}
+
+fn run_sweep(case: &Case) -> Output {
+    let root: PathBuf = std::env::temp_dir().join(format!(
+        "bb-spike-runner-contract-{}-{}",
+        std::process::id(),
+        case.name.replace(' ', "-")
+    ));
+    let _ = std::fs::remove_dir_all(&root);
+    let plugins_dir = root.join("assets").join("plugins");
+    std::fs::create_dir_all(&plugins_dir).unwrap();
+    for (name, source) in case.plugins {
+        let dist = plugins_dir.join(name).join("dist");
+        std::fs::create_dir_all(&dist).unwrap();
+        std::fs::write(dist.join("server.js"), source).unwrap();
+    }
+    let output = Command::new(env!("CARGO_BIN_EXE_bb-plugin-host-spike"))
+        .arg("sweep")
+        .env("BB_SPIKE_ASSETS", root.join("assets"))
+        .env("BB_SPIKE_DATA", root.join("data"))
+        .env("BB_SPIKE_EXPECTED_PLUGINS", case.expected)
+        .output()
+        .unwrap();
+    std::fs::remove_dir_all(&root).unwrap();
+    output
+}
+
+#[test]
+fn sweep_exit_code_reflects_the_outcome() {
+    let cases = [
+        Case {
+            name: "valid plugin",
+            plugins: &[("good", VALID_PLUGIN)],
+            expected: "good",
+            exit_code: 0,
+            stdout_contains: &["[sweep.good] PASS", "verdict=PASSED"],
+        },
+        Case {
+            name: "broken import",
+            plugins: &[("good", VALID_PLUGIN), ("broken", BROKEN_IMPORT_PLUGIN)],
+            expected: "good,broken",
+            exit_code: 1,
+            stdout_contains: &["[sweep.broken] FAIL", "[sweep.good] PASS", "verdict=FAILED"],
+        },
+        Case {
+            name: "missing required bundle",
+            plugins: &[("good", VALID_PLUGIN)],
+            expected: "good,absent",
+            exit_code: 1,
+            stdout_contains: &[
+                "[sweep.absent] FAIL",
+                "required plugin bundle directory is missing",
+            ],
+        },
+        Case {
+            name: "missing host bundle of provider-claude-code",
+            plugins: &[("provider-claude-code", VALID_PLUGIN)],
+            expected: "provider-claude-code",
+            exit_code: 1,
+            stdout_contains: &["[sweep.provider-claude-code] FAIL", "dist/host.js"],
+        },
+        Case {
+            name: "server-only required plugin",
+            plugins: &[("thread-list", VALID_PLUGIN)],
+            expected: "thread-list",
+            exit_code: 0,
+            stdout_contains: &["[sweep.thread-list] PASS", "verdict=PASSED"],
+        },
+        Case {
+            name: "no plugins",
+            plugins: &[],
+            expected: "good",
+            exit_code: 1,
+            stdout_contains: &["[sweep.assets] FAIL", "verdict=FAILED"],
+        },
+        Case {
+            name: "empty expected set",
+            plugins: &[("good", VALID_PLUGIN)],
+            expected: "",
+            exit_code: 1,
+            stdout_contains: &["[sweep.expected] FAIL"],
+        },
+    ];
+    for case in &cases {
+        let output = run_sweep(case);
+        let stdout = String::from_utf8_lossy(&output.stdout);
+        assert_eq!(
+            output.status.code(),
+            Some(case.exit_code),
+            "{}: {stdout}",
+            case.name
+        );
+        for needle in case.stdout_contains {
+            assert!(
+                stdout.contains(needle),
+                "{}: missing {needle:?} in {stdout}",
+                case.name
+            );
+        }
+    }
+}
`;

export const BB1_ARCHITECTURE_PATCH = `diff --git a/docs/rust-server-architecture/README.md b/docs/rust-server-architecture/README.md
new file mode 100644
index 000000000..9cc63bcb2
--- /dev/null
+++ b/docs/rust-server-architecture/README.md
@@ -0,0 +1,222 @@
+# Rust-сервер: границы и стратегия миграции (BB-1)
+
+Статус: предложение на ревью пользователя, не принято.
+База: \`server-rs\` @ \`a7bb17401bdf64dbc8bccd01e7db8b861f96a26d\`, проверено 2026-11-05.
+Задача jiraia: \`BB-1\`. Production-код не меняется.
+
+## 1. Решение кратко
+
+1. **Поэтапная миграция по шаблону Strangler Fig, без замены сервера целиком.**
+   TypeScript-сервер (\`apps/server\`) остаётся фронтом: владеет портом, guard-ами, WS, плагинами, миграциями и daemon-протоколом. Rust-сервер (\`apps/server-rs\`) запускается как sidecar на loopback, и TS проксирует в него отдельные маршруты по флагу.
+2. **Первый поддерживаемый сценарий: \`GET /api/v1/prompt-history\`** (\`bb prompt-history list\`, SDK \`promptHistory\`). Это read-only маршрут, который читает только БД. Сравнение с TS и критерии go/no-go описаны в §6.
+3. **Граница server policy / host-daemon primitives не меняется.** Rust заменяет только серверную часть. Wire-протокол daemon не меняется до BB-7, поэтому \`HOST_DAEMON_PROTOCOL_VERSION\` не повышается.
+4. **Плагинам доверие сохраняется полное, как сейчас**: это доверенный локальный код. Миграция не обещает песочницу. Плагины выполняются в Node до решения BB-4 по embedded Deno/V8.
+5. **У \`bb.db\` один писатель на фазу.** Пока сервер-владелец hub уведомлений — TS, Rust только читает. Миграции схемы остаются за TS \`migrate()\`. Rust проверяет совместимость по fingerprint схемы, сформированному на стороне TS (§5.2), и отказывается работать при расхождении.
+
+## 2. Текущая архитектура: факты
+
+| Область | Факт | Источник |
+|---|---|---|
+| Процесс | Один Node-процесс на Hono, \`createApp()\` монтирует HTTP, \`/api/v1\`, \`/internal\`, три WS-эндпоинта | \`apps/server/src/server.ts:476\` |
+| Bind | По умолчанию loopback (\`DEFAULT_BB_SERVER_BIND_HOST = BB_LOOPBACK_HOST\`) | \`packages/config/src/env-vars.ts:422\` |
+| Запуск | \`bb-app\` launcher запускает \`serverEntry\` дочерним Node-процессом | \`packages/bb-app/src/launcher.ts:1373\`, \`:2867\` |
+| Состояние | Источник истины — SQLite. В памяти процесса: hub подписок, pending interactions, plugin registry, кеши | \`docs/system-overview.md\`, \`apps/server/src/ws/hub.ts\` |
+| Уведомления | Изменения БД доходят до клиентов только через in-process \`DbNotifier\`/hub и \`afterCommit\` | \`packages/db/src/notifier.ts\`, \`packages/db/src/connection.ts:54\` |
+| Rust сейчас | Только \`apps/server-rs/spikes/plugin-host\` (Deno/V8 spike), HTTP/WS-сервера нет | \`apps/server-rs/spikes/plugin-host/src/main.rs\` |
+
+Вывод: сервер не stateless в смысле процесса. Второй процесс, который пишет в \`bb.db\`, обойдёт hub, и клиенты получат устаревшие данные без \`changed\`-уведомлений. Это главное техническое ограничение порядка миграции.
+
+## 3. Реестр контрактов
+
+Ручная инвентаризация маршрутов не ведётся. Ниже перечислены классы контрактов с источником истины и командой, которая воспроизводит количество. Числа зафиксированы на базовом SHA; при расхождении верна команда.
+
+### 3.1 Сводка
+
+| # | Класс | Источник истины | Объём на базе | Пример |
+|---|---|---|---|---|
+| C1 | Публичный HTTP, типизированный | \`publicApiRoutes\` в \`packages/server-contract/src/public-api.ts\` | 215 маршрутов: GET 84, POST 93, PATCH 15, PUT 10, DELETE 13 | \`promptHistory.list\` → \`/prompt-history\` |
+| C2 | Публичный HTTP, нетипизированный | \`app.<method>("…")\` в \`apps/server/src/routes/{plugins,plugin-catalog,skills-registry,plugin-install-jobs,plugin-update-jobs}.ts\` | 47 обработчиков (27 + 9 + 6 + 3 + 2) | \`/plugins/:id/rpc/:method\`, \`/plugins/:id/http/*\` |
+| C3 | Не-API HTTP | \`server.ts\` | \`/health\`, \`/install.sh\`, \`/install.ps1\`, \`/install/version\`, \`/install/bb-app.tgz\`, static shell \`GET *\`, \`/\` | \`server.ts:576–738\` |
+| C4 | Клиентский WS | \`/ws\`, \`clientMessageSchema\`/\`changedMessageSchema\` в \`packages/domain/src/change-kinds.ts\` | Сообщения клиента: \`subscribe\`, \`unsubscribe\`, \`ping\`, \`visibility\`; сервер шлёт \`changed\` по сущностям | \`apps/server/src/ws/client-protocol.ts\` |
+| C5 | Терминальный WS | \`/ws/terminals/:terminalId\`, \`apps/server/src/ws/terminal-protocol.ts\` | \`sinceSeq\`, \`outputAcks\`, сжатие отключено | \`server.ts\` (\`terminalWebSocketQuerySchema\`) |
+| C6 | Plugin wire | \`/api/v1/plugins/:id/http/*\` (HTTP и WS upgrade), минует origin guard (\`PLUGIN_WIRE_HTTP_PATH\`) | Динамический набор маршрутов плагинов | \`routes/plugins.ts:892–945\`, \`server.ts:133\` |
+| C7 | Daemon → server HTTP | \`HostDaemonInternalSchema\` в \`packages/host-daemon-contract/src/session.ts:1031\` + \`internal/server-move.ts\` | 11 типизированных путей + 3 server-move | \`/session/open\`, \`/session/events\`, \`/hosts/enroll\` |
+| C8 | Daemon WS | \`/internal/ws\`, \`hostDaemonDaemonWsMessageSchema\` / \`hostDaemonServerWsMessageSchema\` | Online RPC, heartbeat, терминалы, environment changes; host RPC-команды в \`commands.ts\` — оценка ~29 по \`z.literal\`, не точный реестр | \`session.ts:723\`, \`:908\` |
+| C9 | Версия протокола daemon | \`HOST_DAEMON_PROTOCOL_VERSION = 260\`, совместимы только точно равные версии | \`packages/host-daemon-contract/src/protocol.ts\` | \`isCompatibleHostDaemonProtocolVersion\` |
+| C10 | Auth и доверие | См. §3.2 | — | \`internal/auth.ts\`, \`browser-request-guard.ts\`, \`services/connect-next/tunnel-ingress.ts\` |
+| C11 | БД и миграции | \`packages/db\`: better-sqlite3, 44 таблицы, 152 SQL-миграции + TS-шаги staging/repair | WAL, \`foreign_keys=ON\`, \`synchronous=NORMAL\`, \`busy_timeout\` | \`connection.ts:313–325\`, \`migrate.ts:1412\` |
+| C12 | Plugin SDK (сервер) | \`BbPluginApi\` в \`packages/plugin-sdk/src/backend-contract.ts:2245\` | 25 членов (24 поверхности + \`internal_DO_NOT_USE_recordPluginUse\`), включая \`storage.database()\` — сырой better-sqlite3 handle | См. §5 |
+| C13 | Server move | \`/api/v1\` routes + \`/internal/server-move/*\` + freeze middleware | Глобальный write-freeze для API и daemon | \`server.ts\` (\`serverMoveFreezeMiddleware\`) |
+| C14 | Ошибки | \`ApiError\` → \`{code, message, retryable?}\` + HTTP status | Единый конверт для C1/C2/C7 | \`apps/server/src/errors.ts\` |
+
+### 3.2 Модель auth на базе
+
+| Поверхность | Механизм | Rust-эквивалент обязателен до переноса |
+|---|---|---|
+| \`/api/v1\`, \`/ws\`, \`/ws/terminals\` | Учётных данных пользователя нет. Защита: loopback bind, \`requestHostProblem\` (Host — localhost, IP или \`BB_APP_URL\`), \`browserRequestProblem\` (Origin из allowlist), CORS | Те же guard-ы, включая защиту от DNS rebinding |
+| Удалённый доступ | \`connect-next\` tunnel ingress проверяет gate-токен по audience и проксирует на loopback-origin | Ingress остаётся в TS до фазы 6 |
+| \`/internal/*\` | \`Bearer\` host key daemon (\`verifyDaemonHostKey\`). Исключения: \`enroll\`, \`enroll-key\`, \`/internal/ws\` (свой handshake), \`server-move/pending\` | Тот же формат ключей и та же таблица исключений |
+| \`/install.*\` | Одноразовый enrollment credential в \`X-BB-Enrollment\` | Перенос в последнюю очередь |
+| Plugin HTTP | Плагин сам решает авторизацию, origin guard ядра не применяется | Сохранить семантику |
+
+### 3.3 Воспроизведение реестра
+
+Выполнять из корня checkout. Это лёгкие команды без сборки.
+
+\`\`\`sh
+rg -c 'path: "/' packages/server-contract/src/public-api.ts
+rg -o 'method: "[a-z]+"' packages/server-contract/src/public-api.ts | sort | uniq -c
+rg -c '\\b(app|api)\\.(get|post|put|patch|delete|all)\\(' apps/server/src/routes apps/server/src/internal --glob '!*.test.ts'
+sed -n '/export type HostDaemonInternalSchema/,$p' packages/host-daemon-contract/src/session.ts | rg -o '"/[^"]+"'
+rg -o 'type: z\\.literal\\("[a-z0-9.\\-]+"\\)' packages/host-daemon-contract/src/commands.ts | wc -l
+rg -n 'HOST_DAEMON_PROTOCOL_VERSION =' packages/host-daemon-contract/src/protocol.ts
+ls packages/db/drizzle/*.sql | wc -l
+rg -c 'sqliteTable\\(' packages/db/src/schema.ts
+sed -n '/^export interface BbPluginApi/,/^}/p' packages/plugin-sdk/src/backend-contract.ts | rg -c '^  (readonly )?[a-zA-Z_]+[?]?[:(]'
+\`\`\`
+
+Для BB-5 реестр следует превратить в машинный артефакт: обход \`publicApiRoutes\` и \`HostDaemonInternalSchema\` в TS даёт JSON-список \`{class, method, path, owner: ts|rust, parity: none|cases|passed}\`. Rust-маршрут без строки в этом реестре считается дефектом.
+
+## 4. Сравнение стратегий
+
+| Критерий | A. Замена сервера целиком | B. Rust-фронт, TS за ним | C. TS-фронт, Rust sidecar (выбрано) | D. Rust-ядро + embedded JS-плагины (spike) |
+|---|---|---|---|---|
+| Первый результат | После паритета всех C1–C14 | Требует сразу guard-ы, WS-прокси, ingress, server-move | Один маршрут за флагом | После go по BB-4 |
+| Rollback | Откат версии с риском для схемы БД | Убрать фронт: меняется топология | Снять флаг: топология не меняется | Зависит от формата данных плагинов |
+| Риск для daemon | Высокий: весь C7–C9 сразу | Средний: проксирование \`/internal/ws\` | Нет до фазы 5 | Высокий |
+| Риск для плагинов | Высокий: 25 членов \`BbPluginApi\` + сырой SQLite | Низкий | Нет: плагины остаются в Node | Высокий: shim \`bind\`/\`function\` не поддержан (см. spike) |
+| Согласованность hub | Решается сразу целиком | TS владеет hub, Rust может только читать | TS владеет hub, Rust только читает | — |
+| Когда уместно | Маленький сервис без состояния в процессе | Когда Rust уже владеет большинством маршрутов | Начало миграции | Только после измерений |
+
+Почему C, а не A:
+
+- **Strangler Fig** ([Martin Fowler, StranglerFigApplication](https://martinfowler.com/bliki/StranglerFigApplication.html) — актуальная редакция 2024; исходный текст 2004 — [OriginalStranglerFigApplication](https://martinfowler.com/bliki/OriginalStranglerFigApplication.html)) — стандартный путь замены живой системы: новое растёт вокруг старого маршрут за маршрутом, старое удаляется после паритета. Сервер BB — монолит с 260+ HTTP-маршрутами, тремя WS, in-process плагинами и состоянием в памяти. Замена целиком означает долгую ветку без пользовательских релизов и один большой рискованный переход.
+- **Figma** ([Rust in production at Figma](https://www.figma.com/blog/rust-in-production-at-figma/)): multiplayer-сервер не переписывали целиком. TypeScript-сервер сохранил сетевую часть, а каждый документ обрабатывает дочерний Rust-процесс, связь через stdio. Это аналог разделения ответственности варианта C (TS держит I/O, Rust получает изолированную работу), но не доказательство именно схемы с HTTP-sidecar.
+- **Discord** ([Why Discord is switching from Go to Rust](https://discord.com/blog/why-discord-is-switching-from-go-to-rust)): переписан один отдельный сервис Read States с чёткими границами, а не вся платформа.
+- **Dropbox** ([Rewriting the heart of our sync engine](https://dropbox.tech/infrastructure/rewriting-the-heart-of-our-sync-engine)): переписывание движка синхронизации Nucleus заняло около 4 лет, хотя это один компонент, а не вся платформа. Это иллюстрация цены полной переписи, то есть варианта A.
+
+Почему не B на старте: Rust-фронт с первого дня обязан повторить \`requestHostProblem\`/\`browserRequestProblem\`/CORS/компрессию, проксировать три WS и tunnel ingress, а также соблюдать server-move freeze. Ошибка в любом из них ломает весь сервер, а не один маршрут. B становится правильным в фазе 4, когда Rust владеет большинством маршрутов (переход описан в §7).
+
+Почему не D сейчас: spike доказывает загрузку, но не совместимость. В нём \`Permissions::allow_all()\`, заглушки \`op_bb_sdk_call\`, нет \`Statement.bind\`/\`Database.function\`, runner возвращает успешный exit code при провалах. Решение принимается в BB-4 по метрикам, а не заранее.
+
+## 5. Границы Rust / JS
+
+| Ответственность | Фазы 0–3 | Условие переноса в Rust |
+|---|---|---|
+| Порт, Host/Origin guard, CORS, компрессия | TS | Фаза 4 (смена фронта) |
+| Read-only маршруты без hub и плагинов | Rust по флагу | Паритет по §6 |
+| Записывающие маршруты | TS | Rust владеет \`DbNotifier\` и \`/ws\` |
+| \`/ws\` hub и \`changed\` | TS | Вместе с первым записывающим маршрутом |
+| \`/ws/terminals\`, \`/internal/*\`, \`/internal/ws\` | TS | Фаза 5, без изменения wire (BB-7) |
+| Миграции схемы | TS \`migrate()\` | Последней; см. §5.2 |
+| Plugin runtime | Node in-process | Go по BB-4. Иначе Node out-of-process через RPC |
+| Host-local примитивы | daemon | Никогда (граница из \`AGENTS.md\`) |
+
+### 5.1 Граница server policy / host-daemon primitives
+
+Rust-сервер наследует роль TS-сервера: product policy, defaults, instructions, поведение manager и тредов. Daemon по-прежнему отдаёт сырые host-local данные. В Rust нельзя переносить логику daemon ради «упрощения» и нельзя менять смысл wire-полей без bump \`HOST_DAEMON_PROTOCOL_VERSION\`. Совместимы только точно равные версии (\`HOST_DAEMON_COMPATIBLE_PROTOCOL_VERSIONS\`), поэтому любой bump принудительно обновляет все зарегистрированные машины.
+
+### 5.2 БД и миграции
+
+- Rust открывает \`bb.db\` только в режиме чтения (\`SQLITE_OPEN_READONLY\` + \`PRAGMA query_only=ON\`) до фазы 4. WAL допускает параллельных читателей без блокировки писателя TS.
+- Rust не выполняет миграции и не воспроизводит проверку истории. Простого сравнения \`__drizzle_migrations\` с \`_journal.json\` недостаточно: в БД хранятся \`hash\`/\`created_at\`, в журнале — \`idx\`/\`when\`/\`tag\`. Историю дополнительно сопоставляют \`compatibleMigrationHashes\` и \`publishedMigrationWhensByTag\` из \`packages/db/src/migration-history.ts\` (\`migrate.ts:592\`, \`:615\`, \`validateAppliedMigrationHistory\` в \`:1341\`), а часть состояния создают TS repair-шаги.
+- Поэтому совместимость выражается отдельным schema manifest/fingerprint. Его формирует штатный TS-мигратор после успешного \`migrate()\` или проверенный общий контракт, дающий тот же результат. Rust-сборка декларирует, с каким fingerprint она совместима. Формат, хранение и генерация определяются в BB-5/BB-6; документ фиксирует требование, а не готовую реализацию.
+- Проверки только при старте недостаточно: TS может применить миграции, пока sidecar уже работает (обновление или restart TS). Требуемый lifecycle: sidecar — дочерний процесс TS и не переживает его; TS запускает sidecar только после своего \`migrate()\` и передаёт ожидаемый fingerprint; любой restart или обновление TS перезапускает sidecar; sidecar сверяет fingerprint при старте и повторно во время работы. Механизм дешёвой повторной проверки (например, \`PRAGMA schema_version\` или запись manifest) выбирается в BB-5. При несовпадении sidecar отказывает, TS выполняет fallback.
+- Причина: \`migrate()\` — это не только SQL-файлы. Это TS-шаги staging/repair (\`stageQueuedMessageGroups\`, \`applyDeferredDestructiveLegacyCleanup\`, \`seedKeepAwakePluginConfiguration\` и др.) и проверки истории. Повторить их в Rust раньше времени значит держать два несогласованных мигратора.
+- Схемы меняются по-прежнему через Drizzle с регенерацией миграций (правило \`AGENTS.md\`). Rust-модели генерируются или проверяются по схеме, а не пишутся вручную без сверки.
+
+### 5.3 Модель доверия плагинам
+
+Факт на базе: серверный плагин загружается через \`import()\` в процесс сервера (\`plugin-runtime.ts:2003\`). Он получает сырой better-sqlite3 handle (\`storage.database()\`), Node builtins и права процесса. Изоляции нет, плагин равен по правам самому серверу.
+
+Решение:
+
+1. Сохранить модель «установленный плагин — доверенный локальный код», явно задокументировав её. Миграция не меняет права плагинов ни в одну сторону.
+2. Перенос в Rust не должен создавать иллюзию песочницы. Если embedded Deno (D) пройдёт BB-4, разрешения должны совпадать с текущими (\`allow_all\`), и это записывается как решение, а не как случайность spike.
+3. Ограничение прав плагинов — отдельное продуктовое решение с собственной моделью угроз и путём миграции для существующих плагинов. В объём этой миграции оно не входит.
+4. Поверхности \`BbPluginApi\`, которые вызывают ядро (\`hooks\` в dispatch pipeline, \`environments\`, \`machines\`, \`serverAccess\`), привязывают соответствующие core-пути к JS. Поэтому записывающие маршруты тредов не переносятся, пока решение по plugin runtime не принято.
+
+## 6. Первый vertical slice: \`GET /api/v1/prompt-history\`
+
+### 6.1 Почему он
+
+- Контракт типизирован: \`publicApiRoutes.promptHistory.list\`, query \`{limit?, cursor?}\`, ответ \`{entries, nextCursor}\`.
+- Маршрут только читает \`bb.db\` (\`listPromptHistoryPage\`, \`getThread\`, \`getEnvironment\`). Hub, плагины, daemon и состояние в памяти не участвуют (\`apps/server/src/services/prompt-history.ts:294\`).
+- Есть реальные потребители: CLI \`bb prompt-history list [--json]\` и SDK \`promptHistory\`. Сценарий проверяется существующими интерфейсами без изменения клиентов.
+- Логика нетривиальная, но детерминированная: курсорная пагинация, \`limit+1\`, ограничение \`PROMPT_HISTORY_PAGE_MAX_LIMIT\`, разбор сохранённого input, \`portablePromptHistoryInput\` с host треда. Значит, паритет проверяет реальную работу, а не echo.
+- Откат безопасен: GET идемпотентен, TS-реализация остаётся.
+
+Отвергнутые кандидаты: \`/health\` слишком тривиален и зависит от server-move. \`/projects\` и \`/sidebar-bootstrap\` зависят от состояния хостов. Любой WS-маршрут требует hub.
+
+### 6.2 Схема
+
+\`\`\`
+client ──HTTP──▶ TS server (guards, CORS, compression)
+                   │ flag on и Rust healthy
+                   ├──▶ Rust sidecar 127.0.0.1:<ephemeral> (bb.db read-only)
+                   │ flag off / timeout / 5xx / schema mismatch
+                   └──▶ существующий TS handler
+\`\`\`
+
+- Sidecar слушает только loopback. Каждый запрос несёт per-launch секрет из env, сгенерированный TS. Запросы с заголовком \`Origin\` или без секрета sidecar отклоняет. Без этого sidecar стал бы обходом Host/Origin guard и открыл бы DNS rebinding.
+- Флаг выключен по умолчанию и работает на уровне отдельного маршрута. Конкретное имя конфигурации утверждается в BB-5 и, как любая пользовательская конфигурация, документируется по \`docs/cli-guide-and-skill.md\`.
+- Fallback на TS для GET автоматический. Для последующих неидемпотентных маршрутов он запрещён.
+
+### 6.3 Go/no-go
+
+Go означает выполнение всех G1–G9. G1–G5, G8 и G9 обязательны без исключений. Пороги G6/G7 — предложение: критерием они становятся только после утверждения пользователем до сравнения (требование BB-8). До утверждения результаты G6/G7 фиксируются как измерения и не дают go.
+
+| # | Критерий | Go |
+|---|---|---|
+| G1 | Паритет ответа | Для всех contract cases JSON Rust и TS семантически идентичны (канонизация порядка ключей), status и \`{code,message}\` совпадают |
+| G2 | Набор cases | Пустая БД; default limit; \`limit=1000\` (max); \`limit>1000\` (усечение до max); \`limit=0\` и нечисловой (400 \`invalid_request\`); битый cursor (400); цепочка страниц через ≥3 страницы; тред без environment; \`localFile\`/\`image\` в input; запись удалённого треда (\`getThread\` → null) |
+| G3 | Данные | Fresh DB через настоящие миграции и read-only копия migrated БД. Production-БД не используется |
+| G4 | Схема | При несовпадении fingerprint (при старте и после миграции TS во время работы sidecar) Rust отказывает, TS отвечает, событие залогировано |
+| G5 | Отказоустойчивость | Kill sidecar во время нагрузки: 0 ошибок клиента сверх таймаута fallback, TS продолжает работать |
+| G6 | Задержка | p95 через прокси не хуже TS-обработчика более чем на 5 мс при 10k записей и \`limit=50\` на одной машине (методика сохраняется) |
+| G7 | Ресурсы | RSS sidecar в простое ≤ 30 МБ. Время старта ≤ 200 мс до healthy |
+| G8 | Клиенты | \`bb prompt-history list --json\` и SDK дают одинаковый вывод с флагом и без него |
+| G9 | Wire | Изменения контрактов C1/C7–C9 отсутствуют |
+
+No-go: не выполнен любой из G1–G5, G8, G9; пороги G6/G7 не утверждены; или утверждённые G6/G7 не выполнены после одной итерации оптимизации. В этом случае флаг остаётся выключенным, а результат и причина фиксируются в jiraia.
+
+Что доказывает первый slice: совместимость контракта, безопасное сосуществование двух процессов над одной БД и работоспособность fallback. Он не доказывает выигрыш производительности или бизнес-эффект полной миграции. G6 лишь ограничивает регрессию, и отсутствие накладных расходов выигрышем не является.
+
+## 7. Порядок переключения и rollback
+
+| Фаза | Содержание | Выход | Rollback |
+|---|---|---|---|
+| 0 (BB-5) | Каркас Rust, контрактный стенд, машинный реестр §3.3, одни и те же cases против TS и Rust | Стенд зелёный против TS | Не требуется: трафика нет |
+| 1 | \`prompt-history\` за флагом, только dev/QA | G1–G9 | Выключить флаг |
+| 2 | Остальные read-only маршруты, которые читают только БД, по одному с cases | Паритет по каждому | Флаг на маршрут |
+| 3 (BB-4) | Решение по plugin runtime: embedded или Node out-of-process | Документированный go/no-go | Остаётся Node in-process |
+| 4 | Rust становится фронтом (вариант B): guard-ы, CORS, \`/ws\` hub, \`DbNotifier\`. TS за ним для остального. Первые записывающие маршруты | Паритет guard-ов, отрицательные auth cases (BB-6) | Launcher снова запускает TS как фронт. Схема БД не менялась |
+| 5 (BB-7) | \`/internal/*\`, \`/internal/ws\`, терминалы. Wire без изменений | Сценарий thread → daemon → realtime без потерь и дублей при reconnect | Возврат фронта на TS. Daemon не обновляется |
+| 6 | Tunnel ingress, enrollment, \`/install.*\`, server move | Отдельные приёмки | Как в фазе 4 |
+| 7 | Владение миграциями и удаление TS-сервера | Полная матрица BB-8, явная приёмка пользователя | Последний TS-релиз с той же схемой |
+
+Инварианты rollback на всех фазах:
+
+- Схема \`bb.db\` в фазах 0–6 меняется только TS-мигратором и остаётся читаемой предыдущим TS-релизом.
+- Ни одна фаза не требует обновления daemon. Bump протокола допустим только как отдельное решение с тестом совместимости.
+- Переключение выполняется конфигурацией launcher или флагом, без миграции данных.
+- TS-handler маршрута сохраняется, пока маршрут находится в fallback/rollback-окне: на нём держатся автоматический fallback (§6.2) и rollback фаз. Удаление handler — отдельный шаг с явным решением, зафиксированным в jiraia, после выхода из окна и при наличии выпущенного совместимого fallback-релиза.
+- Deploy и production-переключение не входят в эти задачи (BB-8 отделяет план от выполнения).
+
+## 8. Риски и пробелы
+
+| Риск | Вероятность / влияние | Митигация |
+|---|---|---|
+| Rust пишет в БД в обход hub | Высокая при нарушении правила / высокое | Read-only open + \`query_only\` до фазы 4. Ревью каждого маршрута по реестру |
+| Дрейф контрактов между TS и Rust | Средняя / среднее | Машинный реестр и общие cases (BB-5). Rust-маршрут без cases не включается |
+| Расхождение схемы после обновления TS | Средняя / среднее | Fingerprint схемы от TS (§5.2), проверка при старте и во время работы, перезапуск sidecar вместе с TS, fallback |
+| Sidecar как обход guard-ов | Низкая при секрете / высокое | Loopback, секрет, отказ при \`Origin\` |
+| Плагины с сырым SQLite не переносятся на embedded runtime | Высокая / высокое для D | Решение BB-4. Fallback — Node out-of-process |
+| Две реализации на долгий срок | Средняя / среднее | Удалять TS-handler по одному маршруту по мере выхода из fallback/rollback-окна (§7), а не в конце, но не раньше этого выхода |
+
+Не проверено в этой задаче (без сборки, тяжёлый слот не выделялся):
+
+- Запуск сервера, тестов и измерения не выполнялись. Числа реестра получены статически командами из §3.3.
+- Число типов host RPC-команд (~29) — оценка по \`z.literal\`, а не точный реестр. Точный список строится в BB-5 разбором union.
+- Пороги G6/G7 — исходные предложения без baseline-измерений. Их нужно уточнить после замера TS в BB-5.
+- Первичные источники в §4 проверены менеджером проекта; формулировки приведены в соответствие с ними.
`;
