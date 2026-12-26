use std::collections::BTreeSet;
use std::time::Duration;

use bb_client::http::RawRequest;
use bb_client::{BbClient, ClientError};
use bb_wire::common::JsonValue;
use bb_wire::environment::{
    DiffFileEntry, DiffFileLoadMode, DiffPatchFile, Environment, EnvironmentDiffFilesResponse,
    EnvironmentDiffPatchRequest, EnvironmentPullRequestResponse, EnvironmentStatus,
    EnvironmentStatusResponse, GitBranchOptions, GitDiffFileChangeKind, GitFileSideResult,
    GitPatchResult, Host, HostStatus, WorkspaceDiffTarget,
};
use bb_wire::interaction::ThreadPendingInteractionsResponse;
use bb_wire::plugin::{
    GIT_PLUGIN_ID, PULL_REQUEST_PLUGIN_ID, PluginContributionsResponse, PluginListResponse,
};
use bb_wire::project::{ProjectWithThreadsResponse, SidebarBootstrapResponse, ThreadSection};
use bb_wire::queue::ThreadQueuedMessageListResponse;
use bb_wire::routes::{
    Route, environments, hosts, plugins, projects, system, terminals, thread_sections, threads,
};
use bb_wire::system::{
    ProviderInfo, SystemConfigResponse, SystemEnvironmentProvidersResponse,
    SystemExecutionOptionsResponse, SystemProviderCatalogEntry,
};
use bb_wire::terminal::TerminalListResponse;
use bb_wire::thread::{ThreadContextResponse, ThreadListResponse, ThreadResponse};
use bb_wire::thread_list::{LIST_PREFERENCES_METHOD, PreferenceKey, THREAD_LIST_PLUGIN_ID};
use bb_wire::timeline::{ThreadTimelineResponse, TimelineRow};
use futures::future::join_all;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::json;

use crate::automation_data::{OverviewResponse, PLUGIN_ID as AUTOMATIONS_PLUGIN_ID};

pub const CHECK_TIMEOUT: Duration = Duration::from_secs(20);
const SAMPLED_THREADS: usize = 5;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Matches,
    Skipped(String),
    Drift(Vec<String>),
    Failed(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContractCheck {
    pub name: String,
    pub outcome: Outcome,
}

impl ContractCheck {
    fn new(name: &str, outcome: Outcome) -> Self {
        Self {
            name: name.to_owned(),
            outcome,
        }
    }

    fn skipped(name: &str, reason: &str) -> Self {
        Self::new(name, Outcome::Skipped(reason.to_owned()))
    }
}

fn collect_drift(raw: &JsonValue, typed: &JsonValue, path: &str, found: &mut BTreeSet<String>) {
    match (raw, typed) {
        (JsonValue::Object(raw), JsonValue::Object(typed)) => {
            for (key, typed) in typed {
                let path = if path.is_empty() {
                    key.clone()
                } else {
                    format!("{path}.{key}")
                };
                match raw.get(key) {
                    Some(raw) => collect_drift(raw, typed, &path, found),
                    None if typed.is_null() => {}
                    None => {
                        found.insert(format!("{path} is missing"));
                    }
                }
            }
        }
        (JsonValue::Array(raw), JsonValue::Array(typed)) => {
            for (raw, typed) in raw.iter().zip(typed) {
                collect_drift(raw, typed, &format!("{path}[]"), found);
            }
        }
        (JsonValue::String(raw), JsonValue::String(typed)) => {
            if raw != typed && typed == "unknown" {
                found.insert(format!("{path} has the unknown value {raw:?}"));
            }
        }
        (raw, typed) => {
            if std::mem::discriminant(raw) != std::mem::discriminant(typed) {
                found.insert(format!("{path} has an unexpected type"));
            }
        }
    }
}

pub fn drift<T: Serialize>(raw: &JsonValue, typed: &T) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    match serde_json::to_value(typed) {
        Ok(typed) => collect_drift(raw, &typed, "", &mut found),
        Err(error) => {
            found.insert(format!("cannot be compared: {error}"));
        }
    }
    found
}

