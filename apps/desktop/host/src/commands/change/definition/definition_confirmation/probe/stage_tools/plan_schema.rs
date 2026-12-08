use super::*;
use sdable_core::session::{DefinitionPlanRepository, SessionSpace};

#[path = "plan_schema_baselines.rs"]
mod baselines;
#[path = "plan_schema_history.rs"]
mod history;
#[path = "plan_schema_lifecycle.rs"]
mod lifecycle;
#[path = "plan_schema_review.rs"]
mod review;

pub(super) fn write_external(source: &Path, schema: &str, artifact: &str) {
    let root = source.join("openspec/schemas").join(schema);
    fs::create_dir_all(root.join("templates")).unwrap();
    fs::write(root.join("templates/review.md"), "# Review\n").unwrap();
    fs::write(
        root.join("schema.yaml"),
        format!(
            "name: {schema}\nversion: 1\nartifacts:\n  - id: proposal\n    generates: {artifact:?}\n    template: review.md\n    description: Review\n    requires: []\napply:\n  requires: [proposal]\n  tracks: null\n"
        ),
    )
    .unwrap();
}

fn configure(app: &tauri::AppHandle, project: &ProjectId, schema: &str) {
    let selection = tauri::async_runtime::block_on(
        crate::commands::project_semantics_registry::configure_project_openspec_schema(
            app.state::<RegistryState>(),
            project.as_str().into(),
            schema.into(),
        ),
    )
    .unwrap();
    assert_eq!(selection.schema, schema);
}

pub(super) fn tool(
    tools: &agent_turn_tools::TurnTools,
    name: agents::SdableTool,
) -> agents::DynamicTool {
    tools
        .tools
        .iter()
        .find(|tool| tool.name.as_str() == name.as_str())
        .unwrap()
        .clone()
}

pub(super) fn call(
    tool: &agents::DynamicTool,
    session: &AgentSession,
    invocation: &str,
    args: Value,
) -> agents::ToolOutcome {
    agents::with_tool_invocation(Some(probe_invocation(session, invocation)), || {
        (tool.handler)(args)
    })
    .unwrap()
}

fn accepted(outcome: agents::ToolOutcome) -> Value {
    assert!(!outcome.is_error, "{}", outcome.message);
    let data = outcome.data.unwrap();
    assert_plan_receipt(&data);
    data
}

fn live_submit(
    state: &RegistryState,
    session: &AgentSession,
    turn: &TurnId,
    workspace: &Path,
    tool: agents::DynamicTool,
    arguments: &Value,
) -> (String, Value) {
    let (id, outcome) = live_call(state, session, turn, workspace, tool, arguments);
    (id, accepted(outcome))
}

pub(super) fn live_call(
    state: &RegistryState,
    session: &AgentSession,
    turn: &TurnId,
    workspace: &Path,
    mut tool: agents::DynamicTool,
    arguments: &Value,
) -> (String, agents::ToolOutcome) {
    let observed = Arc::new(Mutex::new(Vec::new()));
    let calls = Arc::clone(&observed);
    let handler = tool.handler.clone();
    let expected = arguments.clone();
    tool.handler = Arc::new(move |args| {
        let call = agents::current_tool_invocation().unwrap();
        assert_eq!(args, expected);
        let outcome = handler(args)?;
        calls.lock().unwrap().push((call, outcome.clone()));
        Ok(outcome)
    });
    let surface = agent_runtime::capabilities::TurnSurface::assemble(
        &agent_runtime::capabilities::for_session(session),
        turn,
        [tool.name.to_string()],
        agent_runtime::capabilities::execution_boundary(workspace, &[]),
        agents::AgentPermissionMode::RequestApproval,
    );
    agent_runtime::publish_turn_surface_with_delivery(
        session.id.as_str(),
        Some(Arc::new(surface)),
        Arc::new(vec![tool.clone()]),
        None,
        None,
    );
    let prompt = format!(
        "Call {} exactly once with this exact JSON input, then stop. Do not modify files or run commands. {}",
        tool.name, arguments,
    );
    let (cancel_sender, cancel) = mpsc::channel();
    let (finished, done) = mpsc::channel();
    let watchdog = std::thread::spawn(move || {
        if done.recv_timeout(Duration::from_secs(100)).is_err() {
            let _ = cancel_sender.send(());
        }
    });
    let model = std::env::var("SDABLE_TEST_AGENT_MODEL").ok();
    let work = state.sessions.begin_turn_work(session.id.as_str()).unwrap();
    let result = work.run_turn_with_rework(
        "codex",
        agents::AgentTurnRequest {
            image_offsets: &[],
            elicitation_handler: None,
            cwd: workspace,
            prompt: &prompt,
            provider_title: Some("OpenSpec workflow contract verification"),
            provider_session_id: None,
            fork_before_turn_id: None,
            permission_mode: agents::AgentPermissionMode::RequestApproval,
            permission_handler: Some(Arc::new(|_, respond| {
                respond(agents::AgentPermissionResponse::Cancelled)?;
                Ok(Box::new(|| {}))
            })),
            writable_roots: &[],
            model: model.as_deref(),
            reasoning_effort: None,
            service_tier: None,
            images: &[],
            cancel,
            dynamic_tools: &[tool],
        },
        None,
        |_| {},
    );
    let _ = finished.send(());
    watchdog.join().unwrap();
    agent_runtime::publish_turn_tools(session.id.as_str(), Arc::new(Vec::new()));
    let output = result.expect("real Codex MCP Turn");
    assert!(!output.interrupted);
    let mut calls = observed.lock().unwrap();
    assert_eq!(calls.len(), 1, "{}", output.assistant_message);
    let (call, outcome) = calls.pop().unwrap();
    assert_eq!(call.session_id, session.id.as_str());
    (call.invocation_id, outcome)
}

