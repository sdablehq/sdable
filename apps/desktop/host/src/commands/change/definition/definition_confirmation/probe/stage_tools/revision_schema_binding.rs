use super::*;

pub(super) fn reject_colliding_paths(
    revise: &agents::DynamicTool,
    session: &AgentSession,
    fixture: &Fixture,
    change: &ChangeRecord,
    arguments: &Value,
) {
    let plan =
        sdable_core::session::DefinitionPlanRepository::open(&fixture.database, &change.project_id)
            .unwrap();
    let mut rejections = Vec::new();
    for reverse in [false, true] {
        let mut invalid = arguments.clone();
        let files = invalid["documents"]["files"].as_array_mut().unwrap();
        files.push(
            json!({"path":"review.md/notes.md","content":"A descendant of the submitted file"}),
        );
        if reverse {
            files.reverse();
        }
        let outcome = call(
            revise,
            session,
            &format!("colliding-paths-{reverse}"),
            invalid,
        );
        assert!(outcome.is_error, "{outcome:?}");
        let issue = &outcome.data.as_ref().unwrap()["issues"][0];
        let index = usize::from(!reverse);
        assert_eq!(issue["path"], format!("documents.files[{index}].path"));
        assert!(
            issue["message"]
                .as_str()
                .unwrap()
                .contains("another submitted file as a directory: review.md")
        );
        assert!(
            plan.has_undecided_revision_plan(&change.id)
                .unwrap()
                .is_none()
        );
        rejections.push(outcome);
    }
    print_record(
        "external_file_path_collisions",
        json!({"bothOrders":rejections,"pendingRevision":null}),
    );
}

pub(super) fn write_matching_prepared_spec(
    state: &RegistryState,
    fixture: &Fixture,
    change: &ChangeRecord,
) {
    let stored = state
        .change
        .authority
        .read_owned(&change.project_id, |repo| {
            repo.change(&change.project_id, &change.id)
                .map_err(ErrorInput::source)
        })
        .unwrap();
    let documents = stored.definition_documents.unwrap();
    let review = documents
        .files
        .iter()
        .find(|file| file.path == "review.md")
        .unwrap();
    let source = &fixture.project.source_path;
    let spec = source.join("openspec/specs/target/spec.md");
    fs::create_dir_all(spec.parent().unwrap()).unwrap();
    fs::write(&spec, &review.content).unwrap();
    git(source, &["add", "openspec/specs/target/spec.md"]);
    git(
        source,
        &[
            "commit",
            "-m",
            "bind a Current Spec with the exact saved Definition text",
        ],
    );
}

pub(super) fn read_shared_material(
    tools: &agent_turn_tools::TurnTools,
    session: &AgentSession,
    content: &str,
) {
    let single = tool(tools, agents::SdableTool::ReadContext);
    let batch = tool(tools, agents::SdableTool::ReadContextBatch);
    let catalog = call(
        &batch,
        session,
        "cross-source-index",
        json!({"operation":"index"}),
    )
    .data
    .unwrap();
    let entries: Vec<_> = catalog["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|item| {
            item["sources"].as_array().unwrap().iter().any(|source| {
                (source["kind"] == "recordedDefinition" && source["key"] == "review.md")
                    || (source["kind"] == "spec" && source["key"] == "target/spec")
            })
        })
        .collect();
    let [entry] = entries.as_slice() else {
        panic!("Expected one shared material: {entries:?}")
    };
    let sources = entry["sources"].as_array().unwrap();
    assert!(
        sources
            .iter()
            .any(|source| source["kind"] == "recordedDefinition" && source["key"] == "review.md")
    );
    assert!(
        sources
            .iter()
            .any(|source| source["kind"] == "spec" && source["key"] == "target/spec")
    );
    let request = json!({"ref":entry["ref"],"version":entry["version"]});
    let text = call(&single, session, "cross-source-single", request.clone())
        .data
        .unwrap();
    let material_batch = call(
        &batch,
        session,
        "cross-source-batch",
        json!({"operation":"materials","requests":[request]}),
    )
    .data
    .unwrap();
    assert_eq!(text["content"], content);
    assert_eq!(material_batch["items"][0]["result"], text);
    print_record(
        "prepared_spec_saved_definition_deduplication",
        json!({"index":entry,"single":text,"batch":material_batch}),
    );
}

