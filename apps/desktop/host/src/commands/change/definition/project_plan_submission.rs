use super::*;
use sdable_core::error::ErrorInput;
use sdable_core::session::{
    AgentSession, DefinitionPlanRepository, DefinitionReviewBundle, ProjectPlanSubmission,
    ProjectPlanVersion, SessionId,
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Request {
    plan_id: Option<String>,
    review: DefinitionReviewBundle,
}

fn parse(arguments: serde_json::Value, edit: bool) -> Result<Request, ErrorInput> {
    let request: Request = serde_json::from_value(arguments)
        .map_err(|e| super::definition_validation::rejection(e.to_string()))?;
    if request.plan_id.is_some() != edit
        || request
            .plan_id
            .as_deref()
            .is_some_and(|plan| plan.trim().is_empty())
    {
        return Err(super::definition_validation::rejection(
            "Create accepts the complete review; edit also requires a nonempty planId",
        ));
    }
    Ok(request)
}

pub(crate) fn input_schema(edit: bool) -> serde_json::Value {
    let review = serde_json::json!({
        "type":"object","additionalProperties":false,
        "required":["version","locale","title","description","documents"],
        "properties":{
            "version":{"type":"integer","const":1},
            "locale":{"type":"string","enum":["zh-CN","en-US"]},
            "title":{"type":"string","minLength":1},
            "destinationRef":{"type":"string","minLength":1},
            "description":{"type":"string","minLength":1},
            "documents":definition_documents_schema()
        }
    });
    if edit {
        serde_json::json!({"type":"object","additionalProperties":false,"required":["planId","review"],
            "properties":{"planId":{"type":"string","minLength":1},"review":review}})
    } else {
        serde_json::json!({"type":"object","additionalProperties":false,"required":["review"],
            "properties":{"review":review}})
    }
}

fn receipt(version: ProjectPlanVersion) -> agents::ToolOutcome {
    agents::ToolOutcome::success(
        "Complete plan validated and registered; Human confirmation is separate",
        serde_json::json!({"planId":version.plan_id,"versionId":version.version_id,
            "fingerprint":version.fingerprint,"sequence":version.sequence}),
    )
}

pub(super) fn submit(
    app: &tauri::AppHandle,
    session: &AgentSession,
    turn: &sdable_core::session::TurnId,
    locale: sdable_core::session_context::OutputLocale,
    arguments: serde_json::Value,
    edit: bool,
) -> Result<agents::ToolOutcome, ErrorInput> {
    let request = parse(arguments, edit)?;
    let invocation = agents::current_tool_invocation().ok_or("Authenticated request missing")?;
    if invocation.session_id != session.id.as_str() {
        return Err("Request Session differs".into());
    }

    let state = app.state::<RegistryState>();
    let id = invocation.invocation_id.as_str();
    let validation_owner = format!("project-plan-submit:{id}");
    let owner = super::definition_confirmation::SaveOwner::acquire_owned(
        &state.execution_registry,
        &state.sessions,
        &session.project_id,
        &validation_owner,
    )?
    .ok_or("Project plan submission is already in progress")?;
    let database = state
        .sessions
        .store_path_continuation(&session.project_id, owner.permit()?)?;
    let repo = DefinitionPlanRepository::open(&database, &session.project_id)
        .map_err(ErrorInput::source)?;
    let target = request.plan_id.as_deref();
    if let Some(stored) = repo
        .replay_project_submission(id, target, &request.review)
        .map_err(ErrorInput::source)?
    {
        return Ok(receipt(stored));
    }
    if request.review.locale != locale.key() {
        return Err(super::definition_validation::rejection(
            "Definition candidate language differs from the configured output language",
        ));
    }
    if let Some(target) = target {
        repo.require_editable_project_plan(target)
            .map_err(ErrorInput::source)?;
        repo.require_create_intent_project_plan(target)
            .map_err(ErrorInput::source)?;
    }
    let _generation = super::plan_generation::observe_submission(&state, session)?;
    let material = if let Some(original) = repo
        .project_submission_basis(id, target, &request.review)
        .map_err(ErrorInput::source)?
    {
        original
    } else {
        super::project_definition::validate_project_review(&request.review)?;
        let source = registered_project_source(&state, &session.project_id)?;
        let observed = state.git.execute_sync(|git| {
            super::change_draft::resolve_change_ref(
                git,
                &source,
                request.review.destination_ref.clone(),
            )?;
            git.resolve_ref_or_unborn(&source, "HEAD")
                .map_err(ErrorInput::source)
        })?;
        repo.reserve_project_submission(id, target, &request.review, &observed)
            .map_err(ErrorInput::source)?
    };
    validate_material(
        &state,
        session,
        &validation_owner,
        id,
        &material,
        &request.review,
    )?;

    let cancellation = agents::current_tool_request();
    let version = repo
        .publish_project_submission(
            ProjectPlanSubmission {
                request_id: id,
                target,
                review: &request.review,
                material_commit: &material,
                source_ref: "HEAD",
                source_session: Some(session.id.as_str()),
                source_turn: Some(turn),
            },
            || {
                cancellation
                    .as_ref()
                    .map_or(Ok(()), |request| request.check())
            },
            |version, linked| {
                crate::control_plane::session_realtime::publish_project_plan_view(
                    &state,
                    &session.project_id,
                    &SessionId::from(linked.to_owned()),
                    &version.plan_id,
                    Some(version.sequence),
                );
            },
        )
        .map_err(ErrorInput::source)?;
    Ok(receipt(version))
}

pub(super) fn replay(
    controller: &agent_runtime::SessionController,
    session: &AgentSession,
    operation: &str,
    arguments: serde_json::Value,
) -> Result<Option<agents::ToolOutcome>, ErrorInput> {
    let edit = if operation == agents::SdableTool::EditDefinitionPlan.as_str() {
        true
    } else if operation == agents::SdableTool::CreateDefinitionPlan.as_str() {
        false
    } else {
        return Ok(None);
    };
    let Some(invocation) = agents::current_tool_invocation() else {
        return Ok(None);
    };
    if invocation.session_id != session.id.as_str() {
        return Err("Request Session differs".into());
    }
    let request = parse(arguments, edit)?;
    let database = controller.store_path(&session.project_id)?;
    DefinitionPlanRepository::open(&database, &session.project_id)
        .map_err(ErrorInput::source)?
        .replay_project_submission(
            &invocation.invocation_id,
            request.plan_id.as_deref(),
            &request.review,
        )
        .map(|record| record.map(receipt))
        .map_err(ErrorInput::source)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sdable_core::authority::Stage;
    use sdable_core::session::SessionStore;

    #[test]
    fn independent_plan_links_to_a_change_bound_source_session() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("project.sqlite");
        let project = sdable_core::ProjectId::from("project:bound-plan".to_owned());
        let mut store = SessionStore::default();
        let session = store
            .open_change_session(
                &project,
                "change:bound".to_owned().into(),
                vec![],
                Stage::Running,
                Some("attempt:bound".to_owned().into()),
                "codex".into(),
                "open:bound".into(),
            )
            .unwrap();
        SessionStore::create_project_database(&path, &project, &store).unwrap();
        let repo = DefinitionPlanRepository::open(&path, &project).unwrap();
        let review = crate::commands::definition_recovery::test_support::review();
        let version = repo
            .publish_project_submission(
                ProjectPlanSubmission {
                    request_id: "bound-plan:request",
                    target: None,
                    review: &review,
                    material_commit: "commit:bound",
                    source_ref: "refs/heads/main",
                    source_session: Some(session.id.as_str()),
                    source_turn: None,
                },
                || Ok(()),
                |_, _| {},
            )
            .unwrap();
        let linked = repo.linked_project_plans(session.id.as_str()).unwrap();
        assert_eq!(linked.len(), 1);
        assert_eq!(linked[0].version.plan_id, version.plan_id);
        assert_eq!(
            linked[0].version.material_commit.as_deref(),
            Some("commit:bound")
        );
        assert!(
            repo.linked_project_plans("other-session")
                .unwrap()
                .is_empty()
        );
    }
}

