use super::*;
use plan_schema::{call, live_call, tool, write_external};
use sdable_core::error::ErrorInput;

#[path = "revision_schema_archive.rs"]
mod archive;
#[path = "revision_schema_binding.rs"]
mod binding;
#[path = "revision_schema_project_plan.rs"]
mod project_plan;

pub(super) fn run(app: &tauri::AppHandle, state: &RegistryState, root: &Path, node: &Path) {
    if std::env::args_os().any(|arg| arg == "--archive-recover") {
        prepare_peer(app, root, node, None);
        archive::run(app, state, &Fixture::new(state, root));
        return;
    }
    if std::env::args_os().any(|arg| arg == "--project-plan-draft") {
        prepare_peer(app, root, node, None);
        project_plan::run(app, state, &Fixture::new(state, root));
        return;
    }
    let live = std::env::args_os().any(|arg| arg == "--live");
    let external_only = std::env::args_os().any(|arg| arg == "--external-only");
    if live {
        super::live::prepare_codex(state, node);
    } else {
        prepare_peer(app, root, node, None);
    }
    for (fixed, current) in [
        ("spec-driven", "review-workflow"),
        ("review-workflow", "spec-driven"),
    ] {
        if external_only && fixed != "review-workflow" {
            continue;
        }
        let directory = root.join(fixed);
        fs::create_dir(&directory).unwrap();
        let fixture = Fixture::new(state, &directory);
        exercise(app, state, &fixture, node, fixed, current, live);
    }
    if !live && !external_only {
        let directory = root.join("draft");
        fs::create_dir(&directory).unwrap();
        exercise_draft(app, state, &Fixture::new(state, &directory));
    }
}

