use super::*;
use crate::commands::predecessor_sync::{BaselineInputs, read_baseline};
use sdable_core::initiative_plan::{
    InitiativePlanCreate, InitiativePlanRepository, InitiativePlanTarget,
};

const CONTEXT: &str = "name: Review domain\nowns: Review markers\nboundary: Isolated fixture\n";

fn delta(domain: &str, operation: &str, text: &str) -> Value {
    json!({
        "capability":format!("{domain}/marker"),
        "content":format!("## {operation} Requirements\n\n{}", requirement(domain, text)),
    })
}

fn requirement(domain: &str, text: &str) -> String {
    format!(
        "### Requirement: {domain} marker\nThe system SHALL display {text}.\n\n#### Scenario: Marker visible\n- **WHEN** a user opens the marker\n- **THEN** the system displays {text}\n"
    )
}

pub(super) fn run(app: &tauri::AppHandle, state: &RegistryState, fixture: &Fixture, node: &Path) {
    let source = &fixture.project.source_path;
    let project = &fixture.project.id;
    configure(app, project, "sdable-schema-v1");
    let (session, _turn, tools) = launch(app, state, project, "exact-initiative-baselines", false);
    let create = tool(&tools, agents::SdableTool::CreateDefinitionPlan);
    let repo = DefinitionPlanRepository::open(&fixture.database, project).unwrap();
    let initiatives = InitiativePlanRepository::open(&fixture.database, project).unwrap();
    let base = git(source, &["rev-parse", "HEAD"]);
    let draft = initiatives
        .create_draft(InitiativePlanCreate {
            request_id: "create-fixed-initiative",
            title: "Review markers",
            description: "Check fixed material and two independent predecessors",
            target: &InitiativePlanTarget::Create,
            destination_ref: &git(source, &["branch", "--show-current"]),
            base_commit: &base,
            members: &[],
            source_session: Some(session.id.as_str()),
        })
        .unwrap();
    let head = source.join("openspec/specs/head-only");
    fs::create_dir_all(head.join("marker")).unwrap();
    fs::write(head.join("context.yaml"), CONTEXT).unwrap();
    fs::write(
        head.join("marker/spec.md"),
        format!("# head-only/marker Specification\n\n## Purpose\n\nA marker absent from the fixed initiative base.\n\n## Requirements\n\n{}", requirement("head-only", "the marker introduced after draft creation")),
    ).unwrap();
    git(source, &["add", "openspec/specs"]);
    git(
        source,
        &[
            "commit",
            "-m",
            "advance destination after fixing initiative base",
        ],
    );
    let advanced = git(source, &["rev-parse", "HEAD"]);
    assert_ne!(base, advanced);
    let mut args = review::candidate();
    args["initiativePlanId"] = json!(draft.initiative_id);
    let mut advances = args.clone();
    advances["review"]["documents"]["specs"] =
        json!([delta("head-only", "MODIFIED", "a replacement marker")]);
    let error =
        agents::with_tool_invocation(Some(probe_invocation(&session, "no-head-baseline")), || {
            (create.handler)(advances)
        })
        .unwrap_err();
    let Some(sdable_core::openspec::OpenSpecRuntimeError::CommandFailed { detail, issues }) =
        error.find_source()
    else {
        panic!("Expected the native archive diagnostic: {error:?}");
    };
    assert!(
        detail.contains("head-only/marker: target spec does not exist"),
        "{detail}"
    );
    let failure = json!({"message":detail,"issues":issues});
    let mut unowned = args.clone();
    unowned["review"]["documents"]["specs"] =
        json!([delta("unowned", "ADDED", "an unowned marker")]);
    let missing_context = call(&create, &session, "missing-context-owner", unowned);
    assert!(missing_context.is_error, "{}", missing_context.message);
    assert!(
        format!("{missing_context:?}").contains("openspec/specs/unowned/context.yaml"),
        "{missing_context:?}"
    );
    assert!(
        repo.linked_project_plans(session.id.as_str())
            .unwrap()
            .is_empty()
    );

    let add = |domain: &str| {
        let mut input = args.clone();
        input["review"]["documents"]["contexts"] = json!([{"context":domain,"content":CONTEXT}]);
        input["review"]["documents"]["specs"] =
            json!([delta(domain, "ADDED", "the original marker")]);
        accepted(call(&create, &session, domain, input))
    };
    let left = add("left");
    let right = add("right");
    args["dependsOn"] = json!([left["planId"], right["planId"]]);
    args["review"]["documents"]["specs"] = json!([
        delta("left", "MODIFIED", "the reviewed left marker"),
        delta("right", "MODIFIED", "the reviewed right marker"),
    ]);
    let member = accepted(call(&create, &session, "merge-predecessors", args));
    let plan_id = member["planId"].as_str().unwrap();
    let stored = repo.latest_project_plan_version(plan_id).unwrap().unwrap();
    assert_eq!(stored.material_commit.as_deref(), Some(base.as_str()));
    assert_eq!(member["initiative"]["basis"]["baseCommit"], base);
    for precursor in [&left, &right] {
        assert!(
            member["initiative"]["directPredecessors"]
                .as_array()
                .unwrap()
                .iter()
                .any(|predecessor| { predecessor["versionId"] == precursor["versionId"] }),
            "{member}"
        );
    }
    let archived = state
        .git
        .execute_sync(|git_session| {
            read_baseline(
                &BaselineInputs {
                    git: git_session,
                    source,
                    database: &fixture.database,
                    project,
                    resources: &state.resource_dir,
                    node: Some(node),
                },
                &draft.initiative_id,
                &[plan_id.to_owned()],
            )
        })
        .unwrap();
    for domain in ["left", "right"] {
        let capability = format!("{domain}/marker");
        let content = archived["specs"]
            .as_array()
            .unwrap()
            .iter()
            .find(|spec| spec["capability"] == capability)
            .unwrap()["content"]
            .as_str()
            .unwrap();
        assert!(
            content.contains(&format!("the reviewed {domain} marker")),
            "{content}"
        );
        assert!(!content.contains("the original marker"), "{content}");
    }
    assert_eq!(archived["baseCommit"], base);
    print_record(
        "exact_initiative_baselines",
        json!({
            "fixedBase":base,"advancedHead":advanced,"noPredecessor":failure,
            "missingOwner":missing_context,"left":left,"right":right,"member":member,"archived":archived,
        }),
    );
}
