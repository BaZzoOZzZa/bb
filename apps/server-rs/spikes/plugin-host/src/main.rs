mod host_ops;
mod loader;
mod outcome;

use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use anyhow::{anyhow, Context, Result};
use deno_resolver::npm::{
    ByonmNpmResolver, ByonmNpmResolverCreateOptions, CreateInNpmPkgCheckerOptions,
    DenoInNpmPackageChecker, NpmResolver,
};
use deno_runtime::deno_core::error::JsError;
use deno_runtime::deno_core::{v8, FastString, ModuleSpecifier, PollEventLoopOptions};
use deno_runtime::deno_fs::RealFs;
use deno_runtime::deno_node::{NodeExtInitServices, NodeRequireLoader};
use deno_runtime::deno_permissions::{
    Permissions, PermissionsContainer, RuntimePermissionDescriptorParser,
};
use deno_runtime::worker::{MainWorker, WorkerOptions, WorkerServiceOptions};
use deno_runtime::BootstrapOptions;
use node_resolver::cache::NodeResolutionSys;
use node_resolver::{
    DenoIsBuiltInNodeModuleChecker, NodeResolver, NodeResolverOptions, PackageJsonResolver,
};
use outcome::{classify, Expect, Outcome, Report};
use sys_traits::impls::RealSys;

type Sys = RealSys;

#[cfg(feature = "snapshot")]
mod snapshot_data {
    pub static SNAPSHOT: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/BB_SNAPSHOT.bin"));
    include!(concat!(env!("OUT_DIR"), "/residual_lazy.rs"));
}

struct SpikeRequireLoader;

impl NodeRequireLoader for SpikeRequireLoader {
    fn ensure_read_permission<'a>(
        &self,
        _permissions: &mut PermissionsContainer,
        path: Cow<'a, Path>,
    ) -> Result<Cow<'a, Path>, deno_error::JsErrorBox> {
        Ok(path)
    }

    fn load_text_file_lossy(
        &self,
        path: &Path,
    ) -> Result<FastString, deno_error::JsErrorBox> {
        let text = std::fs::read_to_string(path)
            .map_err(deno_error::JsErrorBox::from_err)?;
        Ok(FastString::from(text))
    }

    fn is_maybe_cjs(
        &self,
        specifier: &url::Url,
    ) -> Result<bool, node_resolver::errors::PackageJsonLoadError> {
        Ok(specifier.path().ends_with(".cjs") || specifier.path().ends_with(".js"))
    }

    fn is_maybe_cjs_from_require(
        &self,
        specifier: &url::Url,
    ) -> Result<bool, node_resolver::errors::PackageJsonLoadError> {
        Ok(!specifier.path().ends_with(".mjs"))
    }
}

fn node_services() -> NodeExtInitServices<DenoInNpmPackageChecker, NpmResolver<Sys>, Sys> {
    let sys = RealSys;
    let pkg_json_resolver = Arc::new(PackageJsonResolver::new(sys.clone(), None));
    let byonm = Arc::new(ByonmNpmResolver::new(ByonmNpmResolverCreateOptions {
        root_node_modules_dir: None,
        search_stop_dir: None,
        sys: NodeResolutionSys::new(sys.clone(), None),
        pkg_json_resolver: pkg_json_resolver.clone(),
    }));
    let node_resolver = Arc::new(NodeResolver::new(
        DenoInNpmPackageChecker::new(CreateInNpmPkgCheckerOptions::Byonm),
        DenoIsBuiltInNodeModuleChecker,
        NpmResolver::Byonm(byonm),
        pkg_json_resolver.clone(),
        NodeResolutionSys::new(sys.clone(), None),
        NodeResolverOptions::default(),
    ));
    NodeExtInitServices {
        node_require_loader: Rc::new(SpikeRequireLoader),
        node_resolver,
        pkg_json_resolver,
        sys,
    }
}

pub struct Host {
    worker: MainWorker,
}