fn unknown_rows(rows: &[TimelineRow], found: &mut BTreeSet<String>) {
    for row in rows {
        if row.is_unknown() {
            let raw = serde_json::to_value(row).unwrap_or_default();
            let field = |name: &str| raw.get(name).and_then(JsonValue::as_str).unwrap_or("?");
            found.insert(format!(
                "rows have the unknown kind {}/{}",
                field("kind"),
                field("workKind")
            ));
        }
        unknown_rows(row.nested_rows().unwrap_or_default(), found);
    }
}

fn outcome(found: BTreeSet<String>) -> Outcome {
    if found.is_empty() {
        Outcome::Matches
    } else {
        Outcome::Drift(found.into_iter().collect())
    }
}

fn compare<T: Serialize + DeserializeOwned>(
    raw: Result<JsonValue, String>,
    extra: impl FnOnce(&T, &mut BTreeSet<String>),
) -> (Outcome, Option<T>) {
    let raw = match raw {
        Ok(raw) => raw,
        Err(error) => return (Outcome::Failed(error), None),
    };
    match serde_json::from_value::<T>(raw.clone()) {
        Ok(typed) => {
            let mut found = drift(&raw, &typed);
            extra(&typed, &mut found);
            (outcome(found), Some(typed))
        }
        Err(error) => (Outcome::Failed(format!("cannot be read: {error}")), None),
    }
}

async fn bounded(
    request: impl Future<Output = Result<JsonValue, ClientError>>,
) -> Result<JsonValue, String> {
    match tokio::time::timeout(CHECK_TIMEOUT, request).await {
        Ok(result) => result.map_err(|error| error.to_string()),
        Err(_) => Err(format!("no answer in {} s", CHECK_TIMEOUT.as_secs())),
    }
}

async fn get(client: &BbClient, route: Route, query: JsonValue) -> Result<JsonValue, String> {
    bounded(async {
        client
            .execute_json(&RawRequest::api(&route).with_query(&query)?)
            .await
    })
    .await
}

async fn rpc(
    client: &BbClient,
    plugin_id: &str,
    method: &str,
    input: JsonValue,
) -> Result<JsonValue, String> {
    bounded(client.plugin_rpc(plugin_id, method, &input)).await
}

async fn read<T: Serialize + DeserializeOwned>(
    client: &BbClient,
    name: &str,
    route: Route,
    query: JsonValue,
) -> (ContractCheck, Option<T>) {
    let (outcome, value) = compare(get(client, route, query).await, |_: &T, _| {});
    (ContractCheck::new(name, outcome), value)
}

async fn check<T: Serialize + DeserializeOwned>(
    client: &BbClient,
    name: &str,
    route: Route,
) -> ContractCheck {
    read::<T>(client, name, route, json!({})).await.0
}

async fn timelines(client: &BbClient, thread_ids: &[String]) -> ContractCheck {
    let name = "timeline";
    if thread_ids.is_empty() {
        return ContractCheck::skipped(name, "no threads");
    }
    let responses = join_all(thread_ids.iter().map(|id| {
        get(
            client,
            threads::timeline(id),
            json!({ "segmentLimit": 10, "includeNestedRows": true }),
        )
    }))
    .await;
    let mut found = BTreeSet::new();
    for response in responses {
        let (result, _) = compare(response, |timeline: &ThreadTimelineResponse, found| {
            unknown_rows(&timeline.rows, found)
        });
        match result {
            Outcome::Drift(drift) => found.extend(drift),
            Outcome::Failed(error) => return ContractCheck::new(name, Outcome::Failed(error)),
            Outcome::Matches | Outcome::Skipped(_) => {}
        }
    }
    ContractCheck::new(name, outcome(found))
}

async fn thread_checks(client: &BbClient, thread_ids: &[String]) -> Vec<ContractCheck> {
    let Some(id) = thread_ids.first() else {
        return vec![ContractCheck::skipped("thread", "no threads")];
    };
    let (timeline, thread, interactions, queued, context, terminals) = futures::join!(
        timelines(client, thread_ids),
        check::<ThreadResponse>(client, "thread", threads::get(id)),
        check::<ThreadPendingInteractionsResponse>(
            client,
            "pending requests",
            threads::interactions(id)
        ),
        check::<ThreadQueuedMessageListResponse>(
            client,
            "queued messages",
            threads::queued_messages(id)
        ),
        check::<ThreadContextResponse>(client, "thread context", threads::context(id)),
        read::<TerminalListResponse>(
            client,
            "terminals",
            terminals::list(),
            json!({ "threadId": id })
        ),
    );
    vec![timeline, thread, interactions, queued, context, terminals.0]
}