fn exercise(
    app: &tauri::AppHandle,
    state: &RegistryState,
    fixture: &Fixture,
    node: &Path,
    fixed: &str,
    current: &str,
    live: bool,
) {
    let source = &fixture.project.source_path;
    let project = &fixture.project.id;
    let declaration = source.join("openspec/specs/unrelated/context.yaml");
    fs::create_dir_all(declaration.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink("missing-context", declaration).unwrap();
    write_external(source, "review-workflow", "review.md");
    let config = source.join("openspec/config.yaml");
    fs::write(&config, format!("schema: {fixed}\n")).unwrap();
    git(source, &["add", "."]);
    git(source, &["commit", "-m", "set initial test workflow"]);
    let base = git(source, &["rev-parse", "HEAD"]);
    let change = state
        .change
        .authority
        .write_owned(project, |repo| {
            let draft = repo.create_change(
                project,
                format!("create:{fixed}").into(),
                sdable_core::authority::CreateChangeInput {
                    title: format!("Verify {fixed} revision"),
                    description: "Check workflow-specific document access".into(),
                    destination_ref: Some("main".into()),
                    ..Default::default()
                },
            )?;
            repo.begin_running_with_basis(
                project,
                &draft.id,
                format!("run:{fixed}").into(),
                draft.revision,
                AttemptId::from(format!("attempt:{fixed}")),
                draft.workspace.id.unwrap(),
                "main".into(),
                base.clone(),
                "revision-probe".into(),
                Vec::new(),
            )
        })
        .unwrap();
    let workspace = state
        .git
        .execute_sync(|git| {
            git.ensure_workspace_at_commit(
                source,
                change.workspace.id.as_ref().unwrap().as_str(),
                &base,
                None,
            )
            .map_err(ErrorInput::source)
        })
        .unwrap()
        .path;
    let name = change.open_spec_change_name.as_deref().unwrap();
    let executor = crate::control_plane::process::command_executor();
    let created = sdable_core::openspec::create_openspec_change(
        executor.as_ref(),
        &workspace,
        &state.resource_dir,
        Some(node),
        name,
        &change.description,
        &change.title,
    )
    .unwrap();
    let external = fixed == "review-workflow";
    let documents = if external {
        fs::write(created.path.join("review.md"), "# Prior review\n").unwrap();
        fs::write(created.path.join("notes.md"), b"ordinary work note\n").unwrap();
        std::os::unix::fs::symlink("missing-note", created.path.join("unreadable.md")).unwrap();
        json!({"files":[{"path":"review.md","content":"# Revised review\n\nReview the fixed external workflow.\n"}]})
    } else {
        let proposal = "## Why\n\nVerify the fixed workflow.\n\n## What Changes\n\n- Update the design.\n\n## Impact\n\nOnly the isolated fixture.\n";
        let tasks = "## 1. Work\n\n- [ ] 1.1 Check the design.\n";
        fs::write(created.path.join("proposal.md"), proposal).unwrap();
        fs::write(created.path.join("tasks.md"), tasks).unwrap();
        fs::write(
            created.path.join("design.md"),
            "## Context\n\nOriginal design.\n",
        )
        .unwrap();
        json!({"proposal":proposal,"design":"## Context\n\nRevised design.\n","tasks":tasks,"specs":[]})
    };
    fs::write(&config, format!("schema: {current}\n")).unwrap();
    git(source, &["add", "openspec/config.yaml"]);
    git(source, &["commit", "-m", "switch project default workflow"]);
    let session = if live {
        let mut store = state.sessions.lock(project).unwrap();
        let mut next = store.clone();
        let session = next
            .open_change_session(
                project,
                change.id.clone(),
                Vec::new(),
                change.stage,
                change.attempt_id.clone(),
                "codex".into(),
                format!("revision:{fixed}"),
            )
            .unwrap();
        store.persist(next).unwrap();
        session
    } else {
        open_session(state, &change, &format!("revision:{fixed}"))
    };
    let mut turn = start_turn(state, &session, &format!("revision:{fixed}:turn"));
    turn.bind_workspace(&workspace).unwrap();
    let (_, tools) = assemble(app, &session, &mut turn);
    let committed_change = source.join("openspec/changes").join(name);
    fs::create_dir_all(&committed_change).unwrap();
    if !external {
        for file in [
            ".openspec.yaml",
            ".sdable-governance.yaml",
            "proposal.md",
            "design.md",
            "tasks.md",
        ] {
            fs::copy(created.path.join(file), committed_change.join(file)).unwrap();
        }
        std::os::unix::fs::symlink("missing-note", committed_change.join("unrelated.md")).unwrap();
        for (capability, bytes) in [
            ("target", b"# Exact target\n".as_slice()),
            ("duplicate", b"# Exact target\n".as_slice()),
            ("unrelated", &[0xff][..]),
        ] {
            let dir = source.join("openspec/specs").join(capability);
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join("spec.md"), bytes).unwrap();
        }
        let linked = source.join("openspec/specs/linked");
        fs::create_dir_all(&linked).unwrap();
        std::os::unix::fs::symlink("# Exact target\n", linked.join("spec.md")).unwrap();
        git(source, &["add", "openspec/specs", "openspec/changes"]);
        git(
            source,
            &["commit", "-m", "add valid and invalid prepared spec bodies"],
        );
    } else {
        for file in [
            ".openspec.yaml",
            ".sdable-governance.yaml",
            "review.md",
            "notes.md",
        ] {
            fs::copy(created.path.join(file), committed_change.join(file)).unwrap();
        }
        git(source, &["add", "openspec/changes"]);
        git(
            source,
            &[
                "commit",
                "-m",
                "retain an unrelated note in the prepared Change",
            ],
        );
    }
    let prepare = tool(
        &tools,
        agents::SdableTool::GetOpenspecDefinitionInstructions,
    );
    let revised = tool(&tools, agents::SdableTool::ProposeDefinitionRevision);
    let shape = &revised.input_schema["properties"]["documents"]["properties"];
    assert_eq!(shape.get("files").is_some(), external);
    assert_eq!(shape.get("design").is_some(), !external);
    let preparation = call(&prepare, &session, "prepare-fixed", json!({}));
    assert!(!preparation.is_error, "{}", preparation.message);
    if !external {
        prepared_reads(&tools, &session);
        if !live {
            publication_failures(app, state, fixture, &change, &session, &tools);
        }
    }
    let args = json!({"version":1,"locale":"en-US","documents":documents});
    if external && !live {
        binding::reject_undeclared_note(
            &revised,
            &session,
            fixture,
            &change,
            &created.path,
            &committed_change,
            &args,
        );
        binding::reject_colliding_paths(&revised, &session, fixture, &change, &args);
    }
    let (request, outcome) = if live {
        live_call(
            state,
            &session,
            turn.turn_id(),
            &workspace,
            revised.clone(),
            &args,
        )
    } else {
        (
            "submit-fixed".into(),
            call(&revised, &session, "submit-fixed", args.clone()),
        )
    };
    assert!(!outcome.is_error, "{}", outcome.message);
    let receipt = outcome.data.unwrap();
    assert_eq!(receipt["status"], "awaitingHumanConfirmation");
    let pin = created
        .path
        .join(sdable_core::openspec::CHANGE_GOVERNANCE_FILE);
    let original = fs::read(&pin).unwrap();
    fs::write(&pin, "invalid: [").unwrap();
    let failure =
        agents::with_tool_invocation(Some(probe_invocation(&session, "damaged-binding")), || {
            (revised.handler)(args.clone())
        })
        .unwrap_err();
    let diagnostic = failure
        .find_source::<sdable_core::openspec::OpenSpecRuntimeError>()
        .unwrap();
    let diagnostic = diagnostic.to_string();
    assert!(
        diagnostic.contains("governance binding is invalid"),
        "{diagnostic}"
    );
    let mut republished = Vec::new();
    let publication = crate::commands::definition_revision::append_tool(
        app,
        state,
        &session,
        turn.turn_id(),
        &mut republished,
    )
    .unwrap_err();
    assert_eq!(
        publication
            .find_source::<sdable_core::openspec::OpenSpecRuntimeError>()
            .unwrap()
            .to_string(),
        diagnostic
    );
    assert!(republished.is_empty());
    assert_eq!(fs::read(&pin).unwrap(), b"invalid: [");
    fs::write(&pin, original).unwrap();
    let committed_note = (!external).then(|| {
        git(
            source,
            &[
                "show",
                &format!("HEAD:openspec/changes/{name}/unrelated.md"),
            ],
        )
    });
    print_record(
        "fixed_schema_revision",
        json!({
            "fixed":fixed, "projectDefault":current, "liveAgent":live, "invocationId":request,
            "unrelatedContext":"dangling symlink in target commit and workspace",
            "unrelatedChangeNoteInPreparedCommit":committed_note,
            "registered":receipt,"damagedBinding":diagnostic,
        }),
    );
    if external {
        accept_revision(state, &session, &receipt);
        fs::write(
            created.path.join("notes.md"),
            b"note edited after the first proposal\n",
        )
        .unwrap();
        finish_turn(state, &session, turn);
        let design = format!("openspec/changes/{name}/design.md");
        let review = format!("openspec/changes/{name}/review.md");
        conflict(&workspace, &design);
        conflict(&workspace, &review);
        let target_conflict = crate::commands::definition_revision::consume_workspace_revisions(
            state, project, &change.id, false, None,
        )
        .unwrap_err()
        .as_error()
        .to_string();
        assert!(target_conflict.contains(&review), "{target_conflict}");
        assert!(!target_conflict.contains(&design), "{target_conflict}");
        git(
            &workspace,
            &["update-index", "--force-remove", "--", &review],
        );
        consume(state, &change);
        assert_eq!(
            fs::read_to_string(created.path.join("review.md")).unwrap(),
            documents["files"][0]["content"]
        );

        if !live {
            binding::write_matching_prepared_spec(state, fixture, &change);
        }
        let mut turn = start_turn(state, &session, "revision:external:second");
        turn.bind_workspace(&workspace).unwrap();
        let (_, tools) = assemble(app, &session, &mut turn);
        let prepare = tool(
            &tools,
            agents::SdableTool::GetOpenspecDefinitionInstructions,
        );
        let revised = tool(&tools, agents::SdableTool::ProposeDefinitionRevision);
        let prepared = call(&prepare, &session, "prepare-second", json!({}));
        assert!(!prepared.is_error, "{}", prepared.message);
        if !live {
            binding::read_shared_material(
                &tools,
                &session,
                documents["files"][0]["content"].as_str().unwrap(),
            );
        }
        let next = call(
            &revised,
            &session,
            "submit-second",
            external_revision("# Second review\n"),
        );
        assert!(!next.is_error, "{}", next.message);
        let receipt = next.data.unwrap();
        accept_revision(state, &session, &receipt);
        finish_turn(state, &session, turn);
        consume(state, &change);
        assert_eq!(
            fs::read(created.path.join("review.md")).unwrap(),
            b"# Second review\n"
        );
        let notes = fs::read(created.path.join("notes.md")).unwrap();
        assert_eq!(notes, b"note edited after the first proposal\n");
        assert_eq!(
            fs::read_link(created.path.join("unreadable.md")).unwrap(),
            Path::new("missing-note")
        );
        let preserved_conflict = git(&workspace, &["ls-files", "-u", "--", &design]);
        assert!(preserved_conflict.contains(&design));
        print_record(
            "external_revision_consumed",
            json!({
                "firstAndSecond":"accepted and projected", "review": "# Second review\n",
                "notes": String::from_utf8(notes).unwrap(), "unrelatedLink":"missing-note",
                "targetConflict":target_conflict,"unrelatedConflictAfterBothProjections":preserved_conflict,
            }),
        );
        if !live {
            binding::missing_pin(app, state, fixture, &change.id, &workspace, &created.path);
        }
    }
}