impl Host {
    pub async fn new(data_dir: PathBuf, argv: Vec<String>) -> Result<Self> {
        let main_url = ModuleSpecifier::parse(loader::MAIN_URL)?;
        let permissions = PermissionsContainer::new(
            Arc::new(RuntimePermissionDescriptorParser::new(RealSys)),
            Permissions::allow_all(),
        );
        let services = WorkerServiceOptions::<DenoInNpmPackageChecker, NpmResolver<Sys>, Sys> {
            blob_store: Arc::new(deno_runtime::deno_web::BlobStore::default()),
            broadcast_channel: Default::default(),
            deno_rt_native_addon_loader: None,
            feature_checker: Default::default(),
            fs: Arc::new(RealFs),
            module_loader: Rc::new(loader::BbModuleLoader),
            node_services: Some(node_services()),
            npm_process_state_provider: None,
            permissions,
            root_cert_store_provider: None,
            fetch_dns_resolver: Default::default(),
            shared_array_buffer_store: None,
            compiled_wasm_module_store: None,
            v8_code_cache: None,
            bundle_provider: None,
        };
        let options = WorkerOptions {
            bootstrap: BootstrapOptions {
                args: argv,
                ..Default::default()
            },
            extensions: vec![host_ops::bb_host::init(host_ops::HostState::open(data_dir)?)],
            #[cfg(feature = "snapshot")]
            startup_snapshot: Some(snapshot_data::SNAPSHOT),
            #[cfg(feature = "snapshot")]
            residual_lazy_js_sources: snapshot_data::RESIDUAL_LAZY_JS,
            #[cfg(feature = "snapshot")]
            residual_lazy_esm_sources: snapshot_data::RESIDUAL_LAZY_ESM,
            ..Default::default()
        };
        let mut worker = MainWorker::bootstrap_from_options(&main_url, services, options);
        worker
            .execute_main_module(&main_url)
            .await
            .map_err(|error| anyhow!("{error}"))?;
        Ok(Self { worker })
    }

    pub async fn eval_json(&mut self, expression: &str) -> Result<serde_json::Value> {
        let source = format!(
            "(async () => {{ const value = await ({expression}); return JSON.stringify(value ?? null); }})()"
        );
        let runtime = &mut self.worker.js_runtime;
        let promise = runtime
            .execute_script("<bb-host-call>", source)
            .map_err(|error| anyhow!("{error}"))?;
        let resolved = runtime.resolve(promise);
        let global = runtime
            .with_event_loop_promise(resolved, PollEventLoopOptions::default())
            .await
            .map_err(|error| anyhow!("{}", describe_js_error(&error)))?;
        deno_runtime::deno_core::scope!(scope, runtime);
        let local = v8::Local::new(scope, global);
        let text = local.to_rust_string_lossy(scope);
        serde_json::from_str(&text).context("host call returned invalid json")
    }

    pub async fn run_event_loop_for(&mut self, duration: std::time::Duration) -> Result<()> {
        let fut = self.worker.run_event_loop(false);
        match tokio::time::timeout(duration, fut).await {
            Ok(result) => result.map_err(|error| anyhow!("{error}")),
            Err(_) => Ok(()),
        }
    }

    pub async fn run_event_loop(&mut self) -> Result<()> {
        self.worker
            .run_event_loop(false)
            .await
            .map_err(|error| anyhow!("{error}"))
    }
}

fn describe_js_error(error: &deno_runtime::deno_core::error::CoreError) -> String {
    match error.as_kind() {
        deno_runtime::deno_core::error::CoreErrorKind::Js(js) => format_js(js),
        _ => error.to_string(),
    }
}

fn format_js(js: &JsError) -> String {
    js.to_string()
}

fn rss_kb() -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    status
        .lines()
        .find(|line| line.starts_with("VmRSS:"))
        .and_then(|line| line.split_whitespace().nth(1))
        .and_then(|value| value.parse().ok())
}

fn js_str(value: &str) -> String {
    serde_json::to_string(value).unwrap()
}

fn bundle_path(assets: &Path, plugin: &str, file: &str) -> PathBuf {
    assets.join("plugins").join(plugin).join("dist").join(file)
}

