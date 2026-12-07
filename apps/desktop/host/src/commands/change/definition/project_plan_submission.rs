use super::command_support::DocumentsWorkflow;
use super::*;
use sdable_core::error::ErrorInput;
use sdable_core::initiative_plan::{
    InitiativeMemberAdmission, InitiativeMemberBasis, InitiativePlanRepository,
};
use sdable_core::openspec::SchemaBinding;
use sdable_core::session::{
    AgentSession, DefinitionPlanRepository, DefinitionReviewBundle, ProjectPlanSubmission,
    ProjectPlanVersion, SessionId,
};

struct SubmissionInitiative {
    initiative_plan_id: String,
    depends_on: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Request {
    plan_id: Option<String>,
    review: DefinitionReviewBundle,
    initiative_plan_id: Option<String>,
    #[serde(default)]
    depends_on: Vec<String>,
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
    if request.review.schema_binding.is_some() {
        return Err(super::definition_validation::rejection_at(
            "review.schemaBinding",
            "schemaBinding is derived by the Host from the Project workflow and must not be supplied",
        ));
    }
    if request
        .initiative_plan_id
        .as_deref()
        .is_some_and(|initiative| initiative.trim().is_empty())
    {
        return Err(super::definition_validation::rejection_at(
            "initiativePlanId",
            "initiativePlanId requires a nonempty initiative draft identity",
        ));
    }
    if request.initiative_plan_id.is_none() && !request.depends_on.is_empty() {
        return Err(super::definition_validation::rejection_at(
            "dependsOn",
            "dependsOn requires the initiativePlanId it belongs to",
        ));
    }
    Ok(request)
}

pub(crate) fn input_schema(edit: bool, workflow: DocumentsWorkflow) -> serde_json::Value {
    let review = serde_json::json!({
        "type":"object","additionalProperties":false,
        "required":["version","locale","title","description","documents"],
        "properties":{
            "version":{"type":"integer","const":1},
            "locale":{"type":"string","enum":["zh-CN","en-US"]},
            "title":{"type":"string","minLength":1},
            "destinationRef":{"type":"string","minLength":1},
            "description":{"type":"string","minLength":1},
            "documents":definition_documents_schema(workflow)
        }
    });
    let mut properties = serde_json::Map::new();
    properties.insert("review".into(), review);
    let mut required = vec!["review"];
    if edit {
        properties.insert(
            "planId".into(),
            serde_json::json!({"type":"string","minLength":1}),
        );
        required.insert(0, "planId");
    }
    if matches!(workflow, DocumentsWorkflow::Sdable) {
        properties.insert(
            "initiativePlanId".into(),
            serde_json::json!({"type":"string","minLength":1}),
        );
        properties.insert(
            "dependsOn".into(),
            serde_json::json!({"type":"array","items":{"type":"string","minLength":1}}),
        );
    }
    serde_json::json!({
        "type":"object",
        "additionalProperties":false,
        "required":required,
        "properties":properties,
    })
}

fn initiative_workflow_allowed(workflow: DocumentsWorkflow, has_initiative: bool) -> bool {
    !has_initiative || matches!(workflow, DocumentsWorkflow::Sdable)
}

fn require_published_workflow(published: &str, current: &str) -> Result<(), ErrorInput> {
    if published == current {
        return Ok(());
    }
    let message = format!(
        "The Project workflow changed to {current} after these Plan tools were published as {published}. Read the current sdable_create_definition_plan and sdable_edit_definition_plan definitions and resubmit. An already admitted request replays its original receipt."
    );
    Err(agents::tool_rejection_data(
        message.clone(),
        serde_json::json!({
            "reason": "plan-workflow-refresh",
            "publishedSchema": published,
            "currentSchema": current,
            "issues": [{"path": "review", "message": message}]
        }),
    ))
}

fn require_plan_workflow(
    target: Option<&str>,
    stored: Option<&SchemaBinding>,
    current: &SchemaBinding,
) -> Result<(), ErrorInput> {
    if target.is_none() {
        return Ok(());
    }
    match stored {
        None => {
            let message = format!(
                "This Plan has no verifiable workflow identity. Read its original versions and create a new Plan under the current workflow {}.",
                current.schema
            );
            Err(agents::tool_rejection_data(
                message.clone(),
                serde_json::json!({
                    "reason": "plan-schema-unverifiable",
                    "planSchemaBinding": null,
                    "currentSchemaBinding": current,
                    "issues": [{"path": "planId", "message": message}]
                }),
            ))
        }
        Some(stored) if stored == current => Ok(()),
        Some(stored) => {
            let message = format!(
                "This Plan is bound to {}; the Project now uses {}. Switch the Project back to the matching workflow or create a new Plan under the current workflow. The Plan and the Project setting are unchanged.",
                stored.schema, current.schema
            );
            Err(agents::tool_rejection_data(
                message.clone(),
                serde_json::json!({
                    "reason": "plan-schema-mismatch",
                    "planSchemaBinding": stored,
                    "currentSchemaBinding": current,
                    "issues": [{"path": "planId", "message": message}]
                }),
            ))
        }
    }
}

fn receipt(
    version: ProjectPlanVersion,
    initiative: Option<&str>,
    database: &std::path::Path,
    project: &sdable_core::ProjectId,
) -> Result<agents::ToolOutcome, ErrorInput> {
    let mut data = serde_json::json!({"planId":version.plan_id,"versionId":version.version_id,
        "fingerprint":version.fingerprint,"sequence":version.sequence});
    if let Some(initiative) = initiative {
        let registration = InitiativePlanRepository::open(database, project)
            .and_then(|repository| {
                repository.member_registration(initiative, &version.plan_id, &version.version_id)
            })
            .map_err(ErrorInput::source)?;
        data["initiative"] = serde_json::to_value(registration).map_err(ErrorInput::from)?;
    }
    Ok(agents::ToolOutcome::success(
        "Complete plan validated and registered; Human confirmation is separate",
        data,
    ))
}

pub(super) fn submit(
    app: &tauri::AppHandle,
    session: &AgentSession,
    turn: &sdable_core::session::TurnId,
    locale: sdable_core::session_context::OutputLocale,
    arguments: serde_json::Value,
    edit: bool,
    published_schema: &str,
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
        return receipt(
            stored,
            request.initiative_plan_id.as_deref(),
            &database,
            &session.project_id,
        );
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
    let source = registered_project_source(&state, &session.project_id)?;
    let current_schema = sdable_core::openspec::governance_selection(&source)
        .map_err(ErrorInput::source)?
        .schema;
    require_published_workflow(published_schema, &current_schema)?;
    let workflow = DocumentsWorkflow::from_schema(&current_schema);
    let initiative = request
        .initiative_plan_id
        .as_deref()
        .map(|initiative_plan_id| SubmissionInitiative {
            initiative_plan_id: initiative_plan_id.to_owned(),
            depends_on: request.depends_on.clone(),
        });
    if let Some(item) = &initiative {
        let repository = InitiativePlanRepository::open(&database, &session.project_id)
            .map_err(ErrorInput::source)?;
        let draft = repository
            .read_draft(&item.initiative_plan_id, None)
            .map_err(ErrorInput::source)?;
        let (destination, _) = state.git.execute_sync(|git| {
            super::change_draft::resolve_change_ref(
                git,
                &source,
                request.review.destination_ref.clone(),
            )
        })?;
        if destination != draft.destination_ref {
            let message = format!(
                "This initiative draft targets {}; the member submission targets {destination}. Use the draft's destination branch or declare the member in a draft for that branch.",
                draft.destination_ref
            );
            return Err(agents::tool_rejection_data(
                message.clone(),
                serde_json::json!({
                    "reason": "initiative-target-branch-mismatch",
                    "initiativeId": item.initiative_plan_id,
                    "draftDestinationRef": draft.destination_ref,
                    "submissionDestinationRef": destination,
                    "issues": [{"path": "review.destinationRef", "message": message}],
                }),
            ));
        }
    }
    if !initiative_workflow_allowed(workflow, initiative.is_some()) {
        return Err(agents::tool_rejection_data(
            "Initiative member submissions require the Sdable workflow",
            serde_json::json!({
                "reason": "initiative-workflow-unsupported",
                "schema": current_schema,
                "issues": [{
                    "path": "initiativePlanId",
                    "message": "Only the Sdable workflow keeps initiative drafts",
                }],
            }),
        ));
    }
    let stored_binding = match target {
        Some(target) => repo
            .latest_project_plan_version(target)
            .map_err(ErrorInput::source)?
            .and_then(|version| version.schema_binding),
        None => None,
    };
    let _generation = super::plan_generation::observe_submission(&state, session)?;
    let material = if let Some(original) = repo
        .project_submission_basis(id, target, &request.review)
        .map_err(ErrorInput::source)?
    {
        original
    } else {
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
    let (review, member_basis) = validate_material(
        &state,
        session,
        &validation_owner,
        id,
        &material,
        &request.review,
        target,
        stored_binding.as_ref(),
        &current_schema,
        initiative.as_ref(),
    )?;
    let admission = match (initiative.as_ref(), member_basis.as_ref()) {
        (Some(item), Some(basis)) => Some(InitiativeMemberAdmission {
            initiative_plan_id: &item.initiative_plan_id,
            direct_predecessors: &item.depends_on,
            basis,
        }),
        _ => None,
    };

    let cancellation = agents::current_tool_request();
    let version = repo
        .publish_project_submission_with_initiative(
            ProjectPlanSubmission {
                request_id: id,
                target,
                review: &review,
                material_commit: &material,
                source_ref: "HEAD",
                source_session: Some(session.id.as_str()),
                source_turn: Some(turn),
            },
            admission,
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
    receipt(
        version,
        request.initiative_plan_id.as_deref(),
        &database,
        &session.project_id,
    )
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
        .map_err(ErrorInput::source)?
        .map(|version| {
            receipt(
                version,
                request.initiative_plan_id.as_deref(),
                &database,
                &session.project_id,
            )
        })
        .transpose()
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

    fn binding(schema: &str, digest: &str) -> SchemaBinding {
        SchemaBinding {
            schema: schema.into(),
            identity: sdable_core::openspec::GovernanceAssetIdentity {
                source: "package".into(),
                version: 1,
                digest: digest.into(),
                model: None,
            },
        }
    }

    #[test]
    fn workflow_tools_offer_contexts_only_for_the_sdable_workflow() {
        for edit in [false, true] {
            let official = input_schema(edit, DocumentsWorkflow::Official);
            assert!(official.to_string().contains("\"documents\""));
            assert!(!official.to_string().contains("\"contexts\""));
            let sdable = input_schema(edit, DocumentsWorkflow::Sdable);
            assert!(sdable.to_string().contains("\"contexts\""));
            let external = input_schema(edit, DocumentsWorkflow::External);
            assert!(external.to_string().contains("\"files\""));
            assert!(!external.to_string().contains("\"proposal\""));
        }
        let sdable =
            super::super::project_definition::create_plan_description(DocumentsWorkflow::Sdable);
        assert!(sdable.contains("initiative-plan"));
        assert!(sdable.contains("complete context.yaml text"));
        let official =
            super::super::project_definition::create_plan_description(DocumentsWorkflow::Official);
        assert!(!official.contains("initiative-plan"));
        assert!(official.contains("documents.contexts is not accepted"));
        let external =
            super::super::project_definition::create_plan_description(DocumentsWorkflow::External);
        assert!(external.contains("documents.files"));
    }

    #[test]
    fn edit_requires_a_verifiable_matching_workflow_identity() {
        let current = binding("sdable-schema-v1", "sha256:sdable");
        let legacy = require_plan_workflow(Some("plan:a"), None, &current).unwrap_err();
        assert!(
            legacy
                .as_error()
                .to_string()
                .contains("no verifiable workflow")
        );
        let other = binding("spec-driven", "sha256:official");
        let mismatch = require_plan_workflow(Some("plan:a"), Some(&other), &current).unwrap_err();
        let rejection = mismatch.as_error().to_string();
        assert!(rejection.contains("spec-driven"));
        assert!(rejection.contains("sdable-schema-v1"));
        require_plan_workflow(Some("plan:a"), Some(&current), &current).unwrap();
        require_plan_workflow(None, None, &current).unwrap();
    }

    #[test]
    fn same_shaped_external_workflows_reject_a_plan_bound_to_the_other() {
        let first = binding("workflow-a", "sha256:a");
        let second = binding("workflow-b", "sha256:b");
        require_plan_workflow(Some("plan:a"), Some(&first), &first).unwrap();
        let mismatch = require_plan_workflow(Some("plan:a"), Some(&first), &second).unwrap_err();
        let rejection = mismatch.as_error().to_string();
        assert!(rejection.contains("workflow-a"));
        assert!(rejection.contains("workflow-b"));
    }

    #[test]
    fn unadmitted_writes_from_old_tool_definitions_require_a_refresh() {
        require_published_workflow("sdable-schema-v1", "sdable-schema-v1").unwrap();
        let stale = require_published_workflow("sdable-schema-v1", "spec-driven").unwrap_err();
        let rejection = stale.as_error().to_string();
        assert!(rejection.contains("spec-driven"));
        assert!(rejection.contains("published"));
    }

    fn review_value() -> serde_json::Value {
        serde_json::json!({
            "version": 1,
            "locale": "en-US",
            "title": "Plan",
            "description": "Plan intent",
            "documents": {"proposal": "P", "design": "D", "tasks": "T", "specs": []}
        })
    }

    #[test]
    fn initiative_member_fields_are_paired_and_sdable_only() {
        let base = serde_json::json!({"review": review_value()});
        assert!(parse(base.clone(), false).is_ok());
        let mut predecessors = base.clone();
        predecessors["dependsOn"] = serde_json::json!(["plan:a"]);
        let rejection = parse(predecessors, false).unwrap_err();
        assert!(
            format!("{rejection:?}").contains("requires the initiativePlanId"),
            "{rejection:?}"
        );
        let mut both = base.clone();
        both["initiativePlanId"] = serde_json::json!("initiative:a");
        both["dependsOn"] = serde_json::json!(["plan:a"]);
        let request = parse(both, false).unwrap();
        assert_eq!(request.initiative_plan_id.as_deref(), Some("initiative:a"));
        assert_eq!(request.depends_on, vec!["plan:a"]);
        let mut blank = base;
        blank["initiativePlanId"] = serde_json::json!(" ");
        assert!(parse(blank, false).is_err());

        let sdable = input_schema(false, DocumentsWorkflow::Sdable);
        assert!(sdable["properties"]["initiativePlanId"].is_object());
        assert!(sdable["properties"]["dependsOn"].is_object());
        assert!(
            input_schema(false, DocumentsWorkflow::Official)["properties"]
                .get("initiativePlanId")
                .is_none()
        );
        assert!(
            input_schema(false, DocumentsWorkflow::External)["properties"]
                .get("initiativePlanId")
                .is_none()
        );
    }

    #[test]
    fn initiative_member_submission_is_limited_to_the_sdable_workflow() {
        assert!(initiative_workflow_allowed(DocumentsWorkflow::Sdable, true));
        assert!(initiative_workflow_allowed(
            DocumentsWorkflow::Official,
            false
        ));
        assert!(initiative_workflow_allowed(
            DocumentsWorkflow::External,
            false
        ));
        assert!(!initiative_workflow_allowed(
            DocumentsWorkflow::Official,
            true
        ));
        assert!(!initiative_workflow_allowed(
            DocumentsWorkflow::External,
            true
        ));
    }
}

#[allow(clippy::too_many_arguments)]
fn validate_material(
    state: &RegistryState,
    session: &AgentSession,
    plan_id: &str,
    request: &str,
    material: &str,
    review: &DefinitionReviewBundle,
    target: Option<&str>,
    stored_binding: Option<&SchemaBinding>,
    selected_schema: &str,
    initiative: Option<&SubmissionInitiative>,
) -> Result<(DefinitionReviewBundle, Option<InitiativeMemberBasis>), ErrorInput> {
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
            |git, workspace, executor| {
                let historical_schema = (target.is_some() && stored_binding.is_none())
                    .then(|| sdable_core::openspec::governance_selection(workspace))
                    .transpose()
                    .map_err(ErrorInput::source)?
                    .map(|selection| selection.schema);
                let resolution = sdable_core::openspec::select_project_schema(
                    executor,
                    workspace,
                    &state.resource_dir,
                    node.as_deref(),
                    selected_schema,
                )
                .map_err(ErrorInput::source)?;
                let binding = SchemaBinding::from_resolution(&resolution);
                let stored_binding = match (stored_binding, historical_schema) {
                    (Some(stored), _) => Some(stored.clone()),
                    (None, Some(schema)) => {
                        let historical = sdable_core::openspec::resolve_schema(
                            executor,
                            workspace,
                            &state.resource_dir,
                            node.as_deref(),
                            &schema,
                        )
                        .map_err(|error| {
                            let message = format!(
                                "This Plan has no verifiable workflow identity; its material cannot resolve {schema}: {error}"
                            );
                            agents::tool_rejection_data(
                                message.clone(),
                                serde_json::json!({
                                    "reason": "plan-schema-unverifiable",
                                    "planSchemaBinding": null,
                                    "currentSchemaBinding": &binding,
                                    "issues": [{"path": "planId", "message": message}]
                                }),
                            )
                        })?;
                        Some(SchemaBinding::from_resolution(&historical))
                    }
                    (None, None) => None,
                };
                require_plan_workflow(target, stored_binding.as_ref(), &binding)?;
                let member_basis = match initiative {
                    Some(item) => Some(super::predecessor_sync::compose_member_baseline(
                        &super::predecessor_sync::BaselineInputs {
                            git,
                            source: &source,
                            database: &database,
                            project: &session.project_id,
                            resources: &state.resource_dir,
                            node: node.as_deref(),
                        },
                        &item.initiative_plan_id,
                        &item.depends_on,
                        workspace,
                        executor,
                    )?),
                    None => None,
                };
                let mut bound_review = review.clone();
                bound_review.schema_binding = Some(binding);
                super::project_definition::validate_project_review(&bound_review)?;
                let _validated = super::definition_materials::validate(
                    executor,
                    workspace,
                    &state.resource_dir,
                    node.as_deref(),
                    "definition-plan-review",
                    bound_review.title.as_deref().unwrap_or("Project plan"),
                    &bound_review,
                )?;
                if super::trial_archive::has_material_delta(&bound_review.documents) {
                    let capabilities =
                        super::trial_archive::spec_capabilities(&bound_review.documents);
                    super::trial_archive::archive_and_read_back(
                        executor,
                        workspace,
                        &state.resource_dir,
                        node.as_deref(),
                        "definition-plan-review",
                        &capabilities,
                        &bound_review.documents.contexts,
                    )?;
                }
                Ok((bound_review, member_basis))
            },
        )
    })
}
