use super::*;
use sdable_core::{
    authority::definition_revision::DefinitionRevisionProposal,
    session::{
        DefinitionPreparation, DefinitionRevisionBasis, InteractionKind, SessionInteraction,
    },
};
use sha2::{Digest, Sha256};

pub(crate) fn run(app: &tauri::AppHandle, root: &Path, node: &Path) {
    prepare(app, root, node);
    let state = app.state::<RegistryState>();
    let fixture = Fixture::new(&state, root);
    let running = running_with_preparation(&state, &fixture, "independent-revisions", None, true);
    playback(app, &running, false, "initial-pause");
    let workers = [
        bind_peer(app, &fixture, &running, 0),
        bind_peer(app, &fixture, &running, 1),
    ];
    settle(app);
    playback(app, &running, true, "initial-play");
    assert_admitted(app, root, &fixture, &running, &workers, 0);

    let project = &running.project_id;
    let change = &running.id;
    let workspace = state
        .git
        .execute_sync(|git| {
            crate::commands::verified_change_workspace(git, &fixture.project.source_path, &running)
        })
        .unwrap()
        .path;
    let plan_path = workspace
        .join("openspec/changes")
        .join(running.open_spec_change_name.as_ref().unwrap())
        .join("proposal.md");
    assert!(!plan_path.exists());
    let independent = state
        .sessions
        .with_change_owned(project, change, |sessions| {
            let mut next = sessions.clone();
            let session = next.open_change_session(
                project,
                change.clone(),
                vec![],
                Stage::Running,
                running.attempt_id.clone(),
                "codex".into(),
                "independent-revision-session".into(),
            )?;
            sessions.persist(next)?;
            Ok(session)
        })
        .unwrap();
    assert_ne!(independent.id, workers[0].0.id);

    for body in ["Version one", "Version two"] {
        let item = register_revision(&state, &running, &independent, &fixture.commit, body);
        let response = json!({"action":"accept","content":null});
        crate::commands::definition_revision::process_interaction(&state, &item, response.clone())
            .unwrap();
        let accepted = state
            .sessions
            .read_interaction(&independent.id, &item.interaction_id)
            .unwrap()
            .interaction(&item.interaction_id)
            .unwrap();
        assert!(accepted.result.is_some());
        crate::commands::definition_revision::process_interaction(&state, &accepted, response)
            .unwrap();

        let saved = state
            .change
            .authority
            .read_owned(project, |repo| Ok(repo.change(project, change)?))
            .unwrap();
        assert_eq!(saved.definition_documents.unwrap().proposal, body);
        assert!(saved.definition_revision.is_none());
        assert!(!plan_path.exists());
        assert_eq!(prompt_log(root).len(), 1);
        assert!(state.sessions.has_active_turn(workers[0].0.id.as_str()));
        assert!(control(&state, &running).unwrap().playing);
        assert_eq!(persisted(&fixture, &running).0.len(), 1);
    }

    let waiting = register_revision(&state, &running, &independent, &fixture.commit, "Unconfirmed version");
    fs::write(root.join("gates").join(&workers[0].1), b"end_turn\n").unwrap();
    assert!(state.sessions.wait_for_sessions_inactive(std::slice::from_ref(&workers[0].0.id), Duration::from_secs(15)).unwrap(), "bounded WorkRound observation timed out");
    settle(app);
    let decisions = state.change.authority.read_owned(project, |repo| repo.human_decisions(project, change)).unwrap();
    assert!(decisions.waiting.is_waiting());
    assert_eq!(prompt_log(root).len(), 1);
    let rounds = persisted(&fixture, &running).0;
    assert_eq!(rounds.len(), 1);
    assert!(rounds[0].is_open());
    assert!(rounds[0].progress_fingerprint.is_none());
    assert!(control(&state, &running).unwrap().playing);
    crate::commands::definition_revision::process_interaction(&state, &waiting, json!({"action":"decline","content":null})).unwrap();
    wait_until(app, || {
        fs::read_to_string(&plan_path).ok().as_deref() == Some("Version two")
    });
    wait_until(app, || {
        prompt_log(root)
            .iter()
            .any(|p| p["sessionId"] == workers[1].1)
    });
    let pending = state
        .change
        .authority
        .read_owned(project, |repo| {
            repo.definition_workspace_revisions(project, change)
        })
        .unwrap();
    assert!(pending.is_empty());
    print_record(
        "work-round-observed-two-confirmed-revisions",
        json!({
            "confirmations": 2, "heldWorkerPrompts": 1, "workspaceAfterRelease": "Version two",
            "pendingRevisionHeldReleasedWorker": true, "declineResumed": true
        }),
    );
    stop_then_resume(app, root, &fixture, &running, &independent, &plan_path);
}

