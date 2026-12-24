use super::*;
use sdable_core::{
    acceptance::{AcceptPreflightOperation, AcceptStep, AcceptStepState},
    action::{ActionKey, ActionStatus},
};

#[path = "revision_schema_context_switch.rs"]
mod context_switch;
#[path = "revision_schema_archive_interruption.rs"]
mod interruption;

pub(super) fn run(app: &tauri::AppHandle, state: &RegistryState, fixture: &Fixture) {
    let source = &fixture.project.source_path;
    let project = &fixture.project.id;
    fs::write(
        source.join("openspec/config.yaml"),
        "schema: sdable-schema-v1\n",
    )
    .unwrap();
    let domain = source.join("openspec/specs/tools");
    fs::create_dir_all(domain.join("probe")).unwrap();
    fs::write(
        domain.join("context.yaml"),
        "name: Tools\nowns: archive markers\nboundary: isolated recovery\n",
    )
    .unwrap();
    fs::write(
        domain.join("probe/spec.md"),
        "# Archive probe\n\n## Purpose\n\nVerify archive recovery.\n\n## Requirements\n\n### Requirement: Archive marker\n\nThe project SHALL keep the old marker.\n\n#### Scenario: Existing marker\n\n- **WHEN** the marker is requested\n- **THEN** the project returns the old marker\n",
    ).unwrap();
    git(source, &["add", "openspec"]);
    git(source, &["commit", "-m", "select formal workflow"]);
    let destination = git(source, &["rev-parse", "HEAD"]);
    let draft = crate::commands::change_draft::create_change_result(
        None,
        state,
        project.as_str().into(),
        "Fixed archive recovery".into(),
        "archive-draft".into(),
        Some("Archive exactly once after interruption".into()),
        None,
        None,
        Some("main".into()),
        None,
    )
    .unwrap();
    let read = || {
        state
            .change
            .authority
            .read_owned(project, |repo| {
                repo.change(project, &draft.id).map_err(ErrorInput::source)
            })
            .unwrap()
    };
    let session = open_session(state, &draft, "archive-definition");
    let mut turn = start_turn(state, &session, "archive-definition-turn");
    let (_, tools) = assemble(app, &session, &mut turn);
    let prepare = tool(
        &tools,
        agents::SdableTool::GetOpenspecDefinitionInstructions,
    );
    let revise = tool(&tools, agents::SdableTool::ProposeDefinitionRevision);
    let prepared = call(&prepare, &session, "archive-prepare", json!({}));
    assert!(!prepared.is_error, "{}", prepared.message);
    let corrected = json!({
        "version":1,"locale":"en-US", "title":"Confirmed archive title", "description":"Confirmed archive recovery fixture",
        "documents":{
            "proposal":"## Why\n\nVerify the confirmed project archive.\n\n## What Changes\n\n- Record the archive marker.\n\n## Capabilities\n\n### Modified Capabilities\n\n- `tools/probe`: record the archive marker.\n\n## Impact\n\nOnly the isolated project.\n",
            "design":"## Context\n\nArchive the marker once.\n",
            "tasks":"## 1. Work\n\n- [x] 1.1 Verify archive marker.\n",
            "specs":[{"capability":"tools/probe","content":"## MODIFIED Requirements\n\n### Requirement: Archive marker\n\nThe project SHALL retain the archive marker.\n\n#### Scenario: Existing marker\n\n- **WHEN** the marker is requested\n- **THEN** the project returns the old marker\n\n#### Scenario: Recover archive\n\n- **WHEN** recovery resumes the archive\n- **THEN** the archive marker is available\n"}]
        }
    });
    let mut wrong = corrected.clone();
    wrong["documents"]["specs"][0]["capability"] = json!("tools/obsolete");
    let rejection = call(&revise, &session, "archive-wrong-capability", wrong);
    assert!(rejection.is_error, "{rejection:?}");
    let issues = rejection.data.as_ref().unwrap()["issues"]
        .as_array()
        .unwrap();
    assert!(
        issues
            .iter()
            .any(|issue| issue["path"] == "tools/obsolete/spec.md"
                && issue["message"]
                    .as_str()
                    .unwrap()
                    .contains("target spec does not exist")),
        "{issues:?}"
    );
    print_record(
        "wrong_capability_rejection",
        json!({"outcome": rejection,"pendingRevision":null}),
    );
    assert!(
        sdable_core::session::DefinitionPlanRepository::open(&fixture.database, project)
            .unwrap()
            .has_undecided_revision_plan(&draft.id)
            .unwrap()
            .is_none()
    );
    let mut remove_last = corrected.clone();
    remove_last["documents"]["specs"][0]["content"] = json!(
        "## REMOVED Requirements\n\n### Requirement: Archive marker\n\n**Reason**: Remove the marker.\n**Migration**: Use the replacement.\n"
    );
    let removal = call(&revise, &session, "archive-remove-last", remove_last);
    assert!(removal.is_error, "{removal:?}");
    let issues = removal.data.as_ref().unwrap()["issues"].as_array().unwrap();
    assert!(
        issues
            .iter()
            .any(|issue| issue["code"] == "archive_spec_validation_failed"
                && issue["message"].as_str().unwrap().contains("tools/probe")),
        "{issues:?}"
    );
    assert!(
        sdable_core::session::DefinitionPlanRepository::open(&fixture.database, project)
            .unwrap()
            .has_undecided_revision_plan(&draft.id)
            .unwrap()
            .is_none()
    );
    print_record(
        "invalid_rebuilt_spec_rejected",
        json!({"outcome":removal,"pendingRevision":null}),
    );
    let proposal = call(&revise, &session, "archive-definition", corrected);
    assert!(!proposal.is_error, "{}", proposal.message);
    let definition = proposal.data.unwrap();
    let presented = review(state, &session, &definition, None);
    assert_eq!(presented["stage"], "Draft");
    assert_eq!(presented["title"], "Confirmed archive title");
    assert_eq!(
        presented["review"]["previousDescription"],
        draft.description
    );
    assert_eq!(
        presented["description"],
        "Confirmed archive recovery fixture"
    );
    assert!(presented["review"].get("previousDocuments").is_none());
    assert_eq!(
        presented["documents"]["specs"][0]["capability"],
        "tools/probe"
    );
    assert_eq!(read(), draft);
    accept_revision(state, &session, &definition);
    finish_turn(state, &session, turn);
    let adopted = read();
    assert_eq!(adopted.stage, Stage::Draft);
    assert_eq!(adopted.title, "Confirmed archive title");
    assert_eq!(adopted.requirements.len(), 1);
    print_record(
        "draft_description_and_documents_review",
        json!({"receipt":definition,"review":presented,
        "stageAfterDecision":adopted.stage,"titleAfterDecision":adopted.title,"descriptionAfterDecision":adopted.description,"requirements":adopted.requirements}),
    );
    super::super::startup_admission::select_peer(state);
    let started = tauri::async_runtime::block_on(
        crate::commands::change_execution::approve_and_run_change_result(
            app.clone(),
            project.as_str().into(),
            draft.id.as_str().into(),
            adopted.revision,
            destination.clone(),
            OutputLocale::EnUs,
            "archive-approve-and-run".into(),
        ),
    )
    .unwrap();
    if let crate::commands::startup_execution::StartupOutcome::Unready { unready } = started {
        panic!("confirmed archive fixture did not start: {unready:?}");
    }
    let running = read();
    assert_eq!(running.stage, Stage::Running);
    let running_workspace = state
        .git
        .execute_sync(|git| crate::commands::verified_change_workspace(git, source, &running))
        .unwrap()
        .path;
    let name = running.open_spec_change_name.as_deref().unwrap();
    super::binding::missing_pin(
        app,
        state,
        fixture,
        &running.id,
        &running_workspace,
        &running_workspace.join("openspec/changes").join(name),
    );
    let basis = crate::commands::capture_evidence::basis_for_change(state, &running).unwrap();
    let ready = state
        .change
        .authority
        .write_owned(project, |repo| {
            repo.seed_change_domains_for_test(project, &running.id, &[], &[], |authority, work| {
                let (ready, _, candidates, evidence, mut actions) =
                    crate::commands::review_ready_fixture::form_ready_with_material(
                        authority,
                        project,
                        &running.id,
                        "archive-ready".to_string().into(),
                        running.revision,
                        running.attempt_id.clone().unwrap(),
                        basis.clone(),
                        basis.clone(),
                    );
                for mut execution in actions.executions_for_project(project) {
                    execution.complete();
                    actions.put(execution)?;
                }
                assert!(work.actions.submissions_for_change(&running.id).is_empty());
                assert!(work.actions.pending_commits().is_empty());
                for mut execution in work.actions.executions_for_project(project) {
                    if execution.kind == ActionKey::ImplementChange
                        && matches!(
                            execution.status,
                            ActionStatus::Active | ActionStatus::NeedsInput
                        )
                    {
                        execution.complete();
                    }
                    actions.put(execution)?;
                }
                work.actions = actions;
                work.candidates = candidates;
                work.evidence = evidence;
                Ok(ready)
            })
        })
        .unwrap();
    if std::env::args_os().any(|arg| arg == "--ready-fields") {
        ready_fields(app, state, fixture, &ready);
        return;
    }
    context_switch::ready(state, source, &running_workspace, &ready, &destination);
    let check = || {
        tauri::async_runtime::block_on(crate::commands::acceptance_preflight::preflight_accept(
            app.state::<RegistryState>(),
            project.as_str().into(),
            ready.id.as_str().into(),
        ))
        .unwrap()
    };
    let preflight = check();
    assert!(preflight.eligible, "{preflight:?}");
    let workspace = state
        .git
        .execute_sync(|git| crate::commands::verified_change_workspace(git, source, &ready))
        .unwrap()
        .path;
    let after_completion = std::env::args_os().any(|arg| arg == "--archive-after-completion");
    let fault = if after_completion {
        crate::commands::acceptance_effects::interrupt_archive_settlement(ready.id.clone());
        None
    } else {
        Some(interruption::ArchiveStop::install(state))
    };
    let accept_command = "archive-explicit-accept";
    let interrupted =
        tauri::async_runtime::block_on(crate::commands::acceptance_and_worktree::accept_change(
            app.state::<RegistryState>(),
            project.as_str().into(),
            ready.id.as_str().into(),
            preflight.revision,
            preflight.acceptance_basis.unwrap(),
            accept_command.into(),
            None,
        ))
        .unwrap_err();
    let interrupted_json = serde_json::to_value(interrupted).unwrap();
    let progress = || {
        state
            .change
            .authority
            .read_owned(project, |repo| {
                Ok(repo.accept_progress(&ready.id)?.unwrap())
            })
            .unwrap()
    };
    let original = progress();
    assert_eq!(original.command_id, accept_command);
    assert_eq!(
        original.step(AcceptStep::ArchiveOpenSpec).unwrap().state,
        AcceptStepState::Active
    );
    let active = workspace.join("openspec/changes").join(name);
    let pin = fs::read(active.join(".sdable-governance.yaml")).unwrap();
    let spec_path = "openspec/specs/tools/probe/spec.md";
    let original_spec = fs::read_to_string(workspace.join(spec_path)).unwrap();
    assert!(original_spec.contains("SHALL keep the old marker"));
    let kernel_stop = fault.map(|fault| fault.observe_and_restore(state, name, spec_path));
    if after_completion {
        assert!(
            interrupted_json
                .to_string()
                .contains("Isolated archive checkpoint interrupted"),
            "{interrupted_json}"
        );
    }
    assert_eq!(git(source, &["rev-parse", "HEAD"]), destination);

    fixture.reopen(state);
    assert_eq!(progress().command_id, original.command_id);
    let restarted = check();
    assert_eq!(restarted.operation, AcceptPreflightOperation::Recover);
    assert!(restarted.eligible, "{restarted:?}");
    let recover = |request: &str| {
        tauri::async_runtime::block_on(crate::commands::acceptance_recovery::recover_accept(
            app.state::<RegistryState>(),
            project.as_str().into(),
            ready.id.as_str().into(),
            restarted.revision,
            restarted.acceptance_basis.clone().unwrap(),
            request.into(),
            None,
        ))
    };
    let foreign = active.join("proposal.md");
    let reviewed = fs::read(&foreign).unwrap();
    fs::write(&foreign, "External edit after interrupted archive").unwrap();
    let rejected = serde_json::to_value(recover("archive-foreign-edit").unwrap_err()).unwrap();
    assert!(
        rejected.to_string().contains("original acceptance review"),
        "{rejected}"
    );
    assert_eq!(
        fs::read_to_string(&foreign).unwrap(),
        "External edit after interrupted archive"
    );
    assert_eq!(git(source, &["rev-parse", "HEAD"]), destination);
    fs::write(&foreign, &reviewed).unwrap();
    let recovered = recover("archive-recover-command").unwrap();
    let completed = progress();
    assert_eq!(completed.command_id, accept_command);
    assert_eq!(
        completed.step(AcceptStep::ArchiveOpenSpec).unwrap().state,
        AcceptStepState::Completed
    );
    assert_eq!(read().stage, Stage::Done);
    assert_eq!(
        completed
            .step(AcceptStep::ArchiveOpenSpec)
            .unwrap()
            .receipt_id,
        original
            .step(AcceptStep::ArchiveOpenSpec)
            .unwrap()
            .receipt_id
    );
    assert!(!workspace.exists());
    let archive = only_archive(source);
    let archive_name = archive.file_name().unwrap().to_owned();
    assert_eq!(
        fs::read(only_archive(source).join(".sdable-governance.yaml")).unwrap(),
        pin
    );
    let text = git(source, &["show", "HEAD:openspec/specs/tools/probe/spec.md"]);
    assert!(text.contains("Requirement: Archive marker"));
    assert!(text.contains("The project SHALL retain the archive marker."));
    let final_commit = git(source, &["rev-parse", "HEAD"]);
    assert_ne!(final_commit, destination);
    context_switch::archive(state, source, name, &archive);
    print_record(
        "formal_archive_reopen_recovery",
        json!({
        "wrongCapability":rejection,"definitionReceipt":definition, "originalAccept":original,"interrupted":interrupted_json,
            "recovered":recovered,"settled":completed,"archive":archive_name,"archiveCount":1,
            "finalCommit":final_commit,"currentSpec":text,"stage":read().stage,
            "reopenedProject":true,"candidateReview":"fixture","currentSpecBeforeRecovery":original_spec,
            "processInterruption":kernel_stop,"foreignEditRejection":rejected
        }),
    );
}