pub fn git_environment<'a>(
    environments: &'a [Environment],
    hosts: &[Host],
) -> Option<&'a Environment> {
    environments
        .iter()
        .filter(|environment| {
            environment.is_git_repo
                && environment.path.is_some()
                && environment.status == EnvironmentStatus::Ready
                && hosts.iter().any(|host| {
                    host.id == environment.host_id && host.status == HostStatus::Connected
                })
        })
        .max_by_key(|environment| environment.updated_at)
}

fn unavailable(message: &str) -> String {
    format!("the workspace is not readable: {message}")
}

async fn git_files(client: &BbClient, id: &str) -> Vec<ContractCheck> {
    let target = WorkspaceDiffTarget::Uncommitted;
    let raw = rpc(
        client,
        GIT_PLUGIN_ID,
        "files",
        json!({ "environmentId": id, "target": target, "ignoreWhitespace": false }),
    )
    .await;
    let (result, response) = compare(raw, |response: &EnvironmentDiffFilesResponse, found| {
        if matches!(response, EnvironmentDiffFilesResponse::Unknown(_)) {
            found.insert("outcome is unknown".into());
        }
    });
    let mut checks = vec![ContractCheck::new("git diff files", result)];
    let files = match response {
        Some(EnvironmentDiffFilesResponse::Available { files, .. }) => files,
        _ => Vec::new(),
    };
    let sample = |accept: fn(&DiffFileEntry) -> bool| files.iter().find(|file| accept(file));
    checks.push(
        match sample(|file| file.load_mode == DiffFileLoadMode::Auto) {
            Some(file) => {
                let request = EnvironmentDiffPatchRequest {
                    target,
                    files: vec![DiffPatchFile {
                        path: file.path.clone(),
                        revision: file.revision.clone(),
                    }],
                };
                let keys = request.keys(id);
                let raw = rpc(client, GIT_PLUGIN_ID, "patches", json!({ "keys": keys }))
                    .await
                    .map(|rows| rows.get(&keys[0]).cloned().unwrap_or_default());
                let (result, _) = compare(raw, |patch: &GitPatchResult, found| {
                    if matches!(patch, GitPatchResult::Unknown(_)) {
                        found.insert("the requested patch is missing or unknown".into());
                    }
                });
                ContractCheck::new("git diff patches", result)
            }
            None => ContractCheck::skipped("git diff patches", "no uncommitted changes to read"),
        },
    );
    checks.push(
        match sample(|file| file.change_kind != GitDiffFileChangeKind::Deleted && !file.binary) {
            Some(file) => {
                let raw = rpc(
                    client,
                    GIT_PLUGIN_ID,
                    "fileSide",
                    json!({
                        "environmentId": id,
                        "query": { "target": "uncommitted", "path": file.path, "side": "new" },
                    }),
                )
                .await;
                let (result, _) = compare(raw, |file: &GitFileSideResult, found| {
                    if matches!(file, GitFileSideResult::Unknown(_)) {
                        found.insert("outcome is unknown".into());
                    }
                });
                ContractCheck::new("git file preview", result)
            }
            None => ContractCheck::skipped("git file preview", "no uncommitted changes to read"),
        },
    );
    checks
}