pub(super) fn reject_undeclared_note(
    revise: &agents::DynamicTool,
    session: &AgentSession,
    fixture: &Fixture,
    change: &ChangeRecord,
    workspace_change: &Path,
    committed_change: &Path,
    arguments: &Value,
) {
    let mut invalid = arguments.clone();
    invalid["documents"]["files"]
        .as_array_mut()
        .unwrap()
        .push(json!({
            "path":"notes.md","content":"# Attempt to replace the ordinary note\n"
        }));
    let original = fs::read_to_string(committed_change.join("notes.md")).unwrap();
    let outcome = call(revise, session, "undeclared-existing-note", invalid);
    assert!(outcome.is_error, "{outcome:?}");
    let issues = outcome.data.as_ref().unwrap()["issues"].as_array().unwrap();
    assert!(issues.iter().any(|issue| issue["path"] == "notes.md"
        && issue["message"] == "The workflow does not declare this path"));
    let plans =
        sdable_core::session::DefinitionPlanRepository::open(&fixture.database, &change.project_id)
            .unwrap();
    assert!(
        plans
            .has_undecided_revision_plan(&change.id)
            .unwrap()
            .is_none()
    );
    let note_after = fs::read_to_string(workspace_change.join("notes.md")).unwrap();
    assert_eq!(note_after, original);
    print_record(
        "undeclared_existing_artifact_rejected",
        json!({
            "outcome":outcome,"pendingRevision":null,"originalNote":original,"workspaceNote":note_after,
        }),
    );
}

pub(super) fn missing_pin(
    app: &tauri::AppHandle,
    state: &RegistryState,
    fixture: &Fixture,
    change: &ChangeId,
    workspace: &Path,
    change_root: &Path,
) {
    let project = &fixture.project.id;
    let read = || {
        state
            .change
            .authority
            .read_owned(project, |repo| {
                repo.change(project, change).map_err(ErrorInput::source)
            })
            .unwrap()
    };
    let original = read();
    assert_eq!(
        original.workspace.state,
        sdable_core::authority::WorkspaceState::Active
    );
    assert!(original.definition_documents.is_some());
    assert!(original.definition_fingerprint.is_some());
    let session = open_session(state, &original, "missing-fixed-binding");
    let mut turn = start_turn(state, &session, "missing-fixed-binding");
    turn.bind_workspace(workspace).unwrap();
    let (_, tools) = assemble(app, &session, &mut turn);
    let ready = call(
        &tool(
            &tools,
            agents::SdableTool::GetOpenspecDefinitionInstructions,
        ),
        &session,
        "missing-pin-prepare",
        json!({}),
    );
    assert!(!ready.is_error, "{ready:?}");
    let revise = tool(&tools, agents::SdableTool::ProposeDefinitionRevision);
    let pin = change_root.join(sdable_core::openspec::CHANGE_GOVERNANCE_FILE);
    let metadata = change_root.join(".openspec.yaml");
    let unchanged_metadata = fs::read(&metadata).unwrap();
    let original_pin = fs::read(&pin).unwrap();
    fs::remove_file(&pin).unwrap();
    let mut published = Vec::new();
    let publication = crate::commands::definition_revision::append_tool(
        app,
        state,
        &session,
        turn.turn_id(),
        &mut published,
    )
    .unwrap_err();
    let submission = agents::with_tool_invocation(
        Some(probe_invocation(&session, "missing-pin-title")),
        || (revise.handler)(json!({"version":1,"locale":"en-US","title":"Must not be registered"})),
    )
    .unwrap_err();
    let publication = publication
        .find_source::<sdable_core::openspec::OpenSpecRuntimeError>()
        .unwrap()
        .to_string();
    let submission = submission
        .find_source::<sdable_core::openspec::OpenSpecRuntimeError>()
        .unwrap()
        .to_string();
    assert_eq!(publication, submission);
    assert!(
        publication.contains("requires an explicit governance binding"),
        "{publication}"
    );
    assert!(published.is_empty());
    let plans =
        sdable_core::session::DefinitionPlanRepository::open(&fixture.database, project).unwrap();
    assert!(plans.has_undecided_revision_plan(change).unwrap().is_none());
    assert_eq!(read(), original);
    assert_eq!(fs::read(&metadata).unwrap(), unchanged_metadata);
    assert!(!pin.exists());
    fs::write(pin, original_pin).unwrap();
    finish_turn(state, &session, turn);
    print_record(
        "materialized_binding_missing",
        json!({
            "publication":publication,"submission":submission,"pendingRevision":null,
            "stage":original.stage,"nativeMetadata":std::str::from_utf8(&unchanged_metadata).unwrap(),
        }),
    );
}