fn validate_material(
    state: &RegistryState,
    session: &AgentSession,
    plan_id: &str,
    request: &str,
    material: &str,
    review: &DefinitionReviewBundle,
) -> Result<(), ErrorInput> {
    let source = registered_project_source(state, &session.project_id)?;
    let node = selected_node_command(state)?;
    let database =
        super::definition_instructions::project_database_path(state, &session.project_id)?;
    let context = super::definition_materials::temporary::MaterialContext {
        on_started: None,
        project_id: &session.project_id,
        change_id: None,
        database_path: &database,
        owner: plan_id,
        request_id: request,
    };
    state.git.execute_sync(|git| {
        super::definition_materials::temporary::with_material(
            git,
            &source,
            &context,
            material,
            "HEAD",
            |_git, workspace, executor| {
                let validated = super::definition_materials::validate(
                    executor,
                    workspace,
                    &state.resource_dir,
                    node.as_deref(),
                    "definition-plan-review",
                    review.title.as_deref().unwrap_or("Project plan"),
                    review,
                )?;
                if super::trial_archive::has_material_delta(&review.documents) {
                    let capabilities = review
                        .documents
                        .specs
                        .iter()
                        .map(|spec| spec.capability.trim().to_owned())
                        .collect::<Vec<_>>();
                    super::trial_archive::archive_and_read_back(
                        executor,
                        workspace,
                        &state.resource_dir,
                        node.as_deref(),
                        "definition-plan-review",
                        &capabilities,
                        &review.documents.contexts,
                    )?;
                }
                Ok(validated)
            },
        )
        .map(|_| ())
    })
}
