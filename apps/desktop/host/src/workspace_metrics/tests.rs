#![cfg(test)]
use super::*;
use crate::resource_owner::{
    CloseMode, ResourceScope, close_helpers, observations_for_attempt, prepare, protocol_command,
    spawn_process, spawn_protocol, stop,
};
use sdable_core::{ProjectId, authority::AttemptId};

fn scope(root: &std::path::Path, attempt: &str) -> ResourceScope {
    let workspace = root.join("workspace");
    std::fs::create_dir_all(&workspace).unwrap();
    let run_directory = root.join("attempts").join(format!("{attempt}::service"));
    ResourceScope {
        record_path: run_directory.join("resource-owner.json"),
        run_directory,
        workspace,
        project_id: "project".into(),
        attempt_id: attempt.into(),
        service_id: "service".into(),
        runtime_revision: 1,
        orchestration_directory: None,
        run_generation: Some("run".into()),
    }
}
fn row(pid: u32, parent: u32, group: u32, started: &str) -> Row {
    Row {
        parent,
        identity: ProcessMember {
            pid,
            group,
            status: "S".into(),
            started: started.into(),
        },
        metric: ProcessMetric {
            pid,
            name: "fixture".into(),
            cpu_cores: 0.25,
            rss_bytes: 1024,
        },
    }
}

#[test]
fn process_sample_preserves_units_identity_and_rejects_invalid_rows() {
    let row =
        parse("123 10 123 S Fri Oct 9 10:00:00 2026 150.0 2048 /Applications/My App").unwrap();
    assert_eq!(row.metric.cpu_cores, 1.5);
    assert_eq!(row.metric.rss_bytes, 2097152);
    assert_eq!(row.metric.name, "/Applications/My App");
    assert_eq!(row.identity.started, "Fri Oct 9 10:00:00 2026");
    assert!(parse("unavailable").is_none());
    assert!(parse("123 10 123 S Fri Oct 9 10:00:00 2026 NaN 2048 process").is_none());
}

#[cfg(unix)]
#[test]
fn process_sample_command_pins_c_locale_for_machine_readable_fields() {
    let command = process_sample_command();
    assert!(
        command.get_envs().any(|(key, value)| {
            key == std::ffi::OsStr::new("LC_ALL") && value == Some(std::ffi::OsStr::new("C"))
        }),
        "process sampling must not follow the user's locale"
    );
}

#[cfg(unix)]
#[test]
fn one_snapshot_selects_detached_groups_helpers_once_and_keeps_partial_identity_failure() {
    let root = tempfile::tempdir().unwrap();
    let scope = scope(root.path(), "attempt");
    let ticket = prepare(scope.clone()).unwrap();
    let identity = spawn_process(
        &ticket,
        "exec /bin/sleep 30",
        &scope.workspace,
        &[("PATH".into(), "/usr/bin:/bin".into())],
        &scope.run_directory.join("runtime.log"),
    )
    .unwrap();
    let mut helper_command = protocol_command(std::ffi::OsStr::new("/bin/sleep"));
    helper_command.arg("30");
    let (mut helper_child, activity) = spawn_protocol(&mut helper_command, &scope).unwrap();
    let helper_pid = helper_child.id();
    let mut owners = observations_for_attempt(
        root.path(),
        &ProjectId::from("project".to_owned()),
        &AttemptId::from("attempt".to_owned()),
    )
    .unwrap();
    let helper_identity = owners
        .resources
        .iter()
        .filter_map(|owner| owner.process.as_ref())
        .find(|identity| identity.supervisor_pid == helper_pid)
        .unwrap()
        .clone();
    let pid = identity.supervisor_pid;
    let sample = Snapshot {
        sampled_at_ms: 456,
        acquired: Instant::now(),
        rows: vec![
            row(8, 1, 8, "tilt"),
            row(pid, 1, pid, &identity.supervisor_started_at),
            row(pid + 1, 1, pid, "child"),
            row(
                helper_pid,
                1,
                helper_pid,
                &helper_identity.supervisor_started_at,
            ),
            row(99, 1, 99, "foreign"),
        ],
    };
    let duplicate = owners.resources[0].clone();
    owners.resources.push(duplicate);
    let good = select(&sample, &owners, Some(8), "generation".into(), vec![])
        .unwrap()
        .unwrap();
    assert_eq!(
        good.processes
            .iter()
            .map(|process| process.pid)
            .collect::<BTreeSet<_>>(),
        BTreeSet::from([8, pid, pid + 1, helper_pid])
    );
    assert_eq!(good.process_rss_bytes, 4096);
    assert_eq!(good.sampled_at_ms, 456);
    assert!(good.diagnostics.is_empty());
    owners
        .resources
        .last_mut()
        .unwrap()
        .process
        .as_mut()
        .unwrap()
        .supervisor_started_at = "reused".into();
    let partial = select(&sample, &owners, Some(8), "generation".into(), vec![])
        .unwrap()
        .unwrap();
    assert_eq!(partial.processes.len(), 4);
    assert_eq!(partial.diagnostics.len(), 1);
    let invalid = owners.resources.pop().unwrap();
    owners.resources = vec![invalid];
    assert!(select(&sample, &owners, None, "generation".into(), vec![]).is_err());
    assert!(close_helpers(&scope, CloseMode::Explicit).unwrap());
    helper_child.wait().unwrap();
    drop(activity);
    assert!(stop(&ticket, CloseMode::Explicit).unwrap());
}

