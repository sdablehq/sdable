#![cfg(test)]
use super::*;
use crate::control_plane::{process, resource_closing::ResourceClosing};
use std::{process::Command, time::Instant};

fn isolated(name: &str) -> bool {
    if std::env::var_os("SDABLE_DISCOVERY_EXIT_TEST_CHILD").is_some() {
        return false;
    }
    let output = Command::new(std::env::current_exe().unwrap())
        .args([name, "--test-threads=1", "--nocapture", "--include-ignored"])
        .env("SDABLE_DISCOVERY_EXIT_TEST_CHILD", "1")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    true
}

fn wait_until(mut ready: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while !ready() {
        assert!(
            Instant::now() < deadline,
            "Provider fixture did not reach its boundary"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn consume(
    metadata: &mut AgentMetadataCache,
    adapter: &str,
    generation: u64,
    result: Result<Vec<agents::AgentModelOption>, ErrorInput>,
) -> Option<ScopedError> {
    let result = discovery_outcome(
        result
            .map(DiscoveryResult::Catalog)
            .map_err(|error| SCOPE.capture(error)),
    )
    .and_then(DiscoveryResult::catalog);
    let failure = result.as_ref().err().cloned();
    assert!(settle_catalog(metadata, adapter, generation, result));
    failure
}

fn finite_entry(adapter: &str, path: &Path) -> AgentMetadataCache {
    let mut metadata = AgentMetadataCache::default();
    metadata
        .record_initialized_runtime(
            adapter,
            &AgentConfiguration::default(),
            AgentRuntimeIdentity {
                executable_path: path.to_owned(),
                version: "1.0.0".into(),
                version_major: Some(1),
            },
        )
        .unwrap();
    metadata
}

#[test]
fn acp_discovery_close_and_reopen_use_the_original_connection_owner() {
    let mut fixture = Fixture::new();
    fixture.spec(json!({"models":["base"],"waitForClose":true}));
    let generation = fixture
        .metadata
        .begin_model_discovery("controlled-custom")
        .unwrap()
        .unwrap();
    let error = std::thread::scope(|scope| {
        let worker = scope.spawn(|| fixture.discover(agents::ModelDiscoveryBudget::default()));
        wait_until(|| {
            let log = fixture.directory.path().join("requests.jsonl");
            std::fs::read_to_string(log)
                .ok()
                .is_some_and(|log| log.contains("session/new"))
        });
        let report = fixture
            .sessions
            .request_close_agent_connections(Duration::from_secs(3))
            .unwrap();
        assert!(report.pending.is_empty());
        worker.join().unwrap().unwrap_err()
    });
    assert!(ResourceClosing::in_input(&error), "{error:?}");
    assert!(
        consume(
            &mut fixture.metadata,
            "controlled-custom",
            generation,
            Err(error)
        )
        .is_none()
    );
    assert_eq!(fixture.sessions.connection_work_count().unwrap(), 0);
    let denied = fixture
        .discover(agents::ModelDiscoveryBudget::default())
        .unwrap_err();
    assert!(ResourceClosing::in_input(&denied));
    fixture.sessions.resume_connection_admission();
    fixture.spec(json!({"models":["base","recovered"]}));
    fixture.round(DiscoveryRequest::Ensure);
    assert_eq!(fixture.ids(), ["base", "recovered"]);
    assert!(
        fixture
            .frames()
            .iter()
            .all(|frame| frame["method"] != "session/prompt")
    );
    fixture
        .sessions
        .close_agent_connections(Duration::from_secs(3))
        .unwrap();
}

#[test]
fn discovery_interruption_never_hides_a_handling_failure() {
    let stopped = SCOPE.capture(ResourceClosing::interrupted("fixture resource owner"));
    assert!(matches!(
        discovery_outcome(Err(stopped.clone())),
        Ok(DiscoveryResult::Stopped)
    ));
    let mut failed = stopped;
    let cleanup = ErrorScope::named("agentTransportFailed").message("fixture cleanup failed");
    let cleanup_id = cleanup.error_id().unwrap().to_owned();
    failed.handling_failed(cleanup);
    let primary_id = failed.error_id().unwrap().to_owned();
    let Err(retained) = discovery_outcome(Err(failed)) else {
        panic!("cleanup failure was hidden")
    };
    assert_eq!(retained.error_id(), Some(primary_id.as_str()));
    assert_eq!(
        retained.diagnostic_data()["handlingErrors"][0]["data"]["errorId"],
        cleanup_id
    );
}

#[test]
#[ignore = "Runs an installed Agent model query and closes its owned process; requires explicit executable and Node paths; sends no prompt"]
fn live_provider_model_discovery_exit_settles_pending() {
    if isolated("live_provider_model_discovery_exit_settles_pending") {
        return;
    }
    let adapter = std::env::var("SDABLE_LIVE_AGENT").expect("explicit Agent adapter");
    let executable = std::env::var("SDABLE_LIVE_EXECUTABLE").expect("explicit Agent executable");
    let node = std::env::var("SDABLE_LIVE_NODE").expect("explicit Node executable");
    let mut metadata = finite_entry(&adapter, Path::new(&executable));
    let generation = metadata.begin_model_discovery(&adapter).unwrap().unwrap();
    let entry = metadata.configured_entry(&adapter).unwrap().clone();
    let worker = std::thread::spawn(move || {
        discover_catalog(
            &SessionController::default(),
            &entry,
            None,
            Some(Path::new(&node)),
            None,
            None,
            agents::ModelDiscoveryBudget::default(),
        )
    });
    wait_until(|| process::active_process_ids().is_ok_and(|ids| !ids.is_empty()));
    assert!(
        tauri::async_runtime::block_on(process::request_close(Duration::from_secs(5)))
            .unwrap()
            .is_empty()
    );
    assert!(consume(&mut metadata, &adapter, generation, worker.join().unwrap()).is_none());
    assert_eq!(
        metadata.model_discovery[&adapter].state,
        agents::ModelDiscoveryState::Pending
    );
    assert!(metadata.model_discovery[&adapter].diagnostic.is_none());
    assert!(process::active_process_ids().unwrap().is_empty());
    println!(
        "live model discovery exit: adapter={adapter}, state=Pending, diagnostic=none, ownedProcesses=0"
    );
}
