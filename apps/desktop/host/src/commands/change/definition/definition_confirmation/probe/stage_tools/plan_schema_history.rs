use super::*;

pub(super) fn run(app: &tauri::AppHandle, state: &RegistryState, fixture: &Fixture, live: bool) {
    use sdable_core::session::ProjectPlanSubmission;

    let project = &fixture.project.id;
    let source = &fixture.project.source_path;
    let config = source.join("openspec/config.yaml");
    let repo = DefinitionPlanRepository::open(&fixture.database, project).unwrap();
    let seed = |request, commit, review| {
        repo.publish_project_submission(
            ProjectPlanSubmission {
                request_id: request,
                target: None,
                review,
                material_commit: commit,
                source_ref: "HEAD",
                source_session: None,
                source_turn: None,
            },
            || Ok(()),
            |_, _| {},
        )
        .unwrap()
    };
    let original = plan();
    let explicit = seed("historical-explicit", &fixture.commit, &original);
    fs::write(&config, "locale: en-US\n").unwrap();
    let default_commit = commit_config(source, "historical default selection");
    let default = seed("historical-default", &default_commit, &original);
    configure(app, project, "spec-driven");
    let (session, _turn, tools) = launch(app, state, project, "unverified-package", false);
    let edit = tool(&tools, agents::SdableTool::EditDefinitionPlan);
    for (request, version) in [
        ("explicit-unverified", explicit),
        ("default-unverified", default),
    ] {
        let args = json!({"planId":version.plan_id,"review":original});
        let failure = rejected(
            call(&edit, &session, request, args),
            "plan-schema-unverifiable",
        );
        assert!(
            failure["issues"][0]["message"]
                .as_str()
                .unwrap()
                .contains("selects spec-driven")
        );
        assert_eq!(
            json!(repo.project_plan_versions(&version.plan_id).unwrap().1),
            json!([version])
        );
        print_record(
            "unverified_historical_package",
            json!({"case":request,"diagnostic":failure}),
        );
    }

    configure(app, project, "sdable-schema-v1");
    let mut older = original.clone();
    let prior_package = tempfile::tempdir().unwrap();
    let relative = Path::new("openspec/package/schemas/sdable-schema-v1");
    let schema = prior_package.path().join(relative);
    fs::create_dir_all(schema.join("templates")).unwrap();
    for file in ["schema.yaml", "governance-model.yaml"] {
        fs::copy(
            state.resource_dir.join(relative).join(file),
            schema.join(file),
        )
        .unwrap();
    }
    fs::write(
        schema.join("templates/tasks.md"),
        "# Previous package instructions\n",
    )
    .unwrap();
    let pin = sdable_core::openspec::formal_package_pin(prior_package.path()).unwrap();
    let pin: serde_json::Value = serde_yaml::from_str(&pin).unwrap();
    let mut identity = pin["schema"].clone();
    identity["model"] = pin["model"].clone();
    older.schema_binding = Some(
        serde_json::from_value(json!({"schema":"sdable-schema-v1","identity":identity})).unwrap(),
    );
    let version = seed("historical-pinned-package", &default_commit, &older);
    let (session, _turn, tools) = launch(app, state, project, "pinned-package-change", false);
    let edit = tool(&tools, agents::SdableTool::EditDefinitionPlan);
    let mismatch = rejected(
        call(
            &edit,
            &session,
            "changed-package",
            json!({
                "planId":version.plan_id,"review":{"malformed":true},
            }),
        ),
        "plan-schema-mismatch",
    );
    assert_eq!(mismatch["planSchemaBinding"]["schema"], "sdable-schema-v1");
    assert_eq!(
        mismatch["currentSchemaBinding"]["schema"],
        "sdable-schema-v1"
    );
    assert_ne!(
        mismatch["planSchemaBinding"],
        mismatch["currentSchemaBinding"]
    );
    assert_eq!(
        json!(repo.project_plan_versions(&version.plan_id).unwrap().1),
        json!([version])
    );
    print_record("historical_package_revision_mismatch", mismatch);

    write_external(source, "workflow-a", "review.md");
    fs::write(&config, "schema: workflow-a\n").unwrap();
    git(source, &["add", "openspec"]);
    git(
        source,
        &["commit", "-m", "fixed external historical workflow"],
    );
    let commit = git(source, &["rev-parse", "HEAD"]);
    let mut external = json!({"version":1,"locale":"en-US","title":"Review marker","description":"Review the marker",
        "documents":{"files":[{"path":"review.md","content":"# Original review\n"}]}});
    let original_external = serde_json::from_value(external.clone()).unwrap();
    let recoverable = seed("historical-external", &commit, &original_external);
    configure(app, project, "workflow-a");
    let (session, turn, tools) = launch(app, state, project, "historic-plan", live);
    let edit = tool(&tools, agents::SdableTool::EditDefinitionPlan);
    external["documents"]["files"][0]["content"] = json!("# Revised review\n");
    let args = json!({"planId":recoverable.plan_id,"review":external});
    let (request, receipt) = if live {
        live_submit(state, &session, turn.turn_id(), source, edit.clone(), &args)
    } else {
        let request = "edit-historical-plan";
        (
            request.to_owned(),
            accepted(call(&edit, &session, request, args.clone())),
        )
    };
    let (_, versions) = repo.project_plan_versions(&recoverable.plan_id).unwrap();
    assert_eq!(versions.len(), 2);
    assert_eq!(json!(versions[0]), json!(recoverable));
    assert!(versions[0].schema_binding.is_none());
    assert_eq!(
        versions[1].material_commit.as_deref(),
        Some(commit.as_str())
    );
    assert_eq!(
        versions[1].schema_binding.as_ref().unwrap().schema,
        "workflow-a"
    );
    assert_eq!(
        versions[1].review.documents.files[0].content,
        "# Revised review\n"
    );
    let replay = accepted(call(&edit, &session, &request, args.clone()));
    assert_eq!(receipt, replay);
    let mut conflicting = args;
    conflicting["review"]["title"] = json!("Different body");
    let conflict = rejected(
        call(&edit, &session, &request, conflicting),
        "plan-request-mismatch",
    );
    print_record(
        "historical_plan_edit",
        json!({
            "liveCodex":live,"historicalCommit":commit,"originalVersion":versions[0],
            "registered":receipt,"schemaBinding":versions[1].schema_binding,"replay":replay,"conflict":conflict,
        }),
    );
}

fn commit_config(source: &Path, message: &str) -> String {
    git(source, &["add", "openspec/config.yaml"]);
    git(source, &["commit", "-m", message]);
    git(source, &["rev-parse", "HEAD"])
}

fn rejected(result: agents::ToolOutcome, reason: &str) -> Value {
    assert!(result.is_error, "{}", result.message);
    let data = result.data.unwrap();
    assert_eq!(data["reason"], reason);
    data
}
