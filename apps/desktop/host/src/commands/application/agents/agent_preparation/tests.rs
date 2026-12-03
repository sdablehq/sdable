#![cfg(test)]
use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};

fn input(generation: u64) -> PreparationInput {
    PreparationInput::from_configuration(
        "opencode",
        &agents::AgentConfiguration::default(),
        sdable_core::node_runtime::NodeRuntimeConfiguration::default(),
        generation,
    )
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "Synchronous test root owns and awaits the shared preparation round"
)]
fn concurrent_waiters_share_failure_and_only_a_later_request_retries() {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async {
            let mut owner = AgentPreparations::default();
            let executions = AtomicUsize::new(0);
            let (first, started) =
                owner.join_or_start("opencode", input(0), PreparationIntent::Business, |_| false);
            assert!(started);
            executions.fetch_add(1, Ordering::SeqCst);
            let (second, started) =
                owner.join_or_start("opencode", input(0), PreparationIntent::Business, |_| false);
            assert!(!started);
            assert!(Arc::ptr_eq(&first, &second));
            let departed = first.wait();
            drop(departed);
            let failure = SCOPE.message("controlled protocol failure");
            let id = failure.error_id().map(str::to_owned);
            first.complete(Err(AgentPreparationError::Failed(failure.into())));
            for round in [first, second] {
                let Err(error) = round.wait().await else {
                    panic!("expected shared failure")
                };
                assert_eq!(SCOPE.capture(error.into_error()).error_id(), id.as_deref());
            }
            assert_eq!(executions.load(Ordering::SeqCst), 1);
            let (_, started) =
                owner.join_or_start("opencode", input(0), PreparationIntent::Business, |_| false);
            assert!(started, "explicit request after failure may prepare again");
        });
}

#[test]
fn failed_probe_attempt_releases_by_owner_instead_of_connection_identity() {
    let prepared = Err(AgentPreparationError::Failed(
        SCOPE
            .message("prepare failed after creating its transport")
            .into(),
    ));
    assert!(
        probe_release_target(&prepared).is_none(),
        "a failed preparation must select owner-based cleanup"
    );
}

#[test]
fn probe_release_failure_is_recorded_before_connection_publication() {
    use crate::agent_runtime::{AgentConnectionAttemptState, SessionController};

    let controller = SessionController::default();
    controller.begin_connection("opencode");
    let error: ErrorInput = SCOPE.message("probe transport release pending").into();
    let mut published = None;
    publish_probe_release_failure(&controller, "opencode", &error, || {
        published = controller.connection_attempt_state("opencode");
    });
    assert!(
        matches!(
            published,
            Some(AgentConnectionAttemptState::Failed(ref shown))
                if shown.as_error().to_string().contains("release pending")
        ),
        "the publication must observe the recorded failure"
    );
    assert!(matches!(
        controller.connection_attempt_state("opencode"),
        Some(AgentConnectionAttemptState::Failed(_))
    ));
}

#[test]
fn business_shares_an_in_flight_probe_round_but_not_a_settled_one() {
    let mut owner = AgentPreparations::default();
    let (probe, started) =
        owner.join_or_start("opencode", input(0), PreparationIntent::Probe, |_| false);
    assert!(started);
    let (business, started) =
        owner.join_or_start("opencode", input(0), PreparationIntent::Business, |_| false);
    assert!(
        !started && Arc::ptr_eq(&probe, &business),
        "business preparation shares an in-flight verification initialization"
    );
    assert!(
        probe
            .business_joined
            .load(std::sync::atomic::Ordering::Acquire)
    );

    probe.complete(Ok(PreparedAgent {
        connection: crate::agent_runtime::PreparedAgentConnection::test_placeholder(0),
        node: None,
    }));
    let (settled_probe_business, started) =
        owner.join_or_start("opencode", input(0), PreparationIntent::Business, |_| true);
    assert!(
        started && !Arc::ptr_eq(&probe, &settled_probe_business),
        "a settled probe round is not joined because its transport may be released"
    );
    assert_eq!(settled_probe_business.intent, PreparationIntent::Business);
    let (sharing_probe, started) =
        owner.join_or_start("opencode", input(0), PreparationIntent::Probe, |_| false);
    assert!(
        !started && Arc::ptr_eq(&sharing_probe, &settled_probe_business),
        "a probe may borrow a business round and releases nothing"
    );
}