fn only_archive(workspace: &Path) -> std::path::PathBuf {
    let archived: Vec<_> = fs::read_dir(workspace.join("openspec/changes/archive"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    assert_eq!(archived.len(), 1);
    archived.into_iter().next().unwrap()
}

fn ready_fields(
    app: &tauri::AppHandle,
    state: &RegistryState,
    fixture: &Fixture,
    ready: &ChangeRecord,
) {
    let project = &fixture.project.id;
    let repo =
        sdable_core::session::DefinitionPlanRepository::open(&fixture.database, project).unwrap();
    let read = || {
        state
            .change
            .authority
            .read_owned(project, |repo| {
                repo.change(project, &ready.id).map_err(ErrorInput::source)
            })
            .unwrap()
    };
    let session = open_session(state, ready, "ready-fields");
    let mut turn = start_turn(state, &session, "ready-fields");
    let (_, tools) = assemble(app, &session, &mut turn);
    let prepare = tool(
        &tools,
        agents::SdableTool::GetOpenspecDefinitionInstructions,
    );
    let revise = tool(&tools, agents::SdableTool::ProposeDefinitionRevision);
    let preparation = call(&prepare, &session, "ready-fields-preparation", json!({}));
    assert!(!preparation.is_error, "{preparation:?}");
    let mut rejected = Vec::new();
    for (case, fields) in [
        ("empty", json!({})),
        ("whitespace", json!({"description":"  "})),
        ("null", json!({"title":null})),
        ("wrong-type", json!({"title":3})),
        ("incomplete", json!({"documents":{"design":"# Incomplete"}})),
    ] {
        let mut args = json!({"version":1,"locale":"en-US"});
        args.as_object_mut()
            .unwrap()
            .extend(fields.as_object().unwrap().clone());
        let result = call(&revise, &session, &format!("ready-invalid-{case}"), args);
        assert!(result.is_error, "{result:?}");
        let issues = result.data.as_ref().unwrap()["issues"].as_array().unwrap();
        assert!(!issues.is_empty(), "{result:?}");
        assert!(
            repo.has_undecided_revision_plan(&ready.id)
                .unwrap()
                .is_none()
        );
        assert_eq!(read(), *ready);
        rejected.push(json!({"case":case,"outcome":result,"pendingRevision":null}));
    }
    let proposed = call(
        &revise,
        &session,
        "ready-title-and-description",
        json!({
            "version":1,"locale":"en-US","title":"Proposed title", "description":"Pending Description"
        }),
    );
    assert!(!proposed.is_error, "{proposed:?}");
    let pending = proposed.data.unwrap();
    let pending_review = review(state, &session, &pending, None);
    assert_eq!(pending_review["stage"], "Ready");
    assert_eq!(pending_review["title"], "Proposed title");
    assert_eq!(pending_review["description"], "Pending Description");
    assert_eq!(read(), *ready);

    let mut documents = serde_json::to_value(ready.definition_documents.as_ref().unwrap()).unwrap();
    documents["design"] = json!("## Context\n\nRevised design only.\n");
    let outcome = call(
        &revise,
        &session,
        "ready-documents-only",
        json!({
            "version":1,"locale":"en-US","documents":documents
        }),
    );
    assert!(!outcome.is_error, "{outcome:?}");
    let receipt = outcome.data.unwrap();
    let comparison = review(state, &session, &receipt, None);
    assert_eq!(comparison["stage"], "Ready");
    assert_eq!(comparison["documents"]["design"], documents["design"]);
    assert_eq!(
        comparison["review"]["previousDocuments"]["design"],
        ready.definition_documents.as_ref().unwrap().design
    );
    assert!(comparison.get("description").is_none());
    assert_eq!(read(), *ready);
    accept_revision(state, &session, &receipt);
    finish_turn(state, &session, turn);
    let adopted = read();
    assert_eq!(adopted.stage, Stage::Running);
    assert_eq!(adopted.title, ready.title);
    assert_eq!(adopted.description, ready.description);
    assert_eq!(
        documents["design"],
        adopted.definition_documents.as_ref().unwrap().design
    );
    print_record(
        "ready_revision_reviews_and_validation",
        json!({
            "invalid":rejected,"titleAndDescription":pending_review,"documentOnly":comparison,
            "adopted":{"title":adopted.title,"description":adopted.description,"stage":adopted.stage,"revision":adopted.revision},
            "receipt":receipt,"settled":review(state, &session, &receipt, Some("accept")),
        }),
    );
}