fn consume(state: &RegistryState, change: &ChangeRecord) {
    assert!(
        crate::commands::definition_revision::consume_workspace_revisions(
            state,
            &change.project_id,
            &change.id,
            false,
            None,
        )
        .unwrap()
    );
}

fn accept_revision(state: &RegistryState, session: &AgentSession, receipt: &Value) {
    let interaction = state
        .sessions
        .read_session(&session.id)
        .unwrap()
        .interaction(receipt["interactionId"].as_str().unwrap())
        .unwrap();
    crate::commands::definition_revision::process_interaction(
        state,
        &interaction,
        json!({"action":"accept"}),
    )
    .unwrap();
}

fn finish_turn(
    state: &RegistryState,
    session: &AgentSession,
    mut turn: agent_runtime::SessionTurnGuard,
) {
    state
        .sessions
        .with_session_owned(&session.id, |current| {
            let mut next = current.clone();
            next.finish_turn(
                turn.turn_id(),
                AgentTurnStatus::Completed,
                None,
                None,
                control_plane::now_ms()?,
            )
            .map_err(ErrorInput::source)?;
            current.persist(next)
        })
        .unwrap();
    turn.mark_terminal_persisted_for_test();
}

fn external_revision(content: &str) -> Value {
    json!({"version":1,"locale":"en-US","documents":{"files":[{"path":"review.md","content":content}]}})
}

