use super::*;

pub(super) fn run(app: &tauri::AppHandle, state: &RegistryState, fixture: &Fixture) {
    let source = &fixture.project.source_path;
    let project = &fixture.project.id;
    write_external(source, "original-review", "review.md");
    write_external(source, "other-review", "approval.md");
    let config = source.join("openspec/config.yaml");
    fs::write(&config, "schema: original-review\n").unwrap();
    git(source, &["add", "openspec"]);
    git(
        source,
        &["commit", "-m", "Select original project-plan workflow"],
    );
    let original_commit = git(source, &["rev-parse", "HEAD"]);
    let origin = open_global(
        state,
        project,
        sdable_core::session::SessionSpace::Changes,
        "created-plan-origin",
    );
    let mut turn = start_turn(state, &origin, "created-plan-origin");
    let (_, tools) = assemble(app, &origin, &mut turn);
    let create = tool(&tools, agents::SdableTool::CreateDefinitionPlan);
    let created = call(
        &create,
        &origin,
        "created-plan",
        json!({"review":{
            "version":1,"locale":"en-US","title":"Review from a Plan","description":"Saved Description",
            "documents":{"files":[{"path":"review.md","content":"# Created from Project Plan\n"}]}
        }}),
    );
    assert!(!created.is_error, "{created:?}");
    let plan = created.data.unwrap();
    let single = call(
        &tool(&tools, agents::SdableTool::ReadContext),
        &origin,
        "created-plan-single-read",
        json!({"ref":plan["planId"]}),
    )
    .data
    .unwrap();
    let batch = call(
        &tool(&tools, agents::SdableTool::ReadContextBatch),
        &origin,
        "created-plan-batch-read",
        json!({"operation":"materials","requests":[
            {"ref":plan["planId"],"version":single["version"]},
            {"ref":plan["planId"],"version":"stale-plan-version"}
        ]}),
    );
    assert!(batch.is_error, "{batch:?}");
    let items = batch.data.unwrap();
    assert_eq!(items["items"][0]["result"], single);
    assert_eq!(items["items"][1]["status"], "error");
    print_record("project_plan_batch_read", items);
    let saved = tauri::async_runtime::block_on(
        crate::commands::definition_confirmation::confirm_definition_review(
            app.clone(),
            project.as_str().into(),
            plan["planId"].as_str().unwrap().into(),
            plan["versionId"].as_str().unwrap().into(),
            plan["fingerprint"].as_str().unwrap().into(),
            "create-from-fixed-project-plan".into(),
            OutputLocale::EnUs,
        ),
    );
    let saved = json!(saved);
    assert_eq!(saved["data"]["kind"], "accepted", "{saved}");
    finish_turn(state, &origin, turn);
    let repo =
        sdable_core::session::DefinitionPlanRepository::open(&fixture.database, project).unwrap();
    let creation = repo
        .project_plan_confirmation("create-from-fixed-project-plan")
        .unwrap()
        .unwrap();
    assert_eq!(
        creation.version.material_commit.as_deref(),
        Some(original_commit.as_str())
    );
    let id = creation.change_id.as_ref().unwrap();
    let read = || {
        state
            .change
            .authority
            .read_owned(project, |repo| {
                repo.change(project, id).map_err(ErrorInput::source)
            })
            .unwrap()
    };
    let change = read();
    assert_eq!(change.stage, Stage::Draft);
    assert_eq!(
        change.workspace.state,
        sdable_core::authority::WorkspaceState::Planned
    );
    assert!(
        repo.first_accepted_revision_with_documents(id)
            .unwrap()
            .is_none()
    );
    let session = open_session(state, &change, "created-plan-draft");
    for current_default in ["other-review", "spec-driven"] {
        fs::write(&config, format!("schema: {current_default}\n")).unwrap();
        git(source, &["add", "openspec/config.yaml"]);
        git(
            source,
            &[
                "commit",
                "-m",
                "Switch default after Project Plan confirmation",
            ],
        );
        let mut turn = start_turn(state, &session, current_default);
        let (_, tools) = assemble(app, &session, &mut turn);
        let prepare = tool(
            &tools,
            agents::SdableTool::GetOpenspecDefinitionInstructions,
        );
        let revise = tool(&tools, agents::SdableTool::ProposeDefinitionRevision);
        let prepared = call(
            &prepare,
            &session,
            &format!("prepare-{current_default}"),
            json!({}),
        );
        assert!(!prepared.is_error, "{prepared:?}");
        let before = read();
        let contents = format!("# Revision while default is {current_default}\n");
        let result = call(
            &revise,
            &session,
            &format!("revise-{current_default}"),
            external_revision(&contents),
        );
        assert!(!result.is_error, "{result:?}");
        let receipt = result.data.unwrap();
        let projection = review(state, &session, &receipt, None);
        assert_eq!(projection["stage"], "Draft");
        assert_eq!(
            projection["review"]["previousDocuments"]["files"][0]["content"],
            before.definition_documents.as_ref().unwrap().files[0].content
        );
        assert_eq!(projection["documents"]["files"][0]["content"], contents);
        let details = tauri::async_runtime::block_on(
            crate::commands::definition_revision::decision::read_definition_revision(
                app.clone(),
                project.as_str().into(),
                id.as_str().into(),
                receipt["proposalRevision"].as_u64().unwrap(),
                Some(receipt["planId"].as_str().unwrap().into()),
                Some(receipt["versionId"].as_str().unwrap().into()),
            ),
        )
        .unwrap();
        assert_eq!(details["proposal"]["stage"], projection["stage"]);
        assert_eq!(details["proposal"]["actionable"], projection["actionable"]);
        assert_eq!(details["proposal"]["documents"], projection["documents"]);
        assert_eq!(read(), before);
        accept_revision(state, &session, &receipt);
        finish_turn(state, &session, turn);
        let after = read();
        assert_eq!(after.stage, Stage::Draft);
        assert_eq!(
            after.workspace.state,
            sdable_core::authority::WorkspaceState::Planned
        );
        assert_eq!(after.title, before.title);
        assert_eq!(after.description, "Saved Description");
        assert_eq!(
            after.definition_documents.as_ref().unwrap().files[0].content,
            contents
        );
        let settled = review(state, &session, &receipt, Some("accept"));
        print_record(
            "project_plan_draft_fixed_schema",
            json!({
                "creationPlan":creation.version.version_id,"creationMaterial":original_commit,
                "projectDefault":current_default,"receipt":receipt,"review":projection,"detailStage":details["proposal"]["stage"],"settled":settled,
                "title":after.title,"description":after.description,"documents":after.definition_documents,
                "stage":after.stage,"workspace":after.workspace.state
            }),
        );
    }
}