async fn git_checks(client: &BbClient, environment: Option<&Environment>) -> Vec<ContractCheck> {
    let Some(environment) = environment else {
        return vec![ContractCheck::skipped(
            "git",
            "no ready git environment on a connected machine",
        )];
    };
    let id = environment.id.as_str();
    let (status, files, branches, pull_request) = futures::join!(
        rpc(
            client,
            GIT_PLUGIN_ID,
            "workspaceStatus",
            json!({ "environmentId": id })
        ),
        git_files(client, id),
        rpc(
            client,
            GIT_PLUGIN_ID,
            "branches",
            json!({ "environmentId": id, "limit": 5 })
        ),
        rpc(
            client,
            PULL_REQUEST_PLUGIN_ID,
            "pullRequests",
            json!({ "keys": [id] })
        ),
    );
    let (status, _) = compare(
        status,
        |status: &EnvironmentStatusResponse, found| match status {
            EnvironmentStatusResponse::Unknown(_) => {
                found.insert("outcome is unknown".into());
            }
            EnvironmentStatusResponse::Unavailable { failure } => {
                found.insert(unavailable(&failure.message));
            }
            _ => {}
        },
    );
    let (branches, _) = compare(branches, |_: &GitBranchOptions, _| {});
    let (pull_request, _) = compare(
        pull_request.map(|rows| rows.get(id).cloned().unwrap_or_default()),
        |row: &EnvironmentPullRequestResponse, found| {
            if matches!(row, EnvironmentPullRequestResponse::Unknown(_)) {
                found.insert("the requested row is missing or unknown".into());
            }
        },
    );
    let mut checks = vec![ContractCheck::new("git status", status)];
    checks.extend(files);
    checks.push(ContractCheck::new("git branches", branches));
    checks.push(ContractCheck::new("pull request", pull_request));
    checks
}

async fn sidebar_preferences(client: &BbClient) -> ContractCheck {
    let raw = rpc(
        client,
        THREAD_LIST_PLUGIN_ID,
        LIST_PREFERENCES_METHOD,
        JsonValue::Null,
    )
    .await;
    ContractCheck::new(
        "sidebar preferences",
        match raw {
            Err(error) => Outcome::Failed(error),
            Ok(raw) => outcome(
                PreferenceKey::ALL
                    .iter()
                    .filter(|key| raw["preferences"].get(key.as_str()).is_none())
                    .map(|key| format!("preferences.{} is missing", key.as_str()))
                    .collect(),
            ),
        },
    )
}

async fn automations(client: &BbClient) -> ContractCheck {
    let raw = rpc(
        client,
        AUTOMATIONS_PLUGIN_ID,
        "automations_overview",
        JsonValue::Null,
    )
    .await;
    ContractCheck::new(
        "automations",
        match raw.map(serde_json::from_value::<OverviewResponse>) {
            Ok(Ok(_)) => Outcome::Matches,
            Ok(Err(error)) => Outcome::Failed(format!("cannot be read: {error}")),
            Err(error) => Outcome::Failed(error),
        },
    )
}

pub async fn check_contract(client: &BbClient) -> Vec<ContractCheck> {
    let ((threads_check, recent), (environments_check, known), (hosts_check, machines)) = futures::join!(
        read::<ThreadListResponse>(client, "threads", threads::list(), json!({ "limit": 40 })),
        read::<Vec<Environment>>(client, "environments", environments::list(), json!({})),
        read::<Vec<Host>>(client, "machines", hosts::list(), json!({})),
    );
    let thread_ids: Vec<String> = recent
        .unwrap_or_default()
        .into_iter()
        .take(SAMPLED_THREADS)
        .map(|entry| entry.thread.id)
        .collect();
    let known = known.unwrap_or_default();
    let environment = git_environment(&known, machines.as_deref().unwrap_or_default());
    let (server, sidebar, thread, git, preferences, automations) = futures::join!(
        async {
            let (config, options, providers, catalog, environments) = futures::join!(
                check::<SystemConfigResponse>(client, "server settings", system::config()),
                check::<SystemExecutionOptionsResponse>(
                    client,
                    "models",
                    system::execution_options()
                ),
                check::<Vec<ProviderInfo>>(client, "providers", system::providers()),
                check::<Vec<SystemProviderCatalogEntry>>(
                    client,
                    "provider catalog",
                    system::provider_catalog()
                ),
                check::<SystemEnvironmentProvidersResponse>(
                    client,
                    "environment options",
                    system::environment_providers()
                ),
            );
            [config, options, providers, catalog, environments]
        },
        async {
            let (bootstrap, projects, sections, plugins, contributions) = futures::join!(
                check::<SidebarBootstrapResponse>(client, "sidebar", projects::sidebar_bootstrap()),
                read::<Vec<ProjectWithThreadsResponse>>(
                    client,
                    "projects",
                    projects::list(),
                    json!({ "include": "threads" })
                ),
                check::<Vec<ThreadSection>>(client, "sections", thread_sections::list()),
                check::<PluginListResponse>(client, "plugins", plugins::list()),
                check::<PluginContributionsResponse>(
                    client,
                    "plugin commands",
                    plugins::contributions()
                ),
            );
            [bootstrap, projects.0, sections, plugins, contributions]
        },
        thread_checks(client, &thread_ids),
        git_checks(client, environment),
        sidebar_preferences(client),
        automations(client),
    );
    let mut checks = vec![threads_check, environments_check, hosts_check];
    checks.extend(server);
    checks.extend(sidebar);
    checks.extend(thread);
    checks.extend(git);
    checks.push(preferences);
    checks.push(automations);
    checks
}