fn bundle_url(assets: &Path, plugin: &str, file: &str) -> Result<String> {
    let path = bundle_path(assets, plugin, file);
    let path = path
        .canonicalize()
        .with_context(|| format!("missing {}", path.display()))?;
    let url = url::Url::from_file_path(&path)
        .map_err(|_| anyhow!("not an absolute path: {}", path.display()))?;
    Ok(url.to_string())
}

fn require_bundle(report: &mut Report, assets: &Path, plugin: &str, file: &str) -> Option<String> {
    match bundle_url(assets, plugin, file) {
        Ok(url) => Some(url),
        Err(error) => {
            report.record(
                &format!("{plugin}.bundle"),
                Outcome::Failure,
                &format!("{error:#}"),
            );
            None
        }
    }
}

async fn call(host: &mut Host, expression: &str) -> (Result<serde_json::Value, String>, f64) {
    let started = Instant::now();
    let result = host
        .eval_json(expression)
        .await
        .map_err(|error| format!("{error:#}"));
    (result, started.elapsed().as_secs_f64() * 1000.0)
}

async fn step(
    host: &mut Host,
    report: &mut Report,
    label: &str,
    expect: Expect<'_>,
    expression: &str,
) -> Outcome {
    let (result, elapsed) = call(host, expression).await;
    let (outcome, detail) = classify(&expect, &result);
    report.record(label, outcome, &format!("{elapsed:.1}ms {detail}"));
    outcome
}

async fn pump(host: &mut Host, report: &mut Report, label: &str, duration: std::time::Duration) {
    let started = Instant::now();
    match host.run_event_loop_for(duration).await {
        Ok(()) => report.record(
            label,
            Outcome::Pass,
            &format!(
                "event loop pumped for {:.0}ms",
                started.elapsed().as_secs_f64() * 1000.0
            ),
        ),
        Err(error) => report.record(label, Outcome::Failure, &format!("{error:#}")),
    }
}

fn record_unsupported(report: &mut Report, host: &mut Host) {
    let records = host_ops::take_records(&mut host.worker.js_runtime);
    println!("[records]");
    for record in &records {
        println!("  {}", outcome::truncate(record, 400));
    }
    for api in outcome::unimplemented_apis(&records) {
        report.record(
            &format!("unsupported.{api}"),
            Outcome::Unsupported,
            "API is not implemented by the spike host shim",
        );
    }
}

async fn boot(report: &mut Report, data_dir: PathBuf) -> Option<Host> {
    let started = Instant::now();
    match Host::new(data_dir, vec![]).await {
        Ok(host) => {
            println!(
                "[boot] runtime ready in {:.1}ms, rss={:?}kB",
                started.elapsed().as_secs_f64() * 1000.0,
                rss_kb()
            );
            Some(host)
        }
        Err(error) => {
            report.record("boot", Outcome::Failure, &format!("{error:#}"));
            None
        }
    }
}

async fn load_plugin(host: &mut Host, report: &mut Report, assets: &Path, plugin: &str) -> bool {
    let Some(entry) = require_bundle(report, assets, plugin, "server.js") else {
        return false;
    };
    let outcome = step(
        host,
        report,
        &format!("{plugin}.load"),
        Expect::Success,
        &format!(
            "globalThis.__bb.loadPlugin({}, {})",
            js_str(plugin),
            js_str(&entry)
        ),
    )
    .await;
    outcome != Outcome::Failure
}