fn prepared_reads(tools: &agent_turn_tools::TurnTools, session: &AgentSession) {
    let single = tool(tools, agents::SdableTool::ReadContext);
    let batch = tool(tools, agents::SdableTool::ReadContextBatch);
    let catalog = call(&batch, session, "spec-index", json!({"operation":"index"}))
        .data
        .unwrap();
    let entry = |key| {
        let item = catalog["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|item| {
                item["sources"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|source| source["kind"] == "spec" && source["key"] == key)
            })
            .unwrap();
        json!({"ref":item["ref"],"version":item["version"]})
    };
    let target = entry("target/spec");
    let duplicate = entry("duplicate/spec");
    let invalid = entry("unrelated/spec");
    let linked = entry("linked/spec");
    assert_eq!(target, duplicate);
    assert_ne!(target, linked);
    let text = call(&single, session, "spec-single", target.clone())
        .data
        .unwrap();
    assert_eq!(text["content"], "# Exact target\n");
    let batch_result = call(
        &batch,
        session,
        "spec-batch",
        json!({"operation":"materials","requests":[invalid,target,linked,duplicate]}),
    );
    let items = &batch_result.data.as_ref().unwrap()["items"];
    assert_eq!(items[0]["status"], "error");
    assert!(items[0]["error"].as_str().unwrap().contains("utf-8"));
    assert_eq!(items[1]["result"]["content"], "# Exact target\n");
    assert_eq!(items[1]["result"], text);
    assert_eq!(items[2]["status"], "error");
    assert_eq!(items[3]["result"], text);
    print_record(
        "prepared_spec_exact_reads",
        json!({"single":text,"batch":items,"catalog":catalog["items"].as_array().unwrap().iter().filter(|item| item["ref"]==target["ref"]).collect::<Vec<_>>()}),
    );
}