pub(super) fn run(app: &tauri::AppHandle, state: &RegistryState, fixture: &Fixture, node: &Path) {
    let source = &fixture.project.source_path;
    let project = &fixture.project.id;
    let live = std::env::args_os().any(|arg| arg == "--live");
    if live {
        super::live::prepare_codex(state, node);
    }
    if std::env::args_os().any(|arg| arg == "--legacy-plan") {
        history::run(app, state, fixture, live);
        return;
    }
    if std::env::args_os().any(|arg| arg == "--review-lifecycle") {
        lifecycle::run(app, state, fixture, node);
        return;
    }
    if std::env::args_os().any(|arg| arg == "--review-required") {
        review::required_artifacts(app, state, fixture);
        return;
    }
    if std::env::args_os().any(|arg| {
        arg == "--review-paths" || arg == "--review-context" || arg == "--review-initiative"
    }) {
        review::run(app, state, fixture);
        return;
    }
    if std::env::args_os().any(|arg| arg == "--review-baselines") {
        baselines::run(app, state, fixture, node);
        return;
    }
    write_external(source, "workflow-a", "review.md");
    write_external(source, "workflow-b", "approval.md");
    git(source, &["add", "openspec/schemas"]);
    git(source, &["commit", "-m", "test external workflows"]);

    let official = json!({"review": plan()});
    let mut sdable = official.clone();
    sdable["review"]["documents"]["contexts"] = json!([{
        "context": "probe",
        "content": "name: Probe\nowns: Probe markers\nboundary: Isolated test only\n",
    }]);
    let specs = sdable["review"]["documents"]["specs"]
        .as_array_mut()
        .unwrap();
    for spec in specs {
        spec["capability"] = json!(format!("probe/{}", spec["capability"].as_str().unwrap()));
    }
    let proposal = sdable["review"]["documents"]["proposal"]
        .as_str()
        .unwrap()
        .replace("`probe-alpha`", "`probe/probe-alpha`")
        .replace("`probe-beta`", "`probe/probe-beta`");
    sdable["review"]["documents"]["proposal"] = json!(proposal);
    let external = json!({"review":{
        "version":1,"locale":"en-US","title":"Review marker","description":"Store the exact review marker",
        "documents":{"files":[{"path":"review.md","content":"# Review\n\nStore the exact review marker.\n"}]},
    }});
    let repo = DefinitionPlanRepository::open(&fixture.database, project).unwrap();
    for (schema, arguments, field) in [
        ("spec-driven", official, "proposal"),
        ("sdable-schema-v1", sdable, "contexts"),
        ("workflow-a", external, "files"),
    ] {
        configure(app, project, schema);
        let (session, turn, tools) = launch(app, state, project, schema, live);
        let create = tool(&tools, agents::SdableTool::CreateDefinitionPlan);
        let edit = tool(&tools, agents::SdableTool::EditDefinitionPlan);
        for callable in [&create, &edit] {
            let documents = &callable.input_schema["properties"]["review"]["properties"]["documents"]
                ["properties"];
            assert!(documents[field].is_object(), "{documents}");
            assert_eq!(
                documents.get("contexts").is_some(),
                schema == "sdable-schema-v1"
            );
            if schema == "workflow-a" {
                assert!(
                    documents["files"]["description"]
                        .as_str()
                        .unwrap()
                        .contains("proposal: review.md")
                );
            }
        }
        let (request, receipt) = if live {
            live_submit(
                state,
                &session,
                turn.turn_id(),
                source,
                create.clone(),
                &arguments,
            )
        } else {
            let request = format!("create:{schema}");
            let receipt = accepted(call(&create, &session, &request, arguments.clone()));
            (request, receipt)
        };
        let id = receipt["planId"].as_str().unwrap();
        let version = repo.latest_project_plan_version(id).unwrap().unwrap();
        let binding = version.schema_binding.as_ref().unwrap();
        assert_eq!(binding.schema, schema);
        let original_documents: DefinitionReviewBundle =
            serde_json::from_value(arguments["review"].clone()).unwrap();
        assert_eq!(version.review.documents, original_documents.documents);
        print_record(
            "registered_plan_contract",
            json!({
                "liveCodex":live,"schemaBinding":binding,"planId":id,
                "versionId":version.version_id,"documentFields":field,"fingerprint":version.fingerprint,
            }),
        );
        if schema != "workflow-a" {
            continue;
        }
        rejected_edits(
            app, state, fixture, &session, &edit, &create, &request, &arguments, &receipt,
        );
    }
    let config = source.join("openspec/config.yaml");
    let retired = "schema: sdable-schema-v3\n";
    fs::write(&config, retired).unwrap();
    let session = open_global(state, project, SessionSpace::Changes, "retired-publish");
    let turn = start_turn(state, &session, "retired-publish");
    let (_, context) =
        session_context_materials::agent_runtime_context(state, &session, OutputLocale::EnUs)
            .unwrap();
    let error = agent_turn_tools::assemble(
        app,
        state,
        &session,
        &context,
        OutputLocale::EnUs,
        turn.turn_id(),
        &agent_runtime::capabilities::for_session(&session),
    )
    .err()
    .expect("retired workflow must fail publication");
    assert!(
        error
            .as_error()
            .to_string()
            .contains("sdable-schema-v3 is unavailable")
    );
    assert_eq!(fs::read_to_string(config).unwrap(), retired);
    print_record("retired_plan_publication", error.as_error().to_string());
}