#[test]
fn cached_observation_keeps_time_and_cannot_prove_new_owner_is_stopped() {
    let snapshot = Snapshot {
        #[cfg(windows)]
        jobs: job::Observations {
            owners: vec![ProcessIdentity {
                supervisor_pid: 2,
                supervisor_started_at: "birth".into(),
            }],
            ..Default::default()
        },
        sampled_at_ms: 123,
        acquired: Instant::now(),
        rows: vec![row(2, 1, 2, "birth")],
    };
    let identity = ProcessIdentity {
        supervisor_pid: 2,
        supervisor_started_at: "birth".into(),
    };
    assert!(usable_cache(
        &snapshot,
        std::slice::from_ref(&identity),
        None
    ));
    assert!(!usable_cache(
        &snapshot,
        &[ProcessIdentity {
            supervisor_pid: 3,
            ..identity.clone()
        }],
        None
    ));
    assert!(!usable_cache(
        &snapshot,
        &[ProcessIdentity {
            supervisor_started_at: "new-birth".into(),
            ..identity
        }],
        None
    ));
    assert!(!usable_cache(
        &snapshot,
        &[],
        Some(Instant::now() + Duration::from_secs(1))
    ));
    let owners = ResourceObservations {
        resources: vec![],
        failures: vec![],
    };
    let first = select(&snapshot, &owners, Some(2), "run".into(), vec![])
        .unwrap()
        .unwrap();
    let repeated = select(&snapshot, &owners, Some(2), "run".into(), vec![])
        .unwrap()
        .unwrap();
    assert_eq!(first.sampled_at_ms, repeated.sampled_at_ms);
    assert!(
        select(&snapshot, &owners, None, "run".into(), vec![])
            .unwrap()
            .is_none()
    );
    let error = ErrorScope::named("previewResourceManagementFailed").message("unknown helper");
    let partial = select(
        &snapshot,
        &owners,
        Some(2),
        "run".into(),
        vec![error.clone().into()],
    )
    .unwrap()
    .unwrap();
    assert_eq!(
        partial.diagnostics[0].completed().data["errorId"],
        error.error_id().unwrap()
    );
    let failed = select(
        &snapshot,
        &owners,
        None,
        "run".into(),
        vec![error.clone().into()],
    )
    .unwrap_err();
    let response =
        crate::response::transport_error(ErrorScope::named("get_attempt_resource_metrics"), failed);
    assert_eq!(response.error_id(), error.error_id());
}

#[test]
fn group_selection_retains_orphans_and_excludes_zombies() {
    let identity = ProcessIdentity {
        supervisor_pid: 2,
        supervisor_started_at: "birth".into(),
    };
    let alive = row(3, 1, 2, "child").identity;
    let mut zombie = row(4, 1, 2, "child").identity;
    zombie.status = "Z".into();
    assert_eq!(
        crate::resource_owner::group_members_in(&identity, &[alive.clone(), zombie]).unwrap(),
        vec![alive]
    );
}