fn publication_failures(
    app: &tauri::AppHandle,
    state: &RegistryState,
    fixture: &Fixture,
    change: &ChangeRecord,
    session: &AgentSession,
    tools: &agent_turn_tools::TurnTools,
) {
    use sdable_core::session::DefinitionPlanRepository;
    let repo = DefinitionPlanRepository::open(&fixture.database, &change.project_id).unwrap();
    let read_change = || {
        state
            .change
            .authority
            .read_owned(&change.project_id, |authority| {
                authority
                    .change(&change.project_id, &change.id)
                    .map_err(ErrorInput::source)
            })
            .unwrap()
    };
    let prepare = tool(tools, agents::SdableTool::GetOpenspecDefinitionInstructions);
    let revise = tool(tools, agents::SdableTool::ProposeDefinitionRevision);
    let invalid = call(
        &revise,
        session,
        "invalid-bundle",
        json!({"version":1,"locale":"en-US","documents":null}),
    );
    assert!(invalid.is_error);
    assert!(
        repo.has_undecided_revision_plan(&change.id)
            .unwrap()
            .is_none()
    );
    let checkpoint = app.clone();
    let before = read_change();
    let baseline = before.revision;
    let owner = before.project_id;
    let id = before.id;
    let stale = crate::commands::definition_revision::with_plan_publication_checkpoint(
        move || {
            let checkpoint = checkpoint.state::<RegistryState>();
            let command = CommandId::from("save-B".to_string());
            checkpoint
                .change
                .update_authority(&owner, &id, &[command.clone()], &[], |store| {
                    store.save_definition_description(&owner, &id, baseline, "B".into(), command)
                })
                .unwrap();
        },
        || {
            call(
                &revise,
                session,
                "stale-proposal",
                json!({"version":1,"locale":"en-US","description":"C"}),
            )
        },
    );
    assert!(stale.is_error);
    assert!(
        repo.has_undecided_revision_plan(&change.id)
            .unwrap()
            .is_none()
    );
    assert_eq!(read_change().description, "B");
    assert!(!call(&prepare, session, "prepare-B", json!({})).is_error);

    let db = rusqlite::Connection::open(&fixture.database).unwrap();
    db.execute_batch(
        "CREATE TRIGGER probe_revision_failure BEFORE INSERT ON definition_plan_project_versions
        BEGIN SELECT RAISE(ABORT, 'forced revision write failure'); END;",
    )
    .unwrap();
    let args = json!({"version":1,"locale":"en-US","description":"C"});
    let reports = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let captured = std::sync::Arc::clone(&reports);
    agent_runtime::publish_turn_surface_with_delivery(
        session.id.as_str(),
        None,
        std::sync::Arc::new(vec![revise.clone()]),
        None,
        Some(std::sync::Arc::new(move |error| {
            captured.lock().unwrap().push(error.diagnostic_data());
            error
        })),
    );
    let failure = agent_runtime::bridge_response(
        session.id.as_str(),
        &json!({
            "name":revise.name.as_str(),"invocationId":"retry-storage","arguments":args,
        }),
    );
    agent_runtime::publish_turn_tools(session.id.as_str(), std::sync::Arc::new(Vec::new()));
    let reports = reports.lock().unwrap();
    assert_eq!(reports.len(), 1, "{reports:?}");
    assert_eq!(failure["isError"], true);
    assert_eq!(failure["data"]["errorId"], reports[0]["errorId"]);
    assert!(failure["data"].get("issues").is_none(), "{failure}");
    assert!(
        reports[0]["technicalDetail"]
            .as_str()
            .unwrap()
            .contains("forced revision write failure"),
        "{reports:?}"
    );
    assert!(
        repo.has_undecided_revision_plan(&change.id)
            .unwrap()
            .is_none()
    );
    db.execute_batch("DROP TRIGGER probe_revision_failure;")
        .unwrap();
    let retry = call(&revise, session, "retry-storage", args);
    assert!(!retry.is_error, "{}", retry.message);
    let receipt = retry.data.unwrap();
    let pending = repo
        .has_undecided_revision_plan(&change.id)
        .unwrap()
        .unwrap();
    assert_eq!(pending.content.proposal.description.as_deref(), Some("C"));
    assert_eq!(read_change().description, "B");
    let review = review(state, session, &receipt, None);
    assert_eq!(review["description"], "C");
    assert_eq!(review["review"]["previousDescription"], "B");
    accept_revision(state, session, &receipt);
    assert_eq!(read_change().description, "C");
    assert!(!call(&prepare, session, "prepare-C", json!({})).is_error);
    print_record(
        "revision_publication_recovery",
        json!({
            "invalid":invalid,"stale":stale,"storageResponse":failure,"reportedFailure":reports[0],"retry":receipt,
            "beforeDecision":"B","review":review,"afterDecision":read_change().description,
        }),
    );
}