async fn run_suite(assets: PathBuf, data_dir: PathBuf) -> Result<Report> {
    let mut report = Report::default();
    let Some(mut host) = boot(&mut report, data_dir).await else {
        return Ok(report);
    };

    let (probe, elapsed) = call(&mut host, "globalThis.__bb.probeNode()").await;
    match &probe {
        Ok(value) => {
            for (key, outcome, detail) in
                outcome::probe_entries(value, outcome::KNOWN_UNSUPPORTED_PROBES)
            {
                report.record(&format!("node-probe.{key}"), outcome, &detail);
            }
        }
        Err(_) => {
            let (outcome, detail) = classify(&Expect::Success, &probe);
            report.record("node-probe", outcome, &format!("{elapsed:.1}ms {detail}"));
        }
    }
    println!("[rss] after node probe: {:?}kB", rss_kb());

    if load_plugin(&mut host, &mut report, &assets, "thread-list").await {
        step(
            &mut host,
            &mut report,
            "thread-list.rpc.listPreferences",
            Expect::Success,
            "globalThis.__bb.invokeRpc('thread-list', 'listPreferences', null)",
        )
        .await;
        step(&mut host, &mut report, "thread-list.rpc.setPreference", Expect::Success, "globalThis.__bb.invokeRpc('thread-list', 'setPreference', { key: 'chronologicalSort', value: 'created' })").await;
        step(&mut host, &mut report, "thread-list.rpc.setPreference(invalid)", Expect::Rejection("PreferenceValidationError: Invalid value for chronologicalSort"), "globalThis.__bb.invokeRpc('thread-list', 'setPreference', { key: 'chronologicalSort', value: 42 })").await;
        step(&mut host, &mut report, "thread-list.cli.prefs-get", Expect::Success, "globalThis.__bb.invokeCli('thread-list', ['prefs', 'get', 'chronologicalSort', '--json'], {})").await;
        step(
            &mut host,
            &mut report,
            "thread-list.cli.prefs-list",
            Expect::Success,
            "globalThis.__bb.invokeCli('thread-list', ['prefs', 'list'], {})",
        )
        .await;
    }

    if load_plugin(&mut host, &mut report, &assets, "automations").await {
        step(
            &mut host,
            &mut report,
            "automations.rpc.overview",
            Expect::Success,
            "globalThis.__bb.invokeRpc('automations', 'automations_overview', null)",
        )
        .await;
        step(&mut host, &mut report, "automations.rpc.list", Expect::Success, "globalThis.__bb.invokeRpc('automations', 'automations_list', { projectId: 'proj_spike' })").await;
        step(&mut host, &mut report, "automations.event.thread.deleted", Expect::Success, "globalThis.__bb.emitEvent('automations', 'thread.deleted', { thread: { id: 'thr_spike' } })").await;
        let started = step(
            &mut host,
            &mut report,
            "automations.services.start",
            Expect::Success,
            "globalThis.__bb.startServices('automations')",
        )
        .await;
        if started != Outcome::Failure {
            pump(
                &mut host,
                &mut report,
                "automations.services.pump",
                std::time::Duration::from_millis(1500),
            )
            .await;
            step(
                &mut host,
                &mut report,
                "automations.services.stop",
                Expect::Success,
                "globalThis.__bb.stopServices('automations')",
            )
            .await;
        }
        step(&mut host, &mut report, "automations.cli.list", Expect::Success, "globalThis.__bb.invokeCli('automations', ['list', '--project', 'proj_spike', '--json'], {})").await;
    }

    if load_plugin(&mut host, &mut report, &assets, "secrets").await {
        step(&mut host, &mut report, "secrets.cli.request", Expect::Unsupported("bb.sdk.threads.get is not served by the spike host"), "globalThis.__bb.invokeCli('secrets', ['request', 'API_KEY', '--write-env', '.env'], { cwd: '/tmp', threadId: 'thr_spike' })").await;
    }

    if load_plugin(&mut host, &mut report, &assets, "provider-claude-code").await {
        if let Some(host_url) =
            require_bundle(&mut report, &assets, "provider-claude-code", "host.js")
        {
            step(
                &mut host,
                &mut report,
                "provider-claude-code.host-artifact.import",
                Expect::Success,
                &format!(
                    "import({}).then((m) => ({{ exports: Object.keys(m), bridgeApiVersion: m.experimental_providerBridge?.experimental_apiVersion, bridgeHandlers: Object.keys(m.experimental_providerBridge ?? {{}}), defaultKeys: Object.keys(m.default ?? {{}}) }}))",
                    js_str(&host_url)
                ),
            )
            .await;
            step(
                &mut host,
                &mut report,
                "provider-claude-code.host-artifact.resolveNativeRoots",
                Expect::Success,
                &format!(
                    "import({}).then((m) => m.default.handlers.resolveNativeRoots({{ cwd: '/tmp' }}))",
                    js_str(&host_url)
                ),
            )
            .await;
        }
    }

    record_unsupported(&mut report, &mut host);
    println!("[done] rss={:?}kB", rss_kb());
    Ok(report)
}

