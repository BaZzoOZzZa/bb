use std::collections::BTreeSet;
use std::process::ExitCode;

use serde_json::Value;

pub const DEFAULT_EXPECTED_PLUGINS: &[&str] =
    &["thread-list", "automations", "secrets", "provider-claude-code"];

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
    if object.get("thrown")?.as_bool()? {
        let text = |key: &str| object.get(key).and_then(Value::as_str).unwrap_or("");
        Some(format!("{}: {}", text("name"), text("message")))
    } else {
        None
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
    }
}

pub fn probe_entries(value: &Value) -> Vec<(String, Outcome, String)> {
    let Some(object) = value.as_object() else {
        return vec![("result".into(), Outcome::Failure, value.to_string())];
    };
    object
        .iter()
        .map(|(key, entry)| match entry.as_str() {
            Some(text) if text.starts_with("ERROR:") => {
                (key.clone(), Outcome::Unsupported, text.to_string())
            }
            _ => (key.clone(), Outcome::Pass, entry.to_string()),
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
        None => DEFAULT_EXPECTED_PLUGINS.iter().map(|name| name.to_string()).collect(),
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

pub fn bundle_failure(required: bool, has_server: bool, has_host: bool) -> Option<&'static str> {
    if required && !has_server {
        Some("required plugin has no dist/server.js bundle")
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

    #[test]
    fn classify_separates_failure_from_expected_rejection() {
        let thrown = |message: &str| json!({ "thrown": true, "name": "CliError", "message": message });
        let cases: Vec<(&str, Expect, Result<Value, String>, Outcome)> = vec![
            ("success", Expect::Success, Ok(json!({ "ok": 1 })), Outcome::Pass),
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
            vec!["thread-list", "automations", "secrets", "provider-claude-code"]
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
        assert!(bundle_failure(true, false, true).is_some());
        assert!(bundle_failure(false, false, false).is_some());
        assert!(bundle_failure(false, false, true).is_none());
        assert!(bundle_failure(true, true, false).is_none());
    }

    #[test]
    fn sweep_report_fails_on_load_or_import_error() {
        assert_eq!(classify_sweep(&json!({ "pluginId": "a", "server": {} })).0, Outcome::Pass);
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

        let probe = json!({ "Buffer": "6262", "fetch": "ERROR: not available" });
        let outcomes: Vec<_> = probe_entries(&probe).into_iter().map(|(k, o, _)| (k, o)).collect();
        assert_eq!(
            outcomes,
            vec![
                ("Buffer".to_string(), Outcome::Pass),
                ("fetch".to_string(), Outcome::Unsupported)
            ]
        );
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