#[test]
fn changed_effective_input_does_not_join_an_old_round() {
    let mut owner = AgentPreparations::default();
    let (old, _) =
        owner.join_or_start("opencode", input(0), PreparationIntent::Business, |_| false);
    for changed in [
        PreparationInput {
            runtime: Some("different".into()),
            ..input(0)
        },
        PreparationInput {
            authentication: Some("api-key".into()),
            ..input(0)
        },
        input(1),
    ] {
        let (next, started) =
            owner.join_or_start("opencode", changed, PreparationIntent::Business, |_| false);
        assert!(started);
        assert!(!Arc::ptr_eq(&old, &next));
    }
    old.complete(Err(AgentPreparationError::Failed(
        SCOPE.message("late old failure").into(),
    )));
    assert!(owner.rounds["opencode"].result.borrow().is_none());
}

#[test]
fn invalidated_reader_cannot_begin_or_replace_a_new_preparation_round() {
    use crate::agent_runtime::{AgentConnectionAttemptState, SessionController};
    use std::sync::Barrier;

    for change_configuration in [false, true] {
        for begin_replacement in [false, true] {
            let configuration = Arc::new(Mutex::new(agents::AgentConfiguration::default()));
            let node = sdable_core::node_runtime::NodeRuntimeConfiguration::default();
            let sessions = Arc::new(SessionController::default());
            let preparations = Arc::new(Mutex::new(AgentPreparations::default()));
            let read = Arc::new(Barrier::new(2));
            let resume = Arc::new(Barrier::new(2));
            let worker = {
                let configuration = Arc::clone(&configuration);
                let node = node.clone();
                let sessions = Arc::clone(&sessions);
                let preparations = Arc::clone(&preparations);
                let read = Arc::clone(&read);
                let resume = Arc::clone(&resume);
                std::thread::spawn(move || {
                    let old = {
                        let configuration = configuration.lock().unwrap();
                        PreparationInput::from_configuration(
                            "opencode",
                            &configuration,
                            node.clone(),
                            sessions.preparation_generation("opencode").unwrap(),
                        )
                    };
                    read.wait();
                    resume.wait();
                    let current = configuration.lock().unwrap();
                    old.begin_round(
                        &current,
                        &node,
                        &sessions,
                        &preparations,
                        "opencode",
                        PreparationIntent::Business,
                    )
                    .is_err()
                })
            };
            read.wait();
            let (current_input, replacement) = {
                let mut current = configuration.lock().unwrap();
                if change_configuration {
                    current
                        .runtime_selections
                        .insert("opencode".into(), "replacement".into());
                }
                sessions.invalidate("opencode");
                let input = PreparationInput::from_configuration(
                    "opencode",
                    &current,
                    node.clone(),
                    sessions.preparation_generation("opencode").unwrap(),
                );
                let replacement = begin_replacement.then(|| {
                    let (round, started) = input
                        .begin_round(
                            &current,
                            &node,
                            &sessions,
                            &preparations,
                            "opencode",
                            PreparationIntent::Business,
                        )
                        .unwrap();
                    assert!(started);
                    round
                });
                (input, replacement)
            };
            resume.wait();
            assert!(
                worker.join().unwrap(),
                "the stale reader must be rejected before publishing"
            );
            if let Some(replacement) = replacement {
                assert!(Arc::ptr_eq(
                    &preparations.lock().unwrap().rounds["opencode"],
                    &replacement
                ));
                assert!(replacement.result.borrow().is_none());
                assert!(matches!(
                    sessions.connection_attempt_state("opencode"),
                    Some(AgentConnectionAttemptState::Connecting)
                ));
                let failure = SCOPE.message("current preparation failure");
                let current = configuration.lock().unwrap();
                current_input
                    .publish_to(&current, &node, &sessions, "opencode", || {
                        sessions.finish_connection("opencode", &Err(failure.clone().into()));
                        Ok(())
                    })
                    .unwrap();
                replacement.complete(Err(AgentPreparationError::Failed(failure.into())));
                let (_, started) = current_input
                    .begin_round(
                        &current,
                        &node,
                        &sessions,
                        &preparations,
                        "opencode",
                        PreparationIntent::Business,
                    )
                    .unwrap();
                assert!(started, "the current input still permits an explicit retry");
                current_input
                    .publish_to(&current, &node, &sessions, "opencode", || {
                        sessions.finish_connection("opencode", &Ok(()));
                        Ok(())
                    })
                    .unwrap();
                assert!(sessions.connection_attempt_state("opencode").is_none());
            } else {
                assert!(preparations.lock().unwrap().rounds.is_empty());
                assert!(sessions.connection_attempt_state("opencode").is_none());
            }
        }
    }
}