async fn run_bridge(assets: PathBuf, data_dir: PathBuf, plugin: String) -> Result<()> {
    let host_js = assets
        .join("plugins")
        .join(&plugin)
        .join("dist/host.js")
        .canonicalize()?;
    std::fs::create_dir_all(&data_dir)?;
    let argv = vec![
        host_js.display().to_string(),
        plugin.clone(),
        data_dir.canonicalize()?.display().to_string(),
    ];
    let mut host = Host::new(data_dir, argv).await?;
    host.eval_json(
        "import('file:///__bb_internal__/provider-bridge-worker-entry.mjs').then(() => true)",
    )
    .await?;
    host.run_event_loop().await
}

fn discover_plugins(plugins_dir: &Path) -> Result<Vec<String>> {
    let mut names = Vec::new();
    for entry in std::fs::read_dir(plugins_dir)
        .with_context(|| format!("cannot read {}", plugins_dir.display()))?
    {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            names.push(entry.file_name().to_string_lossy().into_owned());
        }
    }
    names.sort();
    Ok(names)
}

async fn run_sweep(
    assets: PathBuf,
    data_dir: PathBuf,
    configured: Option<String>,
) -> Result<Report> {
    let mut report = Report::default();
    let expected = match outcome::expected_plugins(configured.as_deref()) {
        Ok(expected) => expected,
        Err(message) => {
            report.record("sweep.expected", Outcome::Failure, &message);
            return Ok(report);
        }
    };
    let plugins_dir = assets.join("plugins");
    let found = match discover_plugins(&plugins_dir) {
        Ok(found) => found,
        Err(error) => {
            report.record(
                "sweep.assets",
                Outcome::Failure,
                &format!("{error:#}; run build-assets.sh to produce the plugin bundles"),
            );
            return Ok(report);
        }
    };
    if found.is_empty() {
        report.record(
            "sweep.assets",
            Outcome::Failure,
            &format!("no plugin directories under {}", plugins_dir.display()),
        );
    }
    for name in outcome::missing_plugins(&found, &expected) {
        report.record(
            &format!("sweep.{name}"),
            Outcome::Failure,
            "required plugin bundle directory is missing",
        );
    }
    let Some(mut host) = boot(&mut report, data_dir).await else {
        return Ok(report);
    };
    for name in &found {
        let existing = |file: &str| -> Result<Option<String>> {
            let path = bundle_path(&assets, name, file);
            if path.try_exists()? {
                bundle_url(&assets, name, file).map(Some)
            } else {
                Ok(None)
            }
        };
        let (server, host_artifact) = match (existing("server.js"), existing("host.js")) {
            (Ok(server), Ok(host_artifact)) => (server, host_artifact),
            (Err(error), _) | (_, Err(error)) => {
                report.record(
                    &format!("sweep.{name}"),
                    Outcome::Failure,
                    &format!("{error:#}"),
                );
                continue;
            }
        };
        let required = expected.contains(name);
        if let Some(reason) =
            outcome::bundle_failure(name, required, server.is_some(), host_artifact.is_some())
        {
            report.record(&format!("sweep.{name}"), Outcome::Failure, reason);
            continue;
        }
        let expression = format!(
            "globalThis.__bb.sweepPlugin({}, {}, {})",
            js_str(name),
            server
                .as_deref()
                .map(js_str)
                .unwrap_or_else(|| "null".into()),
            host_artifact
                .as_deref()
                .map(js_str)
                .unwrap_or_else(|| "null".into()),
        );
        let (result, _) = call(&mut host, &expression).await;
        let (outcome, detail) = match &result {
            Ok(value) => outcome::classify_sweep(value),
            Err(message) => (Outcome::Failure, message.clone()),
        };
        report.record(&format!("sweep.{name}"), outcome, &detail);
        for api in outcome::unimplemented_apis(&host_ops::take_records(&mut host.worker.js_runtime))
        {
            report.record(
                &format!("unsupported.{api}"),
                Outcome::Unsupported,
                "API is not implemented by the spike host shim",
            );
        }
    }
    println!("[sweep] rss={:?}kB", rss_kb());
    Ok(report)
}