#[cfg(unix)]
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "Synchronous test owns and receives the production sampling future."
)]
fn process_failure_diagnostics_reach_command_transport_and_sampling_recovers() {
    let mut invalid = Command::new("/bin/ps");
    invalid.args(["-o", "sdable_invalid_metric_field"]);
    let error = tauri::async_runtime::block_on(collect_snapshot(invalid))
        .err()
        .unwrap();
    let original = error
        .find_source::<sdable_core::error::ScopedError>()
        .unwrap();
    let id = original.error_id().unwrap().to_owned();
    let response = serde_json::to_value(crate::response::CommandError::capture(
        ErrorScope::named("get_attempt_resource_metrics"),
        error,
    ))
    .unwrap();
    assert_eq!(response["code"], 50104);
    assert_eq!(response["data"]["errorId"], id);
    let sample = &response["data"]["context"]["processSample"];
    assert_eq!(sample["stage"], "exit");
    assert_eq!(sample["program"], "/bin/ps");
    assert_eq!(
        sample["args"],
        serde_json::json!(["-o", "sdable_invalid_metric_field"])
    );
    assert!(sample["exitCode"].as_i64().is_some_and(|code| code != 0));
    assert!(sample["terminationSignal"].is_null());
    assert!(
        sample["stderr"]
            .as_str()
            .unwrap()
            .contains("sdable_invalid_metric_field")
    );
    assert_eq!(sample["stderrTruncated"], false);
    assert!(
        sample["location"]["file"]
            .as_str()
            .unwrap()
            .ends_with("workspace_metrics.rs")
    );
    assert!(sample["location"]["line"].as_u64().unwrap() > 0);
    assert!(sample["location"]["column"].as_u64().unwrap() > 0);
    let recovered =
        tauri::async_runtime::block_on(collect_snapshot(process_sample_command())).unwrap();
    assert!(!recovered.rows.is_empty());
}

#[cfg(unix)]
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "Synchronous test owns and receives the production sampling future."
)]
fn signal_termination_and_bounded_stderr_remain_distinct_from_exit_codes() {
    let mut command = Command::new("/bin/sh");
    command.args(["-c", "printf 'sampling interrupted' >&2; kill -TERM $$"]);
    let error = tauri::async_runtime::block_on(collect_snapshot(command))
        .err()
        .unwrap();
    let response =
        crate::response::transport_error(ErrorScope::named("get_attempt_resource_metrics"), error);
    let sample = &response.context["processSample"];
    assert_eq!(sample["stage"], "exit");
    assert_eq!(sample["terminationSignal"], libc::SIGTERM);
    assert!(sample["exitCode"].is_null());
    assert_eq!(sample["stderr"], "sampling interrupted");
    assert!(
        sample.get("shutdownRequested").is_none(),
        "a signal does not identify its sender"
    );

    let mut command = Command::new("/bin/sh");
    command.args([
        "-c",
        "i=0; while [ \"$i\" -lt 5000 ]; do printf x >&2; i=$((i+1)); done; exit 7",
    ]);
    let error = tauri::async_runtime::block_on(collect_snapshot(command))
        .err()
        .unwrap();
    let response =
        crate::response::transport_error(ErrorScope::named("get_attempt_resource_metrics"), error);
    let sample = &response.context["processSample"];
    assert_eq!(sample["exitCode"], 7);
    assert!(sample["terminationSignal"].is_null());
    assert_eq!(sample["stderrBytes"], 5000);
    assert_eq!(sample["stderr"].as_str().unwrap().len(), 4096);
    assert_eq!(sample["stderrTruncated"], true);
}

#[cfg(unix)]
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "Synchronous test owns and receives the production sampling future."
)]
fn sampling_diagnostics_distinguish_execution_decode_parse_and_empty_output() {
    let root = tempfile::tempdir().unwrap();
    let missing = Command::new(root.path().join("missing-sampler"));
    let error = tauri::async_runtime::block_on(collect_snapshot(missing))
        .err()
        .unwrap();
    assert!(error.find_source::<std::io::Error>().is_some());
    let response =
        crate::response::transport_error(ErrorScope::named("get_attempt_resource_metrics"), error);
    assert_eq!(response.context["processSample"]["stage"], "execute");
    for (script, stage) in [
        ("printf '\\377'", "decode"),
        ("printf 'invalid row'", "parse"),
        ("exit 0", "empty"),
    ] {
        let mut command = Command::new("/bin/sh");
        command.args(["-c", script]);
        let error = tauri::async_runtime::block_on(collect_snapshot(command))
            .err()
            .unwrap();
        let response = crate::response::transport_error(
            ErrorScope::named("get_attempt_resource_metrics"),
            error,
        );
        assert_eq!(response.context["processSample"]["stage"], stage);
        assert_eq!(response.context["processSample"]["exitCode"], 0);
        if stage == "parse" {
            assert_eq!(response.context["processSample"]["rowNumber"], 1);
        }
    }
}
