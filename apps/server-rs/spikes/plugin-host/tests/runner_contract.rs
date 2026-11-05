use std::path::PathBuf;
use std::process::{Command, Output};

const VALID_PLUGIN: &str = "export default function (api) {}\n";
const BROKEN_IMPORT_PLUGIN: &str =
    "import './does-not-exist.js';\nexport default function (api) {}\n";

struct Case {
    name: &'static str,
    plugins: &'static [(&'static str, &'static str)],
    expected: &'static str,
    exit_code: i32,
    stdout_contains: &'static [&'static str],
}

fn run_sweep(case: &Case) -> Output {
    let root: PathBuf = std::env::temp_dir().join(format!(
        "bb-spike-runner-contract-{}-{}",
        std::process::id(),
        case.name.replace(' ', "-")
    ));
    let _ = std::fs::remove_dir_all(&root);
    let plugins_dir = root.join("assets").join("plugins");
    std::fs::create_dir_all(&plugins_dir).unwrap();
    for (name, source) in case.plugins {
        let dist = plugins_dir.join(name).join("dist");
        std::fs::create_dir_all(&dist).unwrap();
        std::fs::write(dist.join("server.js"), source).unwrap();
    }
    let output = Command::new(env!("CARGO_BIN_EXE_bb-plugin-host-spike"))
        .arg("sweep")
        .env("BB_SPIKE_ASSETS", root.join("assets"))
        .env("BB_SPIKE_DATA", root.join("data"))
        .env("BB_SPIKE_EXPECTED_PLUGINS", case.expected)
        .output()
        .unwrap();
    std::fs::remove_dir_all(&root).unwrap();
    output
}

#[test]
fn sweep_exit_code_reflects_the_outcome() {
    let cases = [
        Case {
            name: "valid plugin",
            plugins: &[("good", VALID_PLUGIN)],
            expected: "good",
            exit_code: 0,
            stdout_contains: &["[sweep.good] PASS", "verdict=PASSED"],
        },
        Case {
            name: "broken import",
            plugins: &[("good", VALID_PLUGIN), ("broken", BROKEN_IMPORT_PLUGIN)],
            expected: "good,broken",
            exit_code: 1,
            stdout_contains: &["[sweep.broken] FAIL", "[sweep.good] PASS", "verdict=FAILED"],
        },
        Case {
            name: "missing required bundle",
            plugins: &[("good", VALID_PLUGIN)],
            expected: "good,absent",
            exit_code: 1,
            stdout_contains: &[
                "[sweep.absent] FAIL",
                "required plugin bundle directory is missing",
            ],
        },
        Case {
            name: "missing host bundle of provider-claude-code",
            plugins: &[("provider-claude-code", VALID_PLUGIN)],
            expected: "provider-claude-code",
            exit_code: 1,
            stdout_contains: &["[sweep.provider-claude-code] FAIL", "dist/host.js"],
        },
        Case {
            name: "server-only required plugin",
            plugins: &[("thread-list", VALID_PLUGIN)],
            expected: "thread-list",
            exit_code: 0,
            stdout_contains: &["[sweep.thread-list] PASS", "verdict=PASSED"],
        },
        Case {
            name: "no plugins",
            plugins: &[],
            expected: "good",
            exit_code: 1,
            stdout_contains: &["[sweep.assets] FAIL", "verdict=FAILED"],
        },
        Case {
            name: "empty expected set",
            plugins: &[("good", VALID_PLUGIN)],
            expected: "",
            exit_code: 1,
            stdout_contains: &["[sweep.expected] FAIL"],
        },
    ];
    for case in &cases {
        let output = run_sweep(case);
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert_eq!(
            output.status.code(),
            Some(case.exit_code),
            "{}: {stdout}",
            case.name
        );
        for needle in case.stdout_contains {
            assert!(
                stdout.contains(needle),
                "{}: missing {needle:?} in {stdout}",
                case.name
            );
        }
    }
}
