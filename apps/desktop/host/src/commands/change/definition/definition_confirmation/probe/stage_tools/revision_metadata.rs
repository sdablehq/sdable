use super::*;

pub(super) fn run(app: &tauri::AppHandle, root: &Path) {
    let stop_before_registration =
        std::env::args_os().any(|arg| arg == "--review-revision-admission");
    let check_inputs =
        stop_before_registration || std::env::args_os().any(|arg| arg == "--review-revision");
    let state = app.state::<RegistryState>();
    let source = root.join("source");
    let repository = std::env::var("SDABLE_REVISION_PROBE_REPOSITORY").unwrap();
    let material = std::env::var("SDABLE_REVISION_PROBE_COMMIT").unwrap();
    let name = std::env::var("SDABLE_REVISION_PROBE_CHANGE_NAME").unwrap();
    assert!(!name.is_empty() && name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-'));
    let arguments: Value = serde_json::from_slice(
        &fs::read(std::env::var_os("SDABLE_REVISION_PROBE_REQUEST").unwrap()).unwrap(),
    )
    .unwrap();
    fs::create_dir(&source).unwrap();
    git(&source, &["init"]);
    git(
        &source,
        &["fetch", "--depth=1", "--no-tags", &repository, &material],
    );
    git(&source, &["switch", "-c", "revision-probe", "FETCH_HEAD"]);
    let fixture = Fixture::register(&state, &source);
    assert_eq!(fixture.commit, material);
    let relative = format!("openspec/changes/{name}");
    let source_change = source.join(&relative);
    assert!(source_change.is_dir());
    assert_eq!(source_change.join(".openspec.yaml").exists(), check_inputs);
    let project = &fixture.project.id;
    let project_session = {
        let mut current = state.sessions.lock(project).unwrap();
        let mut next = current.clone();
        let session = next
            .open_global_session(
                project,
                sdable_core::session::SessionSpace::Changes,
                ADAPTER.into(),
                "project-material:session".into(),
            )
            .unwrap();
        current.persist(next).unwrap();
        session
    };
    let mut project_turn = start_turn(&state, &project_session, "project-material:turn");
    let (_, project_tools) = assemble(app, &project_session, &mut project_turn);
    let mut project_bridge = agent_runtime::revision_probe_bridge::ProbeBridge::new(
        project_session.id.as_str(),
        project_tools.tools,
    );
    let mut prepare_project = |id, payload: Value| {
        project_bridge.call(
            if payload.get("planId").is_some() {
                agents::SdableTool::EditDefinitionPlan
            } else {
                agents::SdableTool::CreateDefinitionPlan
            },
            id,
            payload,
        )
    };
    let review = json!({
        "version":1,"locale":"en-US","title":"Project material probe",
        "description":"Record a plan against an exact project commit.",
        "documents":{"proposal":"## Why\n\nVerify the project material.\n\n## What Changes\n\nRecord the checked material.",
                     "design":"## Context\n\nThe Project owns the submitted record.",
                     "tasks":"## 1. Verification\n\n- [ ] Check the plan.", "specs":[]}
    });
    let initial_input = json!({"review":review});
    let initial_project = prepare_project("project-material:prepare", initial_input.clone());
    assert_eq!(initial_project["isError"], false, "{initial_project}");
    let plan_id = initial_project["data"]["planId"].as_str().unwrap();
    let project_plans =
        sdable_core::session::DefinitionPlanRepository::open(&fixture.database, project).unwrap();
    let (_, versions) = project_plans.project_plan_versions(plan_id).unwrap();
    assert_eq!(
        versions[0].material_commit.as_deref(),
        Some(material.as_str())
    );
    let draft = state
        .change
        .authority
        .write_owned(project, |repo| {
            repo.create_change(
                project,
                CommandId::from("revision-metadata:create".to_owned()),
                CreateChangeInput {
                    title: "隔离 Definition 修订".into(),
                    description: "核对精确提交上的方案材料".into(),
                    destination_ref: Some("revision-probe".into()),
                    ..Default::default()
                },
            )
            .map_err(sdable_core::error::ErrorInput::from)
        })
        .unwrap();
    rusqlite::Connection::open(&fixture.database)
        .unwrap()
        .execute(
            "UPDATE changes SET open_spec_change_name=?1 WHERE id=?2",
            [&name, draft.id.as_str()],
        )
        .unwrap();
    let running = state
        .change
        .authority
        .write_owned(project, |repo| {
            repo.begin_running_with_basis(
                project,
                &draft.id,
                CommandId::from("revision-metadata:run".to_owned()),
                draft.revision,
                AttemptId::from("attempt:revision-metadata".to_owned()),
                draft.workspace.id.clone().unwrap(),
                "revision-probe".into(),
                material.clone(),
                "contract-only".into(),
                vec![],
            )
            .map_err(sdable_core::error::ErrorInput::from)
        })
        .unwrap();
    assert_eq!(
        running.open_spec_change_name.as_deref(),
        Some(name.as_str())
    );
    let workspace = state
        .git
        .execute_sync(|git| {
            git.ensure_workspace_at_commit(
                &source,
                running.workspace.id.as_ref().unwrap().as_str(),
                &material,
                None,
            )
            .map_err(sdable_core::error::ErrorInput::source)
        })
        .unwrap()
        .path;
    let session = open_session(&state, &running, "revision-metadata:session");
    let mut turn = start_turn(&state, &session, "revision-metadata:turn");
    turn.bind_workspace(&workspace).unwrap();
    let (_, tools) = assemble(app, &session, &mut turn);
    let mut tools = tools.tools;
    if stop_before_registration {
        let entry = tools
            .iter_mut()
            .find(|tool| {
                tool.name.as_str() == agents::SdableTool::ProposeDefinitionRevision.as_str()
            })
            .unwrap();
        let handler = Arc::clone(&entry.handler);
        let controller = Arc::clone(&state.sessions);
        let session_id = session.id.clone();
        entry.handler = Arc::new(move |arguments| {
            let controller = Arc::clone(&controller);
            let session_id = session_id.clone();
            crate::commands::definition_revision::with_plan_publication_checkpoint(
                move || {
                    let request = agents::current_tool_request().unwrap();
                    controller.cancel_turn(session_id.as_str()).unwrap();
                    assert!(!request.is_cancelled());
                },
                || handler(arguments),
            )
        });
    }
    let mut bridge =
        agent_runtime::revision_probe_bridge::ProbeBridge::new(session.id.as_str(), tools);
    let mut invoke = |tool, id, payload| bridge.call(tool, id, payload);
    let status = |path: &Path| git(path, &["status", "--porcelain=v1", "--untracked-files=all"]);
    let before = (status(&source), status(&workspace));
    let prepared = invoke(
        agents::SdableTool::GetOpenspecDefinitionInstructions,
        "revision-metadata:prepare",
        json!({}),
    );
    assert_eq!(
        prepared["isError"], false,
        "preparation: {}",
        prepared["message"]
    );
    let read_sessions = || SessionStore::read_project_snapshot(&fixture.database, project).unwrap();
    let binding = read_sessions()
        .definition_preparation_binding(turn.turn_id())
        .unwrap();
    assert_eq!(binding.material_commit, material);
    if stop_before_registration {
        let rejected = invoke(
            agents::SdableTool::ProposeDefinitionRevision,
            "revision-after-preparation-stop",
            arguments,
        );
        assert_eq!(rejected["isError"], true, "{rejected}");
        assert_eq!(
            rejected["data"]["reason"], "plan-turn-not-active",
            "{rejected}"
        );
        assert_eq!(rejected["data"]["turnStatus"], "cancelling");
        assert!(
            project_plans
                .revision_plans_for_change(&running.id)
                .unwrap()
                .is_empty()
        );
        assert!(
            read_sessions()
                .interactions_for_change(&running.id)
                .is_empty()
        );
        let successful_receipts: i64 = rusqlite::Connection::open(&fixture.database).unwrap()
            .query_row("SELECT count(*) FROM definition_plan_project_receipts WHERE request_id=?1 AND version_id IS NOT NULL",
                ["revision-after-preparation-stop"], |row| row.get(0)).unwrap();
        assert_eq!(successful_receipts, 0);
        let authority = AuthorityRepository::open_project(&fixture.database, project).unwrap();
        assert_eq!(
            authority
                .change(project, &running.id)
                .unwrap()
                .frozen_definition,
            running.frozen_definition
        );
        assert_eq!((status(&source), status(&workspace)), before);
        print_record(
            "revision_stopped_after_preparation_check",
            json!({
                "rejection":rejected,"mcpCancelled":false,"revisionPlans":0,"successfulReceipts":successful_receipts,
                "humanInteractions":0,"frozenDefinitionUnchanged":true,"sourceAndWorkspaceUnchanged":true,
            }),
        );
        return;
    }
    if check_inputs {
        check_revision_inputs(
            &fixture,
            &running,
            &mut invoke,
            arguments,
            &before,
            &workspace,
        );
        return;
    }

    let marker_path = "openspec/specs/aaa-target-material-probe/spec.md";
    let marker = source.join(marker_path);
    fs::create_dir_all(marker.parent().unwrap()).unwrap();
    fs::write(&marker, "# Target material probe\n\n## Purpose\n\nTARGET_MATERIAL_AFTER_PREPARATION\n\n## Requirements\n\n### Requirement: Target material marker\nThe marker SHALL be readable.\n\n#### Scenario: Marker is read\n- **WHEN** the prepared material is read\n- **THEN** its marker is available\n").unwrap();
    git(&source, &["add", marker_path]);
    git(
        &source,
        &[
            "-c",
            "user.name=Definition Probe",
            "-c",
            "user.email=probe@example.invalid",
            "commit",
            "-m",
            "Advance Definition target",
        ],
    );
    let advanced = git(&source, &["rev-parse", "HEAD"]);
    assert_ne!(advanced, material);

    let edit_input = json!({"planId":plan_id,"review":review});
    let refreshed_project = prepare_project("project-material:refresh", edit_input.clone());
    assert_eq!(refreshed_project["isError"], false, "{refreshed_project}");
    let (_, versions) = project_plans.project_plan_versions(plan_id).unwrap();
    assert_eq!(versions.len(), 2);
    assert_eq!(
        versions[1].material_commit.as_deref(),
        Some(advanced.as_str())
    );
    let replay_project = prepare_project("project-material:prepare", initial_input.clone());
    assert_eq!(replay_project["data"], initial_project["data"]);

    let abandonment = tauri::async_runtime::block_on(
        crate::commands::definition_plan_abandon::abandon_definition_plan(
            app.state::<RegistryState>(),
            project.as_str().into(),
            plan_id.into(),
        ),
    )
    .unwrap();
    assert_eq!(abandonment["kind"], "abandoned");
    let unavailable_source = root.join("source-replay-unavailable");
    fs::rename(&source, &unavailable_source).unwrap();
    let terminal_replay = prepare_project("project-material:prepare", initial_input.clone());
    let terminal_edit_replay = prepare_project("project-material:refresh", edit_input.clone());
    fs::rename(&unavailable_source, &source).unwrap();
    assert_eq!(terminal_replay["isError"], false, "{terminal_replay}");
    assert_eq!(terminal_replay["data"], initial_project["data"]);
    assert_eq!(
        terminal_edit_replay["isError"], false,
        "{terminal_edit_replay}"
    );
    assert_eq!(terminal_edit_replay["data"], refreshed_project["data"]);
    let refused_edit = prepare_project("project-material:terminal-edit", edit_input.clone());
    assert_eq!(refused_edit["isError"], true, "{refused_edit}");
    let changed_operation = prepare_project("project-material:prepare", edit_input.clone());
    assert_eq!(changed_operation["isError"], true, "{changed_operation}");
    state
        .sessions
        .with_session_owned(&project_session.id, |current| {
            let mut next = current.clone();
            next.finish_turn(
                project_turn.turn_id(),
                sdable_core::session::AgentTurnStatus::Completed,
                None,
                None,
                control_plane::now_ms()?,
            )
            .map_err(sdable_core::error::ErrorInput::source)?;
            current.persist(next)
        })
        .unwrap();
    project_turn.mark_terminal_persisted_for_test();
    let after_turn = prepare_project("project-material:prepare", initial_input.clone());
    assert_eq!(after_turn["isError"], false, "{after_turn}");
    assert_eq!(after_turn["data"], initial_project["data"]);
    let unknown_after_turn = prepare_project("project-material:unknown-after-turn", json!({}));
    assert_eq!(unknown_after_turn["isError"], true, "{unknown_after_turn}");

    let original = invoke(
        agents::SdableTool::GetOpenspecDefinitionInstructions,
        "revision-metadata:prepare",
        json!({}),
    );
    assert_eq!(original["isError"], false, "{original}");
    assert_eq!(original["data"]["materialCommit"], material);
    assert!(original["data"]["targetMaterialChanged"].is_null());

    let refreshed = invoke(
        agents::SdableTool::GetOpenspecDefinitionInstructions,
        "revision-metadata:refresh",
        json!({}),
    );
    assert_eq!(refreshed["isError"], false, "{refreshed}");
    assert_eq!(
        refreshed["data"]["targetMaterialChanged"],
        json!({
            "destinationRef": "revision-probe",
            "previousMaterialCommit": material,
            "materialCommit": advanced,
        })
    );
    assert!(
        refreshed["message"]
            .as_str()
            .unwrap()
            .contains("regenerate the proposed revision")
    );
    assert_eq!(refreshed["data"]["materialCommit"], advanced);
    assert_eq!(
        read_sessions()
            .definition_preparation_binding(turn.turn_id())
            .unwrap()
            .material_commit,
        advanced
    );
    let context = invoke(
        agents::SdableTool::ReadContextBatch,
        "revision-metadata:context",
        json!({"operation":"index"}),
    );
    assert_eq!(context["isError"], false, "{context}");
    let expected_path = format!("git:{advanced}:{marker_path}");
    let entry = context["data"]["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| {
            item["sources"]
                .as_array()
                .unwrap()
                .iter()
                .any(|entry| entry["path"] == expected_path)
        })
        .expect("refreshed Current Spec is indexed");
    let content = invoke(
        agents::SdableTool::ReadContext,
        "revision-metadata:read-current",
        json!({"ref":entry["ref"], "version":entry["version"]}),
    );
    assert_eq!(content["isError"], false, "{content}");
    assert!(
        content["data"]["content"]
            .as_str()
            .unwrap()
            .contains("TARGET_MATERIAL_AFTER_PREPARATION")
    );

    let mut invalid = arguments.clone();
    invalid["documents"]["specs"][0]["content"] = json!(
        "## ADDED Requirements\n\n### Requirement: Missing scenario\nThe system SHALL reject this invalid delta.\n"
    );
    let rejected = invoke(
        agents::SdableTool::ProposeDefinitionRevision,
        "revision-metadata:invalid",
        invalid,
    );
    assert_eq!(rejected["isError"], true);
    assert!(rejected["data"]["issues"].is_array(), "{rejected}");
    assert!(
        read_sessions()
            .interactions_for_change(&running.id)
            .is_empty()
    );
    let result = invoke(
        agents::SdableTool::ProposeDefinitionRevision,
        "revision-metadata:submit",
        arguments.clone(),
    );
    print_record(
        "revision-metadata-tool",
        json!({"isError":result["isError"],"message":result["message"],"faultSources":result["data"]["sources"]}),
    );
    assert_eq!(result["isError"], false, "registration: {result}");
    let replay = invoke(
        agents::SdableTool::ProposeDefinitionRevision,
        "revision-metadata:submit",
        arguments.clone(),
    );
    let receipt = &result["data"];
    assert_eq!(receipt["status"], "awaitingHumanConfirmation");
    let interaction = receipt["interactionId"].as_str().unwrap();
    assert_eq!(replay["isError"], false);
    assert_eq!(replay["data"]["interactionId"], interaction);
    assert_eq!(
        read_sessions().interactions_for_change(&running.id).len(),
        1
    );
    assert!(read_sessions().interaction(interaction).is_some());
    let database = rusqlite::Connection::open_with_flags(
        &fixture.database,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .unwrap();
    let count: i64 = database
        .query_row(
            "SELECT count(*) FROM authority_command_receipts WHERE command_id=?1",
            [format!(
                "definition-proposal:{}:revision-metadata:submit",
                session.id.as_str()
            )],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(count, 1);
    let authority = AuthorityRepository::open_project(&fixture.database, project).unwrap();
    let current = authority.change(project, &running.id).unwrap();
    assert_eq!(current.frozen_definition, running.frozen_definition);
    let revision = current.definition_revision.unwrap();
    assert!(!revision.approved);
    let proposal = revision.proposal.unwrap();
    assert_eq!(
        serde_json::to_value(proposal.documents.unwrap()).unwrap(),
        arguments["documents"]
    );
    assert_eq!(
        proposal.projection_metadata.as_deref(),
        Some("schema: spec-driven\n")
    );
    assert_eq!(proposal.preparation.unwrap().material_commit, advanced);
    assert_eq!((status(&source), status(&workspace)), before);
    assert!(!workspace.join(relative).join(".openspec.yaml").exists());
    print_record(
        "revision-metadata-receipt",
        json!({
            "status":receipt["status"], "interactionId":interaction, "proposalRevision":revision.revision,
            "materialCommit":advanced, "previousMaterialCommit":material, "durable":true, "invalidRejected":true,
            "sourceAndExecutionUnchanged":true, "humanConfirmed":false
        }),
    );
}

fn check_revision_inputs(
    fixture: &Fixture,
    running: &ChangeRecord,
    invoke: &mut impl FnMut(agents::SdableTool, &'static str, Value) -> Value,
    arguments: Value,
    before: &(String, String),
    workspace: &Path,
) {
    let submit = agents::SdableTool::ProposeDefinitionRevision;
    let mut padded_context = arguments.clone();
    padded_context["documents"]["contexts"][0]["context"] = json!(" probe ");
    let mut padded_capability = arguments.clone();
    padded_capability["documents"]["specs"][0]["capability"] = json!(" probe/probe-alpha ");
    let mut masked = arguments.clone();
    let documents = masked["documents"].as_object_mut().unwrap();
    documents.remove("specs");
    documents.insert("files".into(), json!([]));
    let mut rejected = Vec::new();
    for (id, input, path) in [
        (
            "revision-padded-context",
            padded_context,
            "documents.contexts[0].context",
        ),
        (
            "revision-padded-capability",
            padded_capability,
            "documents.specs[0].capability",
        ),
        ("revision-masked-specs", masked, "documents.specs"),
    ] {
        let result = invoke(submit, id, input);
        assert_eq!(result["isError"], true, "{result}");
        assert_eq!(result["data"]["issues"][0]["path"], path, "{result}");
        rejected.push(result["data"].clone());
    }
    let sessions =
        || SessionStore::read_project_snapshot(&fixture.database, &fixture.project.id).unwrap();
    assert!(sessions().interactions_for_change(&running.id).is_empty());
    let authority =
        AuthorityRepository::open_project(&fixture.database, &fixture.project.id).unwrap();
    let plans = sdable_core::session::DefinitionPlanRepository::open(
        &fixture.database,
        &fixture.project.id,
    )
    .unwrap();
    assert!(
        plans
            .revision_plans_for_change(&running.id)
            .unwrap()
            .is_empty()
    );
    let result = invoke(submit, "revision-exact-input", arguments.clone());
    assert_eq!(result["isError"], false, "{result}");
    let receipt = &result["data"];
    assert_eq!(receipt["status"], "awaitingHumanConfirmation");
    assert_eq!(
        invoke(submit, "revision-exact-input", arguments.clone())["data"],
        *receipt
    );
    assert_eq!(sessions().interactions_for_change(&running.id).len(), 1);
    let record = authority.change(&fixture.project.id, &running.id).unwrap();
    assert_eq!(record.frozen_definition, running.frozen_definition);
    let revision = plans
        .revision_plan_version(
            receipt["planId"].as_str().unwrap(),
            receipt["versionId"].as_str().unwrap(),
        )
        .unwrap()
        .unwrap();
    assert_eq!(revision.fingerprint, receipt["fingerprint"]);
    assert_eq!(revision.sequence, receipt["proposalRevision"]);
    assert_eq!(revision.content.change_id, running.id);
    assert!(
        plans
            .revision_plan_decision(&revision.version_id)
            .unwrap()
            .is_none()
    );
    let proposal = revision.content.proposal;
    let documents = json!(proposal.documents.unwrap());
    assert_eq!(documents, arguments["documents"]);
    assert_eq!(documents["contexts"][0]["context"], "probe");
    assert_eq!(documents["specs"][0]["capability"], "probe/probe-alpha");
    assert!(
        proposal
            .projection_metadata
            .as_deref()
            .unwrap()
            .contains("sdable-schema-v1")
    );
    let status = |path: &Path| git(path, &["status", "--porcelain=v1", "--untracked-files=all"]);
    assert_eq!(
        &(status(&fixture.project.source_path), status(workspace)),
        before
    );
    print_record(
        "revision_exact_inputs",
        json!({"rejected":rejected,"receipt":receipt,"storedDocuments":documents,"proposalRevision":revision.sequence,
            "sourceAndExecutionUnchanged":true,"humanConfirmed":false}),
    );
}