fn exercise_draft(app: &tauri::AppHandle, state: &RegistryState, fixture: &Fixture) {
    let source = &fixture.project.source_path;
    let project = &fixture.project.id;
    write_external(source, "review-workflow", "review.md");
    let config = source.join("openspec/config.yaml");
    fs::write(&config, "schema: review-workflow\n").unwrap();
    git(source, &["add", "."]);
    git(source, &["commit", "-m", "draft adopts external schema"]);
    let change = state
        .change
        .authority
        .write_owned(project, |repo| {
            repo.create_change(
                project,
                "draft-fixed".to_string().into(),
                sdable_core::authority::CreateChangeInput {
                    title: "Draft review".into(),
                    description: "Draft description".into(),
                    destination_ref: Some("main".into()),
                    ..Default::default()
                },
            )
            .map_err(ErrorInput::source)
        })
        .unwrap();
    let read = || {
        state
            .change
            .authority
            .read_owned(project, |authority| {
                authority
                    .change(project, &change.id)
                    .map_err(ErrorInput::source)
            })
            .unwrap()
    };
    let session = open_session(state, &change, "draft-fixed");
    for (index, payload) in [
        json!({"version":1,"locale":"en-US","title":"Draft review revised"}),
        json!({"version":1,"locale":"en-US","description":"Draft description revised"}),
        external_revision("# First Draft review\n"),
        external_revision("# Second Draft review\n"),
    ]
    .into_iter()
    .enumerate()
    {
        if index == 3 {
            fs::write(&config, "schema: spec-driven\n").unwrap();
            git(source, &["add", "openspec/config.yaml"]);
            git(
                source,
                &["commit", "-m", "change default without materializing Draft"],
            );
        }
        let mut turn = start_turn(state, &session, &format!("draft-fixed:{index}"));
        let (_, tools) = assemble(app, &session, &mut turn);
        let prepare = tool(
            &tools,
            agents::SdableTool::GetOpenspecDefinitionInstructions,
        );
        let revised = tool(&tools, agents::SdableTool::ProposeDefinitionRevision);
        assert!(revised.input_schema["properties"]["documents"]["properties"]["files"].is_object());
        let prepared = call(
            &prepare,
            &session,
            &format!("draft-prepare-{index}"),
            json!({}),
        );
        assert!(!prepared.is_error, "{}", prepared.message);
        let proposal = call(
            &revised,
            &session,
            &format!("draft-submit-{index}"),
            payload,
        );
        assert!(!proposal.is_error, "{}", proposal.message);
        let receipt = proposal.data.unwrap();
        accept_revision(state, &session, &receipt);
        finish_turn(state, &session, turn);
        let current = read();
        assert_eq!(current.stage, Stage::Draft);
        assert_ne!(
            current.workspace.state,
            sdable_core::authority::WorkspaceState::Active
        );
        assert_eq!(current.definition_documents.is_none(), index < 2);
        assert_eq!(current.title, "Draft review revised");
        if index == 1 {
            assert_eq!(current.description, "Draft description revised");
        }
        print_record(
            "fixed_schema_draft",
            json!({
                "step":index,"stage":current.stage,"workspace":current.workspace.state,
                "title":current.title,"description":current.description,"documents":current.definition_documents,"receipt":receipt
            }),
        );
    }
    assert_eq!(
        read().definition_documents.unwrap().files[0].content,
        "# Second Draft review\n"
    );
}

fn review(
    state: &RegistryState,
    session: &AgentSession,
    receipt: &Value,
    decision: Option<&str>,
) -> Value {
    let project = &session.project_id;
    let interaction = state
        .sessions
        .read_session(&session.id)
        .unwrap()
        .interaction(receipt["interactionId"].as_str().unwrap())
        .unwrap();
    let (version, recorded, current) =
        crate::commands::definition_revision::plan_data_for(state, project, &interaction)
            .unwrap()
            .unwrap();
    assert_eq!(receipt["versionId"], version.version_id);
    assert_eq!(
        recorded.as_ref().map(|(action, _)| action.as_str()),
        decision
    );
    state
        .change
        .authority
        .read_owned(project, |authority| {
            Ok(crate::commands::definition_revision::proposal_content(
                authority,
                &interaction,
                Some((&version, recorded, current)),
            )?
            .unwrap())
        })
        .unwrap()
}

fn conflict(workspace: &Path, relative: &str) {
    use std::{io::Write, process::Stdio};
    let object = git(workspace, &["rev-parse", "HEAD:openspec/config.yaml"]);
    let mut process = Command::new("git")
        .arg("-C")
        .arg(workspace)
        .args(["update-index", "--index-info"])
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = process.stdin.take().unwrap();
    write!(
        input,
        "100644 {object} 1\t{relative}\n100644 {object} 2\t{relative}\n"
    )
    .unwrap();
    drop(input);
    assert!(process.wait().unwrap().success());
    assert!(git(workspace, &["ls-files", "-u", "--", relative]).contains(relative));
}
