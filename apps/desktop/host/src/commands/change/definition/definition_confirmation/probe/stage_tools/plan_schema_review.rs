use super::*;

pub(super) fn required_artifacts(app: &tauri::AppHandle, state: &RegistryState, fixture: &Fixture) {
    let source = &fixture.project.source_path;
    let project = &fixture.project.id;
    let schema = "required-pattern";
    let root = source.join("openspec/schemas").join(schema);
    fs::create_dir_all(root.join("templates")).unwrap();
    fs::write(root.join("templates/material.md"), "# Material\n").unwrap();
    fs::write(
        root.join("schema.yaml"),
        r#"name: required-pattern
version: 1
artifacts:
  - id: proposal
    generates: proposal.md
    template: material.md
    description: Proposal
    requires: [reviews]
  - id: reviews
    generates: reviews/*.md
    template: material.md
    description: Reviews
    requires: [inputs]
  - id: inputs
    generates: inputs/*.md
    template: material.md
    description: Inputs
  - id: notes
    generates: notes.md
    template: material.md
    description: Optional notes
apply:
  requires: [proposal, reviews]
"#,
    )
    .unwrap();
    git(source, &["add", "openspec/schemas"]);
    git(
        source,
        &["commit", "-m", "declare required and optional outputs"],
    );
    configure(app, project, schema);
    let (session, _turn, tools) = launch(app, state, project, schema, false);
    let create = tool(&tools, agents::SdableTool::CreateDefinitionPlan);
    let edit = tool(&tools, agents::SdableTool::EditDefinitionPlan);
    let read = tool(&tools, agents::SdableTool::ReadContext);
    let repo = DefinitionPlanRepository::open(&fixture.database, project).unwrap();
    let files_description =
        |tool: &agents::DynamicTool| {
            tool.input_schema["properties"]["review"]["properties"]["documents"]["properties"]
            ["files"]["description"].as_str().unwrap().to_owned()
        };
    let published = files_description(&create);
    assert_eq!(published, files_description(&edit));
    for rule in [
        "proposal: \"proposal.md\" (required)",
        "reviews: \"reviews/*.md\" (required)",
        "inputs: \"inputs/*.md\" (required)",
        "notes: \"notes.md\" (optional)",
    ] {
        assert!(published.contains(rule), "{published}");
    }
    let mut arguments = json!({"review":{"version":1,"locale":"en-US","title":"Review Plan",
        "description":"Record the review and its inputs",
        "documents":{"files":[{"path":"proposal.md","content":"# Proposal\n"}]}}});
    let omit = |tool, request, args: &Value, expected_path| {
        let result = call(tool, &session, request, args.clone());
        assert!(result.is_error, "{result:?}");
        let data = result.data.unwrap();
        assert_eq!(data["issues"][0]["path"], expected_path, "{data}");
        data
    };
    let missing_create = omit(
        &create,
        "missing-required-create",
        &arguments,
        "reviews/*.md",
    );
    let plans_after_missing_create = repo
        .linked_project_plans(session.id.as_str())
        .unwrap()
        .len();
    assert_eq!(plans_after_missing_create, 0);
    arguments["review"]["documents"]["files"]
        .as_array_mut()
        .unwrap()
        .push(json!({"path":"reviews/first.md","content":"# First review\n"}));
    let missing_dependency = omit(
        &create,
        "missing-transitive-dependency",
        &arguments,
        "inputs/*.md",
    );
    arguments["review"]["documents"]["files"]
        .as_array_mut()
        .unwrap()
        .push(json!({"path":"inputs/source.md","content":"# Source input\n"}));
    let original = arguments["review"]["documents"]["files"].clone();
    let first = accepted(call(
        &create,
        &session,
        "complete-required-create",
        arguments.clone(),
    ));
    let id = first["planId"].as_str().unwrap();
    arguments["planId"] = json!(id);
    arguments["review"]["documents"]["files"]
        .as_array_mut()
        .unwrap()
        .remove(1);
    let missing_edit = omit(&edit, "missing-required-edit", &arguments, "reviews/*.md");
    let unchanged = repo.project_plan_versions(id).unwrap().1;
    assert_eq!(unchanged.len(), 1);
    assert_eq!(unchanged[0].version_id, first["versionId"]);
    arguments["review"]["documents"]["files"]
        .as_array_mut()
        .unwrap()
        .insert(
            1,
            json!({"path":"reviews/next.md","content":"# Updated review\n"}),
        );
    let second = accepted(call(
        &edit,
        &session,
        "complete-required-edit",
        arguments.clone(),
    ));
    let versions = [&first, &second]
        .into_iter()
        .enumerate()
        .map(|(offset, receipt)| {
            let result = call(
                &read,
                &session,
                &format!("read-required-version:{offset}"),
                json!({"ref":id,"offset":offset}),
            );
            assert!(!result.is_error, "{}", result.message);
            let stored = result.data.unwrap()["storedVersion"].clone();
            assert_eq!(stored["versionId"], receipt["versionId"]);
            assert_eq!(stored["fingerprint"], receipt["fingerprint"]);
            assert_eq!(stored["schemaBinding"]["schema"], schema);
            stored
        })
        .collect::<Vec<_>>();
    assert_eq!(versions[0]["review"]["documents"]["files"], original);
    assert_eq!(
        versions[1]["review"]["documents"]["files"],
        arguments["review"]["documents"]["files"]
    );
    assert_ne!(versions[0]["fingerprint"], versions[1]["fingerprint"]);
    print_record(
        "required_external_artifacts",
        json!({
            "publishedByBothTools":published,"missingCreate":missing_create,"plansAfterMissingCreate":plans_after_missing_create,
            "missingDependency":missing_dependency,"missingEdit":missing_edit,"versionsAfterMissingEdit":unchanged.len(),"versions":versions,
        }),
    );
}

pub(super) fn run(app: &tauri::AppHandle, state: &RegistryState, fixture: &Fixture) {
    let context_only = std::env::args_os().any(|arg| arg == "--review-context");
    let initiative_only = std::env::args_os().any(|arg| arg == "--review-initiative");
    if !context_only && !initiative_only {
        external_patterns(app, state, fixture);
    }
    if !initiative_only {
        materials(app, state, fixture);
    }
    if !context_only {
        initiative_replay(app, state, fixture);
    }
}

fn external_patterns(app: &tauri::AppHandle, state: &RegistryState, fixture: &Fixture) {
    let source = &fixture.project.source_path;
    let project = &fixture.project.id;
    let repo = DefinitionPlanRepository::open(&fixture.database, project).unwrap();
    for (schema, pattern) in [
        ("bracket-workflow", "de[st]ign.md"),
        ("extglob-workflow", "@(design|draft).md"),
    ] {
        write_external(source, schema, pattern);
    }
    git(source, &["add", "openspec/schemas"]);
    git(
        source,
        &["commit", "-m", "declare native artifact patterns"],
    );
    for (schema, pattern) in [
        ("bracket-workflow", "de[st]ign.md"),
        ("extglob-workflow", "@(design|draft).md"),
    ] {
        configure(app, project, schema);
        let (session, _turn, tools) = launch(app, state, project, schema, false);
        let create = tool(&tools, agents::SdableTool::CreateDefinitionPlan);
        let edit = tool(&tools, agents::SdableTool::EditDefinitionPlan);
        let docs =
            &create.input_schema["properties"]["review"]["properties"]["documents"]["properties"];
        assert!(
            docs["files"]["description"]
                .as_str()
                .unwrap()
                .contains(pattern)
        );
        let mut args = json!({"review":{"version":1,"locale":"en-US","title":"Design review",
            "description":"Record a design review",
            "documents":{"files":[{"path":"design.md","content":"# Design review\n"}]}}});
        let padded_path = |input: &Value| {
            let mut padded = input.clone();
            padded["review"]["documents"]["files"][0]["path"] = json!(" design.md ");
            padded
        };
        let padded_create = call(
            &create,
            &session,
            &format!("pattern-padded-create:{schema}"),
            padded_path(&args),
        );
        assert!(padded_create.is_error);
        let padded_create = padded_create.data.unwrap();
        assert_eq!(
            padded_create["issues"][0]["path"],
            "review.documents.files[0].path"
        );
        let first = accepted(call(
            &create,
            &session,
            &format!("pattern-create:{schema}"),
            args.clone(),
        ));
        args["planId"] = first["planId"].clone();
        args["review"]["documents"]["files"][0]["content"] = json!("# Revised design review\n");
        let padded_edit = call(
            &edit,
            &session,
            &format!("pattern-padded-edit:{schema}"),
            padded_path(&args),
        );
        assert!(padded_edit.is_error);
        let padded_edit = padded_edit.data.unwrap();
        assert_eq!(
            padded_edit["issues"][0]["path"],
            "review.documents.files[0].path"
        );
        let second = accepted(call(
            &edit,
            &session,
            &format!("pattern-edit:{schema}"),
            args.clone(),
        ));
        args["review"]["documents"]["files"][0]["path"] = json!("unmatched.md");
        let unmatched = call(
            &edit,
            &session,
            &format!("pattern-unmatched:{schema}"),
            args,
        );
        assert!(unmatched.is_error, "{}", unmatched.message);
        let unmatched = unmatched.data.unwrap();
        assert_eq!(
            unmatched["issues"][0]["path"], "unmatched.md",
            "{unmatched}"
        );
        let versions = repo
            .project_plan_versions(first["planId"].as_str().unwrap())
            .unwrap()
            .1;
        assert_eq!(versions.len(), 2);
        assert_eq!(
            repo.linked_project_plans(session.id.as_str())
                .unwrap()
                .len(),
            1
        );
        assert_eq!(versions[1].version_id, second["versionId"]);
        assert!(
            versions
                .iter()
                .all(|version| version.review.documents.files[0].path == "design.md")
        );
        assert_eq!(
            versions[1].review.documents.files[0].content,
            "# Revised design review\n"
        );
        print_record(
            "external_artifact_pattern",
            json!({
                "pattern":pattern,"first":first,"second":second,"unmatched":unmatched,
                "paddedCreate":padded_create,"paddedEdit":padded_edit,"versionCount":versions.len(),
                "storedPath":versions[1].review.documents.files[0].path,
            }),
        );
    }
    let schema = "extglob-workflow";
    write_external(source, schema, " design.md ");
    let session = open_global(state, project, SessionSpace::Changes, "padded-declaration");
    let turn = start_turn(state, &session, "padded-declaration");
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
    .expect("the unsupported output path must fail Plan tool publication");
    let diagnostic = error.as_error().to_string();
    assert!(
        diagnostic.contains("extglob-workflow is unavailable"),
        "{diagnostic}"
    );
    assert!(diagnostic.contains("\" design.md \""), "{diagnostic}");
    print_record(
        "external_artifact_unavailable_at_publication",
        json!(diagnostic),
    );
}

pub(super) fn candidate() -> Value {
    json!({"review":{"version":1,"locale":"en-US","title":"Register review Context",
        "description":"Allow isolated reviews of the delivered marker.",
        "documents":{
            "proposal":"## Why\n\nAllow isolated reviews of the delivered marker.\n\n## What Changes\n\n- Register a review Context.\n\n## Impact\n\nReview workspace only.\n",
            "design":"## Context\n\nReview the marker in an isolated workspace.\n\n## Decisions\n\nKeep the review Context independent.\n",
            "tasks":"## 1. Review\n\n- [ ] 1.1 Register the Context.\n",
            "specs":[]
        }
    }})
}

fn sdable_candidate() -> Value {
    let mut args = candidate();
    args["review"]["documents"]["contexts"] = json!([{
        "context":"probe",
        "content":"name: Probe\nowns: Review markers\nboundary: Isolated reviews\n",
    }]);
    args
}

fn materials(app: &tauri::AppHandle, state: &RegistryState, fixture: &Fixture) {
    let project = &fixture.project.id;
    let repo = DefinitionPlanRepository::open(&fixture.database, project).unwrap();
    for schema in ["spec-driven", "sdable-schema-v1"] {
        configure(app, project, schema);
        let (session, _turn, tools) = launch(app, state, project, schema, false);
        let create = tool(&tools, agents::SdableTool::CreateDefinitionPlan);
        let needed =
            &create.input_schema["properties"]["review"]["properties"]["documents"]["required"];
        assert!(needed.as_array().unwrap().contains(&json!("specs")));
        let args = if schema == "sdable-schema-v1" {
            sdable_candidate()
        } else {
            candidate()
        };
        let mut missing = args.clone();
        missing["review"]["documents"]
            .as_object_mut()
            .unwrap()
            .remove("specs");
        let mut unknown = args.clone();
        unknown["review"]["documents"]["unexpected"] = json!("ignored before validation");
        for (id, request, path) in [
            ("missing-specs", missing, "review.documents.specs"),
            ("unknown-field", unknown, "review.documents.unexpected"),
        ] {
            let outcome = call(&create, &session, id, request);
            assert!(outcome.is_error);
            let diagnostic = outcome.data.unwrap();
            assert_eq!(diagnostic["issues"][0]["path"], path, "{diagnostic}");
            print_record(
                "invalid_plan_material",
                json!({"schema":schema,"diagnostic":diagnostic}),
            );
        }
        assert!(
            repo.linked_project_plans(session.id.as_str())
                .unwrap()
                .is_empty()
        );
        if schema == "spec-driven" {
            let official = json!({"review":plan()});
            accepted(call(&create, &session, "explicit-official-specs", official));
        } else {
            let first = accepted(call(&create, &session, "context-only", args.clone()));
            context_edit_and_readback(state, fixture, &session, &tools, first, args.clone());
            legacy_request_replay(state, fixture, &session, &create);
        }
    }
}

fn legacy_request_replay(
    state: &RegistryState,
    fixture: &Fixture,
    session: &AgentSession,
    create: &agents::DynamicTool,
) {
    let repo = DefinitionPlanRepository::open(&fixture.database, &fixture.project.id).unwrap();
    let mut original = sdable_candidate();
    original["review"]["destinationRef"] = Value::Null;
    let review = serde_json::from_value(original["review"].clone()).unwrap();
    let label = "legacy-explicit-null";
    let invocation = probe_invocation(session, label);
    let stored = repo
        .publish_project_submission(
            sdable_core::session::ProjectPlanSubmission {
                request_id: &invocation.invocation_id,
                target: None,
                review: &review,
                material_commit: &fixture.commit,
                source_ref: "HEAD",
                source_session: None,
                source_turn: None,
            },
            || Ok(()),
            |_, _| {},
        )
        .unwrap();
    let unadmitted = |args| {
        agents::with_tool_invocation(Some(probe_invocation(session, label)), || {
            crate::commands::project_plan_submission::replay(
                &state.sessions,
                session,
                create.name.as_str(),
                args,
            )
        })
    };
    let normal = call(create, session, label, original.clone());
    let fallback = unadmitted(original.clone());
    print_record(
        "legacy_request_replay_observed",
        json!({
            "normalError":normal.is_error,"normalMessage":normal.message,
            "fallbackError":fallback.as_ref().err().map(|error| error.as_error().to_string()),
        }),
    );
    let normal = accepted(normal);
    let fallback = accepted(fallback.unwrap().unwrap());
    assert_eq!(normal["versionId"], stored.version_id);
    assert_eq!(normal, fallback);
    let mut changed = original;
    changed["review"]["description"] = json!("Different request content");
    let conflict = call(create, session, label, changed.clone());
    assert!(conflict.is_error);
    let conflict = conflict.data.unwrap();
    assert_eq!(conflict["reason"], "plan-request-mismatch");
    let fallback_conflict = unadmitted(changed).unwrap_err();
    assert_eq!(
        fallback_conflict
            .operation_rejection()
            .unwrap()
            .data
            .as_ref(),
        Some(&conflict)
    );
    let count = repo.project_plan_versions(&stored.plan_id).unwrap().1.len();
    assert_eq!(count, 1);
    print_record(
        "historical_request_replay",
        json!({
            "receiptOrigin":"typed repository fixture matching the migrated v5 receipt shape",
            "destinationRef":null,"normal":normal,"fallback":fallback,"changed":conflict,"versions":count,
        }),
    );
}

fn initiative_replay(app: &tauri::AppHandle, state: &RegistryState, fixture: &Fixture) {
    use sdable_core::initiative_plan::{
        InitiativePlanCreate, InitiativePlanRepository, InitiativePlanTarget,
    };

    let source = &fixture.project.source_path;
    let project = &fixture.project.id;
    let repo = DefinitionPlanRepository::open(&fixture.database, project).unwrap();
    let mut args = sdable_candidate();
    configure(app, project, "sdable-schema-v1");
    let (session, _turn, tools) = launch(app, state, project, "initiative-replay", false);
    let create = tool(&tools, agents::SdableTool::CreateDefinitionPlan);
    let initiatives = InitiativePlanRepository::open(&fixture.database, project).unwrap();
    let base = git(source, &["rev-parse", "HEAD"]);
    let draft = initiatives
        .create_draft(InitiativePlanCreate {
            request_id: "probe-create-initiative",
            title: "Review markers",
            description: "Isolated marker review",
            target: &InitiativePlanTarget::Create,
            destination_ref: &git(source, &["branch", "--show-current"]),
            base_commit: &base,
            members: &[],
            source_session: Some(session.id.as_str()),
        })
        .unwrap();
    args["initiativePlanId"] = json!(draft.initiative_id);
    args["dependsOn"] = json!([]);
    let first = accepted(call(&create, &session, "initiative-member", args.clone()));
    assert!(first["initiative"].is_object());
    let replay = accepted(call(&create, &session, "initiative-member", args.clone()));
    assert_eq!(first, replay);
    let mut changed = args.clone();
    changed["dependsOn"] = json!(["plan:other"]);
    let mut removed = args;
    removed.as_object_mut().unwrap().remove("initiativePlanId");
    removed.as_object_mut().unwrap().remove("dependsOn");
    let conflicts = [changed, removed].map(|request| {
        let outcome = call(&create, &session, "initiative-member", request);
        assert!(outcome.is_error);
        let data = outcome.data.unwrap();
        assert_eq!(data["reason"], "plan-request-mismatch");
        data
    });
    let id = first["planId"].as_str().unwrap();
    assert_eq!(repo.project_plan_versions(id).unwrap().1.len(), 1);
    let registration = initiatives
        .member_registration(
            &draft.initiative_id,
            id,
            first["versionId"].as_str().unwrap(),
        )
        .unwrap();
    assert_eq!(first["initiative"], json!(registration));
    print_record(
        "initiative_request_replay",
        json!({
            "first":first,"replay":replay,"conflicts":conflicts,"versionCount":1,
        }),
    );
}

fn context_edit_and_readback(
    state: &RegistryState,
    fixture: &Fixture,
    session: &AgentSession,
    tools: &agent_turn_tools::TurnTools,
    first: Value,
    mut args: Value,
) {
    let edit = tool(tools, agents::SdableTool::EditDefinitionPlan);
    let create = tool(tools, agents::SdableTool::CreateDefinitionPlan);
    let read = tool(tools, agents::SdableTool::ReadContext);
    let batch = tool(tools, agents::SdableTool::ReadContextBatch);
    let repo = DefinitionPlanRepository::open(&fixture.database, &fixture.project.id).unwrap();
    let id = first["planId"].as_str().unwrap();
    let first_version = repo.latest_project_plan_version(id).unwrap().unwrap();
    let replayed = accepted(call(&create, session, "context-only", args.clone()));
    assert_eq!(first, replayed);
    let mut omitted = args.clone();
    omitted["review"]["documents"]
        .as_object_mut()
        .unwrap()
        .remove("specs");
    let replay = call(&create, session, "context-only", omitted.clone());
    assert!(replay.is_error);
    let replay = replay.data.unwrap();
    assert_eq!(replay["reason"], "plan-request-mismatch");
    assert_eq!(replay["issues"][0]["path"], "review.documents.specs");
    let unadmitted =
        agents::with_tool_invocation(Some(probe_invocation(session, "context-only")), || {
            crate::commands::project_plan_submission::replay(
                &state.sessions,
                session,
                agents::SdableTool::CreateDefinitionPlan.as_str(),
                omitted,
            )
        })
        .unwrap_err();
    let rejection = unadmitted
        .operation_rejection()
        .unwrap()
        .data
        .as_ref()
        .unwrap();
    assert_eq!(rejection, &replay);
    let mut raw_cases = Vec::new();
    for (label, pointer, issue_path) in [
        (
            "null-ref",
            "/review/destinationRef",
            "review.destinationRef",
        ),
        (
            "null-binding",
            "/review/schemaBinding",
            "review.schemaBinding",
        ),
        (
            "null-specs",
            "/review/documents/specs",
            "review.documents.specs",
        ),
        (
            "unknown-context",
            "/review/documents/contexts/0/extra",
            "review.documents.contexts[0].extra",
        ),
    ] {
        let mut changed = args.clone();
        let (parent, key) = pointer.rsplit_once('/').unwrap();
        changed
            .pointer_mut(parent)
            .unwrap()
            .as_object_mut()
            .unwrap()
            .insert(key.into(), Value::Null);
        let fresh = call(&create, session, label, changed.clone());
        assert!(fresh.is_error, "{fresh:?}");
        let fresh = fresh.data.unwrap();
        assert_eq!(fresh["issues"][0]["path"], issue_path, "{fresh}");
        let repeated = call(&create, session, "context-only", changed.clone());
        assert!(repeated.is_error);
        let repeated = repeated.data.unwrap();
        assert_eq!(repeated["reason"], "plan-request-mismatch");
        assert_eq!(repeated["issues"][0]["path"], issue_path);
        let lost =
            agents::with_tool_invocation(Some(probe_invocation(session, "context-only")), || {
                crate::commands::project_plan_submission::replay(
                    &state.sessions,
                    session,
                    agents::SdableTool::CreateDefinitionPlan.as_str(),
                    changed,
                )
            })
            .unwrap_err();
        assert_eq!(
            lost.operation_rejection().unwrap().data.as_ref(),
            Some(&repeated)
        );
        raw_cases.push(json!({"case":label,"fresh":fresh,"replayed":repeated}));
    }
    let mut empty_predecessors = args.clone();
    empty_predecessors["dependsOn"] = json!([]);
    let changed = call(&create, session, "context-only", empty_predecessors);
    assert!(changed.is_error);
    let changed = changed.data.unwrap();
    assert_eq!(changed["reason"], "plan-request-mismatch");
    let mut reordered = args.clone();
    let review = reordered["review"].as_object_mut().unwrap();
    let locale = review.remove("locale").unwrap();
    review.insert("locale".into(), locale);
    assert_eq!(
        accepted(call(&create, session, "context-only", reordered)),
        first
    );
    let mut padded = args.clone();
    padded["review"]["documents"]["contexts"][0]["context"] = json!(" probe ");
    let invalid = call(&create, session, "padded-context", padded);
    assert!(invalid.is_error);
    let invalid = invalid.data.unwrap();
    assert_eq!(
        invalid["issues"][0]["path"],
        "review.documents.contexts[0].context"
    );
    assert_eq!(
        repo.linked_project_plans(session.id.as_str())
            .unwrap()
            .len(),
        1
    );
    assert_eq!(repo.project_plan_versions(id).unwrap().1.len(), 1);
    print_record(
        "raw_plan_material_replay",
        json!({
            "sameReceipt":replayed,"missingOnReplay":replay,"missingAfterAdmissionLoss":rejection,
            "paddedContext":invalid,"rawCases":raw_cases,"explicitEmptyPredecessors":changed,"plans":1,"versions":1,
        }),
    );
    let other = accepted(call(&create, session, "context-second-plan", args.clone()));
    args["planId"] = first["planId"].clone();
    args["review"]["documents"]["contexts"][0]["content"] = json!(
        "name: Probe\nowns: Review markers\nboundary: Isolated reviews\noutgoing:\n  - to: missing\n    contract: Read marker input\n"
    );
    let bad = call(&edit, session, "invalid-context", args.clone());
    assert!(bad.is_error);
    assert!(
        bad.message.contains("probe") && bad.message.contains("missing"),
        "{}",
        bad.message
    );
    let diagnostic = bad.data.unwrap();
    assert_eq!(diagnostic["reason"], "contextMapInvalid");
    assert!(
        diagnostic["issues"][0]["message"]
            .as_str()
            .unwrap()
            .contains("probe -> missing")
    );
    assert_eq!(
        json!(repo.project_plan_versions(id).unwrap().1),
        json!([first_version])
    );
    args["review"]["documents"]["contexts"][0]["content"] = json!(
        "name: Probe\nowns: Review markers\nboundary: Isolated reviews\noutgoing:\n  - to: peer\n    contract: Read marker input\n"
    );
    args["review"]["documents"]["contexts"].as_array_mut().unwrap().push(json!({
        "context":"peer","content":"name: Peer\nowns: Peer review inputs\nboundary: Isolated inputs\n",
    }));
    let mut change = plan();
    for spec in &mut change.documents.specs {
        spec.capability = format!("probe/{}", spec.capability);
    }
    args["review"]["documents"]["specs"] = json!(change.documents.specs);
    args["review"]["documents"]["proposal"] = json!(
        change
            .documents
            .proposal
            .replace("`probe-alpha`", "`probe/probe-alpha`")
            .replace("`probe-beta`", "`probe/probe-beta`")
    );
    let edited = accepted(call(&edit, session, "corrected-context", args.clone()));
    let single = |plan: &Value, offset: usize| {
        let outcome = call(
            &read,
            session,
            "read-independent-plan",
            json!({"ref":plan,"offset":offset}),
        );
        assert!(!outcome.is_error, "{}", outcome.message);
        outcome.data.unwrap()
    };
    let original_read = single(&first["planId"], 0);
    let edited_read = single(&first["planId"], 1);
    let other_read = single(&other["planId"], 0);
    assert!(original_read["current"] == false);
    assert_eq!(original_read["storedVersion"], json!(first_version));
    let mixed = call(
        &batch,
        session,
        "read-plan-id-set",
        json!({"operation":"materials","requests":[
            {"ref":first["planId"],"version":edited_read["version"],"offset":1},
            {"ref":other["planId"],"version":other_read["version"]},
        ]}),
    );
    assert!(!mixed.is_error, "{}", mixed.message);
    let mixed = mixed.data.unwrap();
    assert_eq!(mixed["items"][0]["result"], edited_read);
    assert_eq!(mixed["items"][1]["result"], other_read);
    let human = json!(
        crate::commands::definition_material_read::material_page(state, &session.id).unwrap()
    );
    let observed = &human["definitionPlans"][0];
    assert_eq!(
        observed["latestProposalEventId"], edited["versionId"],
        "{human}"
    );
    assert_eq!(observed["fingerprint"], edited["fingerprint"]);
    assert_eq!(observed["review"]["documents"], args["review"]["documents"]);
    assert_eq!(
        human["definitionPlans"][1]["latestProposalEventId"],
        other["versionId"]
    );
    print_record(
        "context_edit_and_readback",
        json!({
            "first":first,"rejected":diagnostic,"corrected":edited,"batchMatchesSingle":true,
            "humanVersion":observed["latestProposalEventId"],"humanDocuments":observed["review"]["documents"],
            "originalVersionStillReadable":true,
        }),
    );

    let source = &fixture.project.source_path;
    let mut only = sdable_candidate();
    let declaration = source.join("openspec/specs/probe/context.yaml");
    fs::create_dir_all(declaration.parent().unwrap()).unwrap();
    let original_context = &only["review"]["documents"]["contexts"][0]["content"];
    fs::write(&declaration, original_context.as_str().unwrap()).unwrap();
    git(source, &["add", "openspec/specs/probe/context.yaml"]);
    let commit = git(
        source,
        &["commit", "-m", "establish the existing Context declaration"],
    );
    only["planId"] = other["planId"].clone();
    only["review"]["documents"]["contexts"][0]["content"] =
        json!("name: Probe\nowns: Updated review markers\nboundary: Isolated reviews\n");
    let updated = accepted(call(
        &edit,
        session,
        "existing-context-only-edit",
        only.clone(),
    ));
    let prior = single(&other["planId"], 0);
    let subsequent = single(&other["planId"], 1);
    let prior = &prior["storedVersion"];
    let subsequent = &subsequent["storedVersion"];
    let mut expected = prior["review"]["documents"].clone();
    expected["contexts"] = only["review"]["documents"]["contexts"].clone();
    assert_eq!(prior["versionId"], other["versionId"]);
    assert_eq!(subsequent["versionId"], updated["versionId"]);
    assert_ne!(prior["fingerprint"], subsequent["fingerprint"]);
    assert_eq!(subsequent["review"]["documents"], expected);
    assert_eq!(
        subsequent["materialCommit"],
        git(source, &["rev-parse", "HEAD"])
    );
    print_record(
        "existing_context_only_edit",
        json!({"baseline":commit,"original":prior,"edited":subsequent,"specs":[]}),
    );
}