#[test]
fn preparation_failure_remains_primary_when_its_publication_also_fails() {
    let original = SCOPE.message("protocol initialize failed");
    let id = original.error_id().map(str::to_owned);
    let result = preserve_settlement_failure(
        Err(AgentPreparationError::Failed(original.into())),
        Err(SCOPE.message("metadata lock poisoned").into()),
    );
    let Err(failure) = result else {
        panic!("expected failure")
    };
    let failure = SCOPE.capture(failure.into_error());
    assert_eq!(failure.error_id(), id.as_deref());
    assert_eq!(failure.technical_detail, "protocol initialize failed");
    assert_eq!(
        failure.diagnostic_data()["handlingErrors"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

#[cfg(unix)]
pub(in crate::commands) fn peer() -> (tempfile::TempDir, PathBuf) {
    use std::os::unix::fs::PermissionsExt;
    let root = tempfile::tempdir().unwrap();
    let script = root.path().join("peer.mjs");
    std::fs::write(&script, r#"#!/usr/bin/env node
import { createInterface } from 'node:readline';
import { appendFileSync, existsSync, writeFileSync, watch } from 'node:fs';
import { once } from 'node:events';
import { dirname, join } from 'node:path';
const root = dirname(process.argv[1]);
if (process.argv.includes('--version')) {
 appendFileSync(join(root,'node-probes'), 'probe\n');
 process.stdout.write('v22.20.0\n');
 process.exit(0);
}
if (process.argv.includes('models')) {
 process.stdout.write('fixture/model\n'+JSON.stringify({id:'model',providerID:'fixture',name:'Fixture model'})+'\n');
 process.exit(0);
}
createInterface({input:process.stdin}).on('line', async line => {
 const request=JSON.parse(line);
 if(request.method==='initialize') {
  appendFileSync(join(root,'initializations'), 'initialize\n');
  writeFileSync(join(root,'started'), '');
  const changes=watch(root);
  try { while(existsSync(join(root,'hold'))) await once(changes,'change'); }
  finally { changes.close(); }
  if(existsSync(join(root,'fail'))) {
   process.stdout.write(JSON.stringify({jsonrpc:'2.0',id:request.id,error:{code:-32603,message:'controlled initialize failure'}})+'\n');
   return;
  }
  process.stdout.write(JSON.stringify({jsonrpc:'2.0',id:request.id,result:{protocolVersion:1,agentInfo:{name:'OpenCode',version:'fixture'},agentCapabilities:{}}})+'\n');
 }
});
"#).unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    (root, script)
}

#[cfg(unix)]
pub(in crate::commands) fn initialize(
    controller: &crate::agent_runtime::SessionController,
    script: &std::path::Path,
    generation: u64,
) -> Result<PreparedAgentConnection, ErrorInput> {
    controller.prepare_at_generation(
        "opencode",
        generation,
        script,
        None,
        Some(std::path::Path::new("node")),
        None,
        Some(script),
        None,
    )
}

#[cfg(unix)]
#[test]
fn ready_round_reuses_only_its_live_connection_and_invalidated_input_cannot_start() {
    let (root, script) = peer();
    let mut configuration = sdable_core::node_runtime::NodeRuntimeConfiguration::default();
    configuration.select(Some(script.clone()));
    let observed = sdable_core::node_runtime::detect_node_runtime(
        crate::control_plane::process::command_executor().as_ref(),
        &configuration,
    )
    .unwrap();
    configuration.record_discovered(&observed);
    let prepared_input = PreparationInput {
        node: configuration.clone(),
        ..input(0)
    };
    let controller = crate::agent_runtime::SessionController::default();
    let mut owner = AgentPreparations::default();
    let (round, started) = owner.join_or_start(
        "opencode",
        prepared_input.clone(),
        PreparationIntent::Business,
        |_| false,
    );
    assert!(started);
    let node = checked_node_basis(&configuration).unwrap();
    let connection = initialize(&controller, &script, 0).unwrap();
    assert!(controller.preparation_is_live("opencode", &connection));
    round.complete(Ok(PreparedAgent {
        connection: connection.clone(),
        node: Some(node.clone()),
    }));
    let (reused, started) = owner.join_or_start(
        "opencode",
        prepared_input.clone(),
        PreparationIntent::Business,
        |connection| controller.preparation_is_live("opencode", connection),
    );
    assert!(!started);
    assert!(Arc::ptr_eq(&round, &reused));
    assert_eq!(
        std::fs::read_to_string(root.path().join("initializations"))
            .unwrap()
            .lines()
            .count(),
        1
    );
    let project = ProjectId::from("project:prepared-context".to_string());
    let change = sdable_core::authority::ChangeId::from("change:draft".to_string());
    let mut runtime = sdable_core::runtime::RuntimeStore::default();
    let service = runtime
        .create_service(
            project.clone(),
            crate::preview_provider::tests::service().configuration,
        )
        .unwrap();
    runtime
        .set_default_service_ids(&project, vec![service.id.clone()])
        .unwrap();
    runtime.put_setup_qualification(sdable_core::runtime::ProjectSetupQualification {
        project_id: project.clone(),
        service_id: service.id.clone(),
        target_ref: "main".into(),
        service_digest: service.qualification_digest().unwrap(),
        setup_basis: "setup".into(),
        node_runtime_basis: node.digest.clone(),
        test_run_id: "passed".into(),
        passed_at_ms: 1,
    });
    for _ in 0..3 {
        let basis = owner
            .node_basis("opencode", &prepared_input, |connection| {
                controller.preparation_is_live("opencode", connection)
            })
            .unwrap();
        assert_eq!(basis, Some(node.clone()));
        let services = super::super::session_context_materials::draft_service_summaries(
            &runtime,
            &project,
            &change,
            basis.as_ref(),
        )
        .unwrap();
        assert_eq!(services.len(), 1);
        assert_eq!(services[0].service_id, service.id);
        assert!(services[0].selected_for_change);
    }
    assert_eq!(
        std::fs::read_to_string(root.path().join("node-probes"))
            .unwrap()
            .lines()
            .count(),
        1
    );
    assert!(owner.node_basis("opencode", &input(1), |_| true).is_err());
    controller.invalidate("opencode");
    assert!(!controller.preparation_is_live("opencode", &connection));
    assert!(
        owner
            .node_basis("opencode", &prepared_input, |connection| {
                controller.preparation_is_live("opencode", connection)
            })
            .is_err()
    );
    assert!(initialize(&controller, &script, 0).is_err());
    assert_eq!(
        std::fs::read_to_string(root.path().join("initializations"))
            .unwrap()
            .lines()
            .count(),
        1
    );
    let (_, started) = owner.join_or_start(
        "opencode",
        input(1),
        PreparationIntent::Business,
        |connection| controller.preparation_is_live("opencode", connection),
    );
    assert!(started);
    let replacement = initialize(&controller, &script, 1).unwrap();
    assert!(controller.preparation_is_live("opencode", &replacement));
    assert!(!controller.preparation_is_live("opencode", &connection));
    controller.invalidate("opencode");
    controller
        .request_close_agent_connections(std::time::Duration::from_secs(2))
        .unwrap();
}

#[cfg(unix)]
#[test]
fn invalidation_during_protocol_initialization_rejects_late_success() {
    let (root, script) = peer();
    std::fs::write(root.path().join("hold"), "").unwrap();
    let controller = Arc::new(crate::agent_runtime::SessionController::default());
    let worker_controller = Arc::clone(&controller);
    let worker_script = script.clone();
    let worker = std::thread::spawn(move || initialize(&worker_controller, &worker_script, 0));
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    while !root.path().join("started").is_file() && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(root.path().join("started").is_file());
    controller.invalidate("opencode");
    std::fs::remove_file(root.path().join("hold")).unwrap();
    assert!(worker.join().unwrap().is_err());
    assert!(!controller.is_connected("opencode"));
    controller
        .request_close_agent_connections(std::time::Duration::from_secs(2))
        .unwrap();
}

#[test]
fn stale_publication_preserves_real_failure_and_suppresses_expected_result() {
    let original = SCOPE.message("protocol failed");
    let id = original.error_id().map(str::to_owned);
    let result = settle_publication(
        Err(AgentPreparationError::Failed(original.into())),
        Err(stale_preparation()),
    );
    let Err(AgentPreparationError::Failed(error)) = result else {
        panic!("real failure must survive")
    };
    assert_eq!(SCOPE.capture(error).error_id(), id.as_deref());
    let auth = agents::authentication_required(ErrorInput::message("login"));
    let result = settle_publication(
        Err(AgentPreparationError::AuthenticationRequired(auth)),
        Err(stale_preparation()),
    );
    assert!(matches!(
        result,
        Err(AgentPreparationError::RuntimeUnavailable(_))
    ));
}

#[test]
fn selected_missing_api_key_is_explicit_authentication_requirement() {
    let error = selected_api_key("codex", None).unwrap_err();
    assert!(agents::is_expected_authentication(&error));
    assert_eq!(
        selected_api_key("claude", Some("key".into())).unwrap(),
        "key"
    );
}

#[test]
fn authentication_publication_uses_effective_inputs_not_unrelated_configuration() {
    let mut configuration = agents::AgentConfiguration::default();
    let node = sdable_core::node_runtime::NodeRuntimeConfiguration::default();
    let sessions = crate::agent_runtime::SessionController::default();
    let old = PreparationInput::from_configuration("opencode", &configuration, node.clone(), 0);
    configuration
        .runtime_selections
        .insert("cursor".into(), "unrelated".into());
    let mut metadata = agents::AgentMetadataCache::default();
    old.publish_to(&configuration, &node, &sessions, "opencode", || {
        metadata.settle_authentication(
            "opencode",
            agents::AgentAuthenticationOptionStatus {
                authentication_id: "provider".into(),
                state: agents::AgentAuthenticationPreparationState::Missing,
                account: None,
                detail: None,
                diagnostic: None,
            },
        );
        Ok(())
    })
    .unwrap();
    assert_eq!(
        metadata.model_discovery["opencode"].state,
        agents::ModelDiscoveryState::AuthenticationRequired
    );
    configuration
        .authentication_selections
        .insert("opencode".into(), "different".into());
    assert!(
        old.publish_to(
            &configuration,
            &node,
            &sessions,
            "opencode",
            || -> Result<(), ErrorInput> { panic!("stale publication must not execute") }
        )
        .is_err()
    );
    assert!(
        old.invalidate_to(&configuration, &node, &sessions, "opencode", || {
            panic!("stale invalidation must not execute")
        })
        .unwrap()
        .is_none()
    );
    configuration.authentication_selections.remove("opencode");
    sessions.invalidate("opencode");
    assert!(
        old.publish_to(
            &configuration,
            &node,
            &sessions,
            "opencode",
            || -> Result<(), ErrorInput> { panic!("credential generation changed") }
        )
        .is_err()
    );
}

#[test]
fn recovery_preparation_failure_settles_catalog_and_retry_can_discover() {
    let mut configuration = agents::AgentConfiguration::default();
    let node = sdable_core::node_runtime::NodeRuntimeConfiguration::default();
    let sessions = crate::agent_runtime::SessionController::default();
    let mut metadata = agents::AgentMetadataCache::default();
    metadata
        .record_initialized_runtime(
            "opencode",
            &configuration,
            agents::AgentRuntimeIdentity {
                executable_path: "/fixture/opencode".into(),
                version: "1".into(),
                version_major: Some(1),
            },
        )
        .unwrap();
    let old_discovery = metadata.begin_model_discovery("opencode").unwrap().unwrap();
    let input = PreparationInput::from_configuration("opencode", &configuration, node.clone(), 0);
    let failure = SCOPE.message("initialize failed");
    let id = failure.error_id().map(str::to_owned);
    input
        .publish_to(&configuration, &node, &sessions, "opencode", || {
            settle_preparation_metadata(
                &mut metadata,
                "opencode",
                input.authentication(),
                &Err(AgentPreparationError::Failed(failure.clone().into())),
            );
            Ok(())
        })
        .unwrap();
    assert_eq!(
        metadata.initialization_state("opencode"),
        agents::AgentInitializationState::Failed
    );
    assert_eq!(
        SCOPE
            .capture(
                metadata.model_discovery["opencode"]
                    .diagnostic
                    .clone()
                    .unwrap()
            )
            .error_id(),
        id.as_deref()
    );
    assert!(!metadata.finish_model_discovery("opencode", old_discovery, Err("late".into())));
    let retry = input
        .invalidate_to(&configuration, &node, &sessions, "opencode", || {
            metadata.invalidate_models("opencode");
            Ok(())
        })
        .unwrap()
        .unwrap();
    retry
        .publish_to(&configuration, &node, &sessions, "opencode", || Ok(()))
        .unwrap();
    let round = metadata.begin_model_discovery("opencode").unwrap().unwrap();
    let model = agents::AgentModelOption {
        provider_id: None,
        id: "recovered".into(),
        name: "Recovered".into(),
        description: None,
        is_default: true,
        input_modalities: vec!["text".into()],
        image_input: Default::default(),
        default_reasoning_effort: None,
        supported_reasoning_efforts: vec![],
        default_service_tier: None,
        supported_service_tiers: vec![],
    };
    assert!(metadata.finish_model_discovery("opencode", round, Ok(vec![model])));
    assert_eq!(
        metadata.initialization_state("opencode"),
        agents::AgentInitializationState::Ready
    );
    configuration
        .runtime_selections
        .insert("opencode".into(), "changed".into());
    assert!(
        retry
            .publish_to(&configuration, &node, &sessions, "opencode", || Ok(()))
            .is_err()
    );
}

#[test]
fn connector_maintenance_refuses_new_preparation_rounds_until_it_ends() {
    use crate::agent_runtime::SessionController;
    use std::sync::Arc;

    let sessions = Arc::new(SessionController::default());
    let maintenance = sessions.begin_connector_maintenance("opencode").unwrap();
    let configuration = agents::AgentConfiguration::default();
    let node = sdable_core::node_runtime::NodeRuntimeConfiguration::default();
    let preparations = std::sync::Mutex::new(AgentPreparations::default());
    let error = match input(0).begin_round(
        &configuration,
        &node,
        &sessions,
        &preparations,
        "opencode",
        PreparationIntent::Business,
    ) {
        Err(error) => error,
        Ok(_) => panic!("connector maintenance must refuse a new preparation round"),
    };
    assert!(error.is_rejection());
    drop(maintenance);
    let (_, started) = input(0)
        .begin_round(
            &configuration,
            &node,
            &sessions,
            &preparations,
            "opencode",
            PreparationIntent::Business,
        )
        .unwrap();
    assert!(started);
}