fn launch(
    app: &tauri::AppHandle,
    state: &RegistryState,
    project: &ProjectId,
    tag: &str,
    live: bool,
) -> (
    AgentSession,
    agent_runtime::SessionTurnGuard,
    agent_turn_tools::TurnTools,
) {
    let session = if live {
        let mut current = state.sessions.lock(project).unwrap();
        let mut next = current.clone();
        let session = next
            .open_global_session(
                project,
                SessionSpace::Changes,
                "codex".into(),
                format!("plan:{tag}"),
            )
            .unwrap();
        current.persist(next).unwrap();
        session
    } else {
        open_global(state, project, SessionSpace::Changes, tag)
    };
    let mut turn = start_turn(state, &session, &format!("turn:{tag}"));
    let (_, tools) = assemble(app, &session, &mut turn);
    (session, turn, tools)
}

#[allow(clippy::too_many_arguments)]
fn rejected_edits(
    app: &tauri::AppHandle,
    state: &RegistryState,
    fixture: &Fixture,
    session: &AgentSession,
    edit: &agents::DynamicTool,
    create: &agents::DynamicTool,
    request: &str,
    arguments: &Value,
    receipt: &Value,
) {
    let source = &fixture.project.source_path;
    let project = &fixture.project.id;
    let repo = DefinitionPlanRepository::open(&fixture.database, project).unwrap();
    let id = receipt["planId"].as_str().unwrap();
    let path = source.join("openspec/schemas/workflow-a/templates/review.md");
    fs::write(path, "# Same workflow, different revision\n").unwrap();
    git(source, &["add", "openspec/schemas"]);
    git(
        source,
        &["commit", "-m", "change same-name workflow digest"],
    );
    let invalid = json!({"planId":id,"review":{"malformed":true}});
    let refresh = call(edit, session, "same-name-stale", invalid.clone());
    let refresh = refresh.data.unwrap();
    assert_eq!(refresh["reason"], "plan-workflow-refresh");
    assert_ne!(
        refresh["publishedSchemaBinding"],
        refresh["currentSchemaBinding"]
    );
    let (new_session, _turn, tools) = launch(app, state, project, "new-digest", false);
    let edit_new = tool(&tools, agents::SdableTool::EditDefinitionPlan);
    let mismatch = call(
        &edit_new,
        &new_session,
        "same-name-mismatch",
        invalid.clone(),
    );
    let mismatch = mismatch.data.unwrap();
    assert_eq!(mismatch["reason"], "plan-schema-mismatch");
    assert_eq!(
        mismatch["planSchemaBinding"]["schema"],
        mismatch["currentSchemaBinding"]["schema"]
    );
    assert_ne!(
        mismatch["planSchemaBinding"]["identity"]["digest"],
        mismatch["currentSchemaBinding"]["identity"]["digest"]
    );

    configure(app, project, "workflow-b");
    let (other_session, _turn, tools) = launch(app, state, project, "other-workflow", false);
    let other = tool(&tools, agents::SdableTool::EditDefinitionPlan);
    let cross = call(&other, &other_session, "different-workflow", invalid);
    let cross = cross.data.unwrap();
    assert_eq!(cross["reason"], "plan-schema-mismatch");
    assert_eq!(cross["planSchemaBinding"]["schema"], "workflow-a");
    assert_eq!(cross["currentSchemaBinding"]["schema"], "workflow-b");
    let replay = accepted(call(create, session, request, arguments.clone()));
    assert_eq!(replay, *receipt);
    assert_eq!(repo.project_plan_versions(id).unwrap().1.len(), 1);
    print_record(
        "plan_contract_mismatch_and_replay",
        json!({
            "refresh":refresh,"sameNameEdit":mismatch,"switchedWorkflowEdit":cross,
            "replayedVersionId":replay["versionId"],"storedVersionCount":1,
        }),
    );
}
