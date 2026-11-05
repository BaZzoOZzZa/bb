use std::collections::BTreeSet;
use std::process::ExitCode;

use serde_json::Value;

pub const DEFAULT_EXPECTED_PLUGINS: &[(&str, bool)] = &[
    ("thread-list", false),
    ("automations", false),
    ("secrets", false),
    ("provider-claude-code", true),
];

pub const KNOWN_UNSUPPORTED_PROBES: &[&str] = &[];

enum ProbeValue {
    Json(&'static str),
    Prefix(&'static str),
    NonEmptyString,
}

impl ProbeValue {
    fn matches(&self, value: &Value) -> bool {
        match self {
            ProbeValue::Json(text) => {
                serde_json::from_str::<Value>(text).is_ok_and(|want| &want == value)
            }
            ProbeValue::Prefix(prefix) => {
                value.as_str().is_some_and(|text| text.starts_with(prefix))
            }
            ProbeValue::NonEmptyString => value.as_str().is_some_and(|text| !text.is_empty()),
        }
    }
}

const PROBE_CONTRACT: &[(&str, ProbeValue)] = &[
    ("process.version", ProbeValue::Prefix("v")),
    ("Buffer", ProbeValue::Json("\"6262\"")),
    ("os.homedir", ProbeValue::Json("true")),
    ("child_process.execFile", ProbeValue::NonEmptyString),
    (
        "child_process.spawn+stdio",
        ProbeValue::Json("{\"code\":0,\"out\":\"ping\\n\"}"),
    ),
    ("fs.promises", ProbeValue::Json("\"hello\"")),
    ("crypto.randomUUID", ProbeValue::Json("36")),
    ("fetch", ProbeValue::Json("\"function\"")),
    ("createRequire(node:path)", ProbeValue::Json("\"function\"")),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Pass,
    ExpectedRejection,
    Unsupported,
    Failure,
}

impl Outcome {
    fn tag(self) -> &'static str {
        match self {
            Outcome::Pass => "PASS",
            Outcome::ExpectedRejection => "EXPECTED-REJECTION",
            Outcome::Unsupported => "UNSUPPORTED",
            Outcome::Failure => "FAIL",
        }
    }

    fn slot(self) -> usize {
        self as usize
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Passed,
    PassedWithUnsupported,
    Failed,
}

impl Verdict {
    fn label(self) -> &'static str {
        match self {
            Verdict::Passed => "PASSED",
            Verdict::PassedWithUnsupported => "PASSED_WITH_UNSUPPORTED",
            Verdict::Failed => "FAILED",
        }
    }
}

pub enum Expect<'a> {
    Success,
    Rejection(&'a str),
    Unsupported(&'a str),
}

#[derive(Default)]
pub struct Report {
    counts: [usize; 4],
    failures: Vec<String>,
}

impl Report {
    pub fn record(&mut self, label: &str, outcome: Outcome, detail: &str) {
        self.counts[outcome.slot()] += 1;
        if outcome == Outcome::Failure {
            self.failures.push(label.to_string());
        }
        println!("[{label}] {}: {}", outcome.tag(), truncate(detail, 1200));
    }

    pub fn count(&self, outcome: Outcome) -> usize {
        self.counts[outcome.slot()]
    }

    pub fn verdict(&self) -> Verdict {
        if self.count(Outcome::Failure) > 0 || self.count(Outcome::Pass) == 0 {
            Verdict::Failed
        } else if self.count(Outcome::Unsupported) > 0 {
            Verdict::PassedWithUnsupported
        } else {
            Verdict::Passed
        }
    }

    pub fn finish(&self, mode: &str) -> ExitCode {
        let verdict = self.verdict();
        println!(
            "[summary] mode={mode} pass={} expected_rejection={} unsupported={} failure={} verdict={}",
            self.count(Outcome::Pass),
            self.count(Outcome::ExpectedRejection),
            self.count(Outcome::Unsupported),
            self.count(Outcome::Failure),
            verdict.label(),
        );
        if self.count(Outcome::Pass) == 0 && self.count(Outcome::Failure) == 0 {
            println!("[summary] no check passed: nothing was verified");
        }
        for label in &self.failures {
            println!("[summary] failed: {label}");
        }
        match verdict {
            Verdict::Failed => ExitCode::from(1),
            Verdict::Passed | Verdict::PassedWithUnsupported => ExitCode::SUCCESS,
        }
    }
}

pub fn truncate(text: &str, max: usize) -> String {
    if text.len() <= max {
        return text.to_string();
    }
    let mut end = max;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}... ({} bytes)", &text[..end], text.len())
}

fn thrown_message(value: &Value) -> Option<String> {
    let object = value.as_object()?;
    let text = |key: &str| object.get(key).and_then(Value::as_str).unwrap_or("");
    if object.get("thrown").and_then(Value::as_bool) == Some(true) {
        return Some(format!("{}: {}", text("name"), text("message")));
    }
    match object.get("exitCode").and_then(Value::as_i64) {
        Some(code) if code != 0 => Some(format!("exitCode {code}: {}", text("stderr"))),
        _ => None,
    }
}

enum Observed {
    Rejected(String),
    Accepted(String),
}

pub fn classify(expect: &Expect, result: &Result<Value, String>) -> (Outcome, String) {
    let observed = match result {
        Ok(value) => match thrown_message(value) {
            Some(message) => Observed::Rejected(message),
            None => Observed::Accepted(value.to_string()),
        },
        Err(message) => Observed::Rejected(message.clone()),
    };
    match (expect, observed) {
        (Expect::Success, Observed::Accepted(value)) => (Outcome::Pass, value),
        (Expect::Success, Observed::Rejected(message)) => (Outcome::Failure, message),
        (Expect::Rejection(needle), Observed::Rejected(message)) if message.contains(needle) => {
            (Outcome::ExpectedRejection, message)
        }
        (Expect::Rejection(needle), Observed::Rejected(message)) => (
            Outcome::Failure,
            format!("rejected for an unexpected reason (wanted \"{needle}\"): {message}"),
        ),
        (Expect::Rejection(needle), Observed::Accepted(value)) => (
            Outcome::Failure,
            format!("expected rejection \"{needle}\" but the call succeeded: {value}"),
        ),
        (Expect::Unsupported(needle), Observed::Rejected(message)) if message.contains(needle) => {
            (Outcome::Unsupported, message)
        }
        (Expect::Unsupported(needle), Observed::Rejected(message)) => (
            Outcome::Failure,
            format!(
                "failed for a reason other than the declared limitation \"{needle}\": {message}"
            ),
        ),
        (Expect::Unsupported(needle), Observed::Accepted(value)) => (
            Outcome::Failure,
            format!(
                "declared limitation \"{needle}\" no longer applies, the call succeeded: {value}"
            ),
        ),
    }
}

pub fn probe_entries(value: &Value, known_unsupported: &[&str]) -> Vec<(String, Outcome, String)> {
    PROBE_CONTRACT
        .iter()
        .map(|(key, want)| {
            let label = key.to_string();
            match value.get(key) {
                None => (label, Outcome::Failure, "probe result is missing".into()),
                Some(entry)
                    if entry
                        .as_str()
                        .is_some_and(|text| text.starts_with("ERROR:")) =>
                {
                    let text = entry.as_str().unwrap_or_default().to_string();
                    if known_unsupported.contains(key) {
                        (label, Outcome::Unsupported, text)
                    } else {
                        (label, Outcome::Failure, text)
                    }
                }
                Some(entry) if want.matches(entry) => (label, Outcome::Pass, entry.to_string()),
                Some(entry) => (
                    label,
                    Outcome::Failure,
                    format!("unexpected probe value {entry}"),
                ),
            }
        })
        .collect()
}

pub fn classify_sweep(report: &Value) -> (Outcome, String) {
    let errors: Vec<String> = ["serverError", "hostError"]
        .iter()
        .filter_map(|key| {
            report
                .get(key)
                .map(|error| format!("{key}: {}", error.as_str().unwrap_or("unknown")))
        })
        .collect();
    if errors.is_empty() {
        (Outcome::Pass, report.to_string())
    } else {
        (Outcome::Failure, errors.join("; "))
    }
}

pub fn unimplemented_apis(records: &[String]) -> BTreeSet<String> {
    records
        .iter()
        .filter_map(|record| {
            let mut parts = record.splitn(3, ' ');
            let plugin = parts.next()?;
            if parts.next()? != "unimplemented" {
                return None;
            }
            let payload: Value = serde_json::from_str(parts.next()?).ok()?;
            let api = payload.get("api")?.as_str()?;
            Some(format!("{plugin}:{api}"))
        })
        .collect()
}

pub fn expected_plugins(configured: Option<&str>) -> Result<Vec<String>, String> {
    let names: Vec<String> = match configured {
        Some(list) => list
            .split(',')
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map(String::from)
            .collect(),
        None => DEFAULT_EXPECTED_PLUGINS
            .iter()
            .map(|(name, _)| name.to_string())
            .collect(),
    };
    if names.is_empty() {
        return Err("the expected plugin set must not be empty".into());
    }
    Ok(names)
}

pub fn missing_plugins(found: &[String], expected: &[String]) -> Vec<String> {
    expected
        .iter()
        .filter(|name| !found.contains(name))
        .cloned()
        .collect()
}

fn requires_host(name: &str) -> bool {
    DEFAULT_EXPECTED_PLUGINS
        .iter()
        .any(|(known, needs_host)| *known == name && *needs_host)
}

pub fn bundle_failure(
    name: &str,
    required: bool,
    has_server: bool,
    has_host: bool,
) -> Option<&'static str> {
    if required && !has_server {
        Some("required plugin has no dist/server.js bundle")
    } else if required && requires_host(name) && !has_host {
        Some("required plugin has no dist/host.js bundle")
    } else if !has_server && !has_host {
        Some("plugin has neither dist/server.js nor dist/host.js")
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const VALIDATION: &str = "input failed validation";
    const HOST_GAP: &str = "bb.sdk.threads.get is not served by the spike host";

    #[test]
    fn classify_separates_failure_from_expected_rejection() {
        let thrown =
            |message: &str| json!({ "thrown": true, "name": "CliError", "message": message });
        let cases: Vec<(&str, Expect, Result<Value, String>, Outcome)> = vec![
            (
                "success",
                Expect::Success,
                Ok(json!({ "ok": 1 })),
                Outcome::Pass,
            ),
            (
                "broken import",
                Expect::Success,
                Err("TypeError: Cannot find module './missing.js'".into()),
                Outcome::Failure,
            ),
            (
                "cli error swallowed into a value",
                Expect::Success,
                Ok(thrown("no such key")),
                Outcome::Failure,
            ),
            (
                "invalid rpc value",
                Expect::Rejection(VALIDATION),
                Err("Error: setPreference input failed validation: value: expected string".into()),
                Outcome::ExpectedRejection,
            ),
            (
                "rejection for a different reason",
                Expect::Rejection(VALIDATION),
                Err("Error: plugin thread-list is not loaded".into()),
                Outcome::Failure,
            ),
            (
                "invalid value accepted",
                Expect::Rejection(VALIDATION),
                Ok(json!({ "saved": true })),
                Outcome::Failure,
            ),
            (
                "cli rejection",
                Expect::Rejection("no such key"),
                Ok(thrown("no such key")),
                Outcome::ExpectedRejection,
            ),
            (
                "cli non-zero exit reported as a value",
                Expect::Success,
                Ok(json!({ "exitCode": 1, "stderr": "boom" })),
                Outcome::Failure,
            ),
            (
                "cli zero exit",
                Expect::Success,
                Ok(json!({ "exitCode": 0, "stdout": "ok" })),
                Outcome::Pass,
            ),
            (
                "declared host limitation",
                Expect::Unsupported(HOST_GAP),
                Ok(json!({ "exitCode": 1, "stderr": format!("{HOST_GAP} (plugin secrets)") })),
                Outcome::Unsupported,
            ),
            (
                "failure that is not the declared limitation",
                Expect::Unsupported(HOST_GAP),
                Ok(json!({ "exitCode": 1, "stderr": "permission denied" })),
                Outcome::Failure,
            ),
            (
                "declared limitation no longer applies",
                Expect::Unsupported(HOST_GAP),
                Ok(json!({ "exitCode": 0, "stdout": "ok" })),
                Outcome::Failure,
            ),
        ];
        for (name, expect, result, wanted) in cases {
            assert_eq!(classify(&expect, &result).0, wanted, "{name}");
        }
    }

    #[test]
    fn verdict_requires_a_pass_and_no_failure() {
        let build = |pass, rejected, unsupported, failure| {
            let mut report = Report::default();
            for (outcome, count) in [
                (Outcome::Pass, pass),
                (Outcome::ExpectedRejection, rejected),
                (Outcome::Unsupported, unsupported),
                (Outcome::Failure, failure),
            ] {
                for index in 0..count {
                    report.record(&format!("{outcome:?}-{index}"), outcome, "");
                }
            }
            report.verdict()
        };
        assert_eq!(build(3, 1, 0, 0), Verdict::Passed);
        assert_eq!(build(3, 1, 2, 0), Verdict::PassedWithUnsupported);
        assert_eq!(build(3, 1, 2, 1), Verdict::Failed);
        assert_eq!(build(0, 2, 2, 0), Verdict::Failed);
        assert_eq!(build(0, 0, 0, 0), Verdict::Failed);
    }

    #[test]
    fn sweep_inventory_rejects_empty_and_missing_sets() {
        assert_eq!(
            expected_plugins(None).unwrap(),
            vec![
                "thread-list",
                "automations",
                "secrets",
                "provider-claude-code"
            ]
        );
        assert_eq!(expected_plugins(Some(" a, b ,,")).unwrap(), vec!["a", "b"]);
        assert!(expected_plugins(Some(" , ")).is_err());

        let found = vec!["thread-list".to_string(), "extra".to_string()];
        let expected = expected_plugins(None).unwrap();
        assert_eq!(
            missing_plugins(&found, &expected),
            vec!["automations", "secrets", "provider-claude-code"]
        );
        assert!(missing_plugins(&found, &["extra".to_string()]).is_empty());
    }

    #[test]
    fn bundle_failure_covers_missing_bundles() {
        assert!(bundle_failure("thread-list", true, false, true).is_some());
        assert!(bundle_failure("other", false, false, false).is_some());
        assert!(bundle_failure("other", false, false, true).is_none());
        assert!(bundle_failure("thread-list", true, true, false).is_none());
        assert!(bundle_failure("provider-claude-code", true, true, false).is_some());
        assert!(bundle_failure("provider-claude-code", true, true, true).is_none());
        assert!(bundle_failure("custom-server-only", true, true, false).is_none());
    }

    #[test]
    fn sweep_report_fails_on_load_or_import_error() {
        assert_eq!(
            classify_sweep(&json!({ "pluginId": "a", "server": {} })).0,
            Outcome::Pass
        );
        assert_eq!(
            classify_sweep(&json!({ "pluginId": "a", "serverError": "boom" })).0,
            Outcome::Failure
        );
        assert_eq!(
            classify_sweep(&json!({ "pluginId": "a", "hostError": "boom" })).0,
            Outcome::Failure
        );
    }

    #[test]
    fn unsupported_surface_is_reported_not_hidden() {
        let records = vec![
            "automations rpc {\"methods\":[]}".to_string(),
            "automations unimplemented {\"api\":\"ui.registerPanel\",\"args\":[]}".to_string(),
            "automations unimplemented {\"api\":\"ui.registerPanel\",\"args\":[1]}".to_string(),
            "secrets unimplemented {\"api\":\"http.route\",\"args\":[]}".to_string(),
        ];
        assert_eq!(
            unimplemented_apis(&records).into_iter().collect::<Vec<_>>(),
            vec!["automations:ui.registerPanel", "secrets:http.route"]
        );
    }

    fn healthy_probe() -> Value {
        json!({
            "process.version": "v22.0.0",
            "Buffer": "6262",
            "os.homedir": true,
            "child_process.execFile": "Linux",
            "child_process.spawn+stdio": { "code": 0, "out": "ping\n" },
            "fs.promises": "hello",
            "crypto.randomUUID": 36,
            "fetch": "function",
            "createRequire(node:path)": "function"
        })
    }

    fn outcome_of(entries: &[(String, Outcome, String)], key: &str) -> Outcome {
        entries.iter().find(|entry| entry.0 == key).unwrap().1
    }

    #[test]
    fn node_probe_regression_is_a_failure_unless_declared_unsupported() {
        let healthy = probe_entries(&healthy_probe(), &[]);
        assert!(healthy.iter().all(|entry| entry.1 == Outcome::Pass));

        let mut broken = healthy_probe();
        broken["Buffer"] = json!("ERROR: Buffer is not defined");
        broken["fs.promises"] = json!("goodbye");
        broken.as_object_mut().unwrap().remove("fetch");
        let entries = probe_entries(&broken, &[]);
        assert_eq!(outcome_of(&entries, "Buffer"), Outcome::Failure);
        assert_eq!(outcome_of(&entries, "fs.promises"), Outcome::Failure);
        assert_eq!(outcome_of(&entries, "fetch"), Outcome::Failure);
        assert_eq!(outcome_of(&entries, "os.homedir"), Outcome::Pass);

        let declared = probe_entries(&broken, &["Buffer"]);
        assert_eq!(outcome_of(&declared, "Buffer"), Outcome::Unsupported);
        assert_eq!(outcome_of(&declared, "fs.promises"), Outcome::Failure);
    }

    #[test]
    fn truncate_never_splits_a_multibyte_character() {
        let text = "ошибка".repeat(10);
        let cut = truncate(&text, 5);
        assert!(cut.starts_with("ош"));
        assert!(cut.ends_with(&format!("({} bytes)", text.len())));
        assert_eq!(truncate("short", 100), "short");
    }
}