#[cfg(test)]
mod tests {
    use super::*;
    use bb_wire::environment::PullRequestState;

    #[test]
    fn missing_fields_and_unknown_values_are_reported_with_their_path() {
        let raw = json!([
            { "id": "env_1", "status": "ready", "lifecycle": { "phase": "hibernating" } }
        ]);
        let typed: Vec<Environment> = serde_json::from_value(raw.clone()).unwrap();
        let found = drift(&raw, &typed);
        assert!(found.contains("[].projectId is missing"), "{found:?}");
        assert!(
            found.contains("[].lifecycle.phase has the unknown value \"hibernating\""),
            "{found:?}"
        );
        assert!(
            !found.iter().any(|entry| entry.contains("branchName")),
            "optional fields may be absent: {found:?}"
        );
    }

    #[test]
    fn server_fields_the_client_does_not_read_are_not_drift() {
        let raw = json!({ "message": "done", "addedLater": 1 });
        let typed: bb_wire::environment::PullRequestActionReply =
            serde_json::from_value(raw.clone()).unwrap();
        assert!(drift(&raw, &typed).is_empty());
    }

    #[test]
    fn unknown_timeline_rows_are_found_inside_turns() {
        let rows: Vec<TimelineRow> = serde_json::from_value(json!([
            { "kind": "turn", "id": "t", "children": [
                { "kind": "work", "workKind": "teleport", "id": "w" }
            ] }
        ]))
        .unwrap();
        let mut found = BTreeSet::new();
        unknown_rows(&rows, &mut found);
        assert_eq!(
            found.into_iter().collect::<Vec<_>>(),
            ["rows have the unknown kind work/teleport"]
        );
    }

    #[test]
    fn unreadable_and_unreachable_responses_fail() {
        let (result, value) = compare(Ok(json!("text")), |_: &Vec<Host>, _| {});
        assert!(matches!(result, Outcome::Failed(_)));
        assert!(value.is_none());
        let (result, _) = compare(Err("404".into()), |_: &PullRequestState, _| {});
        assert_eq!(result, Outcome::Failed("404".into()));
    }

    #[test]
    fn git_checks_use_the_latest_ready_repository_on_a_connected_machine() {
        let environment = |id: &str, host: &str, updated_at: i64| Environment {
            id: id.into(),
            host_id: host.into(),
            path: Some("/work".into()),
            is_git_repo: true,
            status: EnvironmentStatus::Ready,
            updated_at,
            ..Environment::default()
        };
        let host = |id: &str, status: HostStatus| Host {
            id: id.into(),
            status,
            ..Host::default()
        };
        let mut folder = environment("folder", "on", 40);
        folder.is_git_repo = false;
        let environments = [
            environment("old", "on", 10),
            environment("new", "on", 20),
            environment("offline", "off", 30),
            folder,
        ];
        let hosts = [
            host("on", HostStatus::Connected),
            host("off", HostStatus::Disconnected),
        ];
        assert_eq!(
            git_environment(&environments, &hosts).map(|found| found.id.as_str()),
            Some("new")
        );
        assert!(git_environment(&environments, &[]).is_none());
    }
}