fn stop_then_resume(
    app: &tauri::AppHandle,
    root: &Path,
    fixture: &Fixture,
    running: &ChangeRecord,
    independent: &AgentSession,
    plan_path: &Path,
) {
    let state = app.state::<RegistryState>();
    let project = &running.project_id;
    let change = &running.id;
    let current = || state.change.authority.read_owned(project, |repo| Ok(repo.change(project, change)?)).unwrap();
    let stop = |command: &str| {
        tauri::async_runtime::block_on(crate::commands::project_execution_stop::stop_change_execution(
            app.clone(), project.as_str().into(), change.as_str().into(), current().revision, command.into(),
        )).unwrap();
    };
    stop("definition-material:stop");
    let item = register_revision(&state, &current(), independent, &fixture.commit, "Version after Stop");
    crate::commands::definition_revision::process_interaction(
        &state, &item, json!({"action":"accept","content":null}),
    ).unwrap();
    let confirmed = current();
    assert_eq!(fs::read_to_string(plan_path).unwrap(), "Version two");
    assert_eq!(prompt_log(root).len(), 2);
    fs::write(root.join("watch-file"), plan_path.to_str().unwrap()).unwrap();

    let command = "definition-material:resume";
    let (entered, observed) = std::sync::mpsc::channel();
    assert!(app.manage(crate::commands::work_round::admission::WorkerAdmissionBarrier {
        command: command.into(), entered, proceed: tokio::sync::Notify::new(),
    }));
    let resume = tauri::async_runtime::spawn(
        crate::commands::execution_and_acceptance::resume_change_execution_result(
            app.clone(), project.as_str().into(), change.as_str().into(), confirmed.revision,
            OutputLocale::EnUs, command.into(),
        ),
    );
    observed.recv_timeout(Duration::from_secs(15)).unwrap();
    let round = crate::commands::work_round::current_worker(&state, project, change).unwrap().unwrap();
    super::super::worker_play_recovery::bind_existing_peer_session(&state, &confirmed, &round.worker_session_id, round.ordinal);
    app.state::<crate::commands::work_round::admission::WorkerAdmissionBarrier>().proceed.notify_one();
    let resumed = tauri::async_runtime::block_on(resume).unwrap().unwrap();
    assert!(matches!(resumed, crate::commands::startup_execution::StartupOutcome::Started(_)));
    wait_until(app, || prompt_log(root).len() == 3);
    assert_eq!(prompt_log(root)[2]["material"], "Version after Stop");
    assert!(state.change.authority.read_owned(project, |repo| repo.definition_workspace_revisions(project, change)).unwrap().is_empty());
    print_record("stopped-worker-resumed-with-approved-material", json!({
        "definitionRevision":confirmed.frozen_definition.unwrap().revision,
        "documentAtPrompt":prompt_log(root)[2]["material"],
        "pendingProjection":false,
    }));
    stop("definition-material:cleanup");
}

fn register_revision(
    state: &RegistryState,
    running: &ChangeRecord,
    independent: &AgentSession,
    material_commit: &str,
    body: &str,
) -> SessionInteraction {
    let project = &running.project_id;
    let change = &running.id;
    let interaction_id = format!("revision:{body}");
    let command = CommandId::from(format!("proposal:{body}"));
    state
        .sessions
        .with_change_owned(project, change, |sessions| {
            let (item, next) = state.change.authority.write_owned(project, |repo| {
                repo.update_change_with_sessions(
                    project,
                    change,
                    &[command.clone()],
                    &sessions,
                    |authority, next| {
                        let current = authority
                            .changes()
                            .find(|record| &record.id == change)
                            .unwrap();
                        let basis = DefinitionRevisionBasis::from_change(current)?;
                        let mut documents = plan().documents;
                        documents.proposal = body.into();
                        documents.specs.clear();
                        let proposed = authority.propose_definition_revision(
                            project,
                            change,
                            basis.frozen_revision,
                            DefinitionRevisionProposal {
                                source_context_files: None,
                                preparation: Some(DefinitionPreparation {
                                    turn_id: format!("isolated-proposal:{body}").into(),
                                    request_id: Some(interaction_id.clone()),
                                    source_ref: Some("main".into()),
                                    material_commit: material_commit.into(),
                                    revision_basis: Some(basis),
                                }),
                                description: None,
                                documents: Some(documents),
                                source_documents_fingerprint: String::new(),
                                source_document_files: None,
                                projection_metadata: Some(
                                    "schema: spec-driven\nskip_specs: true\n".into(),
                                ),
                                requirements: vec![],
                                spec_impacts: vec![],
                                title: None,
                                review: None,
                                source_directory_exists: None,
                            },
                            command.clone(),
                        )?;
                        let pending = proposed.definition_revision.unwrap();
                        let proposal = pending.proposal.unwrap();
                        next.submit_interaction(
                            &interaction_id,
                            &independent.id,
                            None,
                            InteractionKind::DefinitionRevision,
                            serde_json::to_value(
                                agent_runtime::capabilities::InteractionPayload::DefinitionRevision(
                                    agent_runtime::capabilities::DefinitionRevisionArgs {
                                        proposal_revision: pending.revision,
                                        submission_fingerprint: format!(
                                            "{:x}",
                                            Sha256::digest(body)
                                        ),
                                        proposal_fingerprint: format!(
                                            "{:x}",
                                            Sha256::digest(serde_json::to_vec(&proposal)?)
                                        ),
                                        plan_id: None,
                                        version_id: None,
                                    },
                                ),
                            )?,
                            true,
                        )?;
                        Ok(next.interaction(&interaction_id).unwrap())
                    },
                )
            })?;
            sessions.adopt_committed(next)?;
            Ok(item)
        })
        .unwrap()
}