async fn run_services(assets: PathBuf, data_dir: PathBuf, plugins: Vec<String>) -> Result<Report> {
    let mut report = Report::default();
    if plugins.is_empty() {
        report.record(
            "services.plugins",
            Outcome::Failure,
            "no plugin names given",
        );
        return Ok(report);
    }
    let Some(mut host) = boot(&mut report, data_dir).await else {
        return Ok(report);
    };
    let mut running = Vec::new();
    for plugin in &plugins {
        if load_plugin(&mut host, &mut report, &assets, plugin).await {
            let started = step(
                &mut host,
                &mut report,
                &format!("{plugin}.services.start"),
                Expect::Success,
                &format!("globalThis.__bb.startServices({})", js_str(plugin)),
            )
            .await;
            if started != Outcome::Failure {
                running.push(plugin);
            }
        }
    }
    pump(
        &mut host,
        &mut report,
        "services.pump",
        std::time::Duration::from_secs(4),
    )
    .await;
    for plugin in running {
        step(
            &mut host,
            &mut report,
            &format!("{plugin}.services.stop"),
            Expect::Success,
            &format!("globalThis.__bb.stopServices({})", js_str(plugin)),
        )
        .await;
    }
    pump(
        &mut host,
        &mut report,
        "services.drain",
        std::time::Duration::from_millis(500),
    )
    .await;
    println!("[services] rss={:?}kB", rss_kb());
    Ok(report)
}

async fn run_boot_only(data_dir: PathBuf) -> Result<Report> {
    let mut report = Report::default();
    let Some(mut host) = boot(&mut report, data_dir).await else {
        return Ok(report);
    };
    let (result, elapsed) = call(&mut host, "1 + 1").await;
    let result = result.and_then(|value| {
        if value == serde_json::json!(2) {
            Ok(value)
        } else {
            Err(format!("1 + 1 evaluated to {value}"))
        }
    });
    let (outcome, detail) = classify(&Expect::Success, &result);
    report.record("boot.eval", outcome, &format!("{elapsed:.1}ms {detail}"));
    Ok(report)
}

fn run() -> Result<ExitCode> {
    let args: Vec<String> = std::env::args().collect();
    let mode = args.get(1).cloned().unwrap_or_else(|| "suite".to_string());
    let assets = PathBuf::from(
        std::env::var("BB_SPIKE_ASSETS")
            .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/assets").to_string()),
    );
    let data_dir = PathBuf::from(std::env::var("BB_SPIKE_DATA").unwrap_or_else(|_| {
        std::env::temp_dir()
            .join(format!("bb-plugin-host-spike-{}", std::process::id()))
            .display()
            .to_string()
    }));
    let expected_plugins = std::env::var("BB_SPIKE_EXPECTED_PLUGINS").ok();
    std::fs::create_dir_all(&data_dir)?;
    let checked = mode.clone();
    deno_runtime::tokio_util::create_and_run_current_thread(async move {
        let report = match mode.as_str() {
            "suite" => run_suite(assets, data_dir).await?,
            "bridge" => {
                let plugin = args
                    .get(2)
                    .cloned()
                    .unwrap_or_else(|| "provider-claude-code".into());
                run_bridge(assets, data_dir, plugin).await?;
                return Ok(ExitCode::SUCCESS);
            }
            "boot" => run_boot_only(data_dir).await?,
            "sweep" => run_sweep(assets, data_dir, expected_plugins).await?,
            "services" => run_services(assets, data_dir, args[2..].to_vec()).await?,
            other => return Err(anyhow!("unknown mode {other}")),
        };
        Ok::<ExitCode, anyhow::Error>(report.finish(&checked))
    })
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(error) => {
            eprintln!("error: {error:#}");
            ExitCode::from(2)
        }
    }
}
