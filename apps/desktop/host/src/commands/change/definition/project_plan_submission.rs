use super::command_support::{DocumentsWorkflow, definition_input};
use super::*;
use sdable_core::error::ErrorInput;
use sdable_core::initiative_plan::{
    InitiativeMemberAdmission, InitiativeMemberBasis, InitiativePlanAncestors,
    InitiativePlanRepository,
};
use sdable_core::openspec::{
    GovernanceResolution, OpenSpecSchema, PlanMaterialContract, SchemaBinding,
};
use sdable_core::session::{
    AgentSession, DefinitionPlanRepository, DefinitionReviewBundle, ProjectPlanInitiativeRequest,
    ProjectPlanReplayInput, ProjectPlanSubmission, ProjectPlanVersion, SessionId,
};
use sha2::{Digest, Sha256};
use std::path::Path;

#[path = "project_plan_submission/history.rs"]
mod history;
#[path = "project_plan_submission/input.rs"]
mod input;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Request {
    plan_id: Option<String>,
    review: DefinitionReviewBundle,
    initiative_plan_id: Option<String>,
    #[serde(default)]
    depends_on: Vec<String>,
}

impl Request {
    fn initiative(&self) -> Option<ProjectPlanInitiativeRequest<'_>> {
        self.initiative_plan_id
            .as_deref()
            .map(|id| (id, self.depends_on.as_slice()))
    }
}

fn parse(arguments: &serde_json::Value, edit: bool) -> Result<Request, ErrorInput> {
    let request = Request::deserialize(arguments)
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

pub(crate) fn input_schema(edit: bool, contract: &PlanMaterialContract) -> serde_json::Value {
    let workflow = DocumentsWorkflow::from_contract(contract);
    let mut schema = schema_for_workflow(edit, workflow);
    schema["properties"]["review"]["properties"]["documents"] =
        super::command_support::definition_documents_schema_for_contract(contract);
    schema
}

fn schema_for_workflow(edit: bool, workflow: DocumentsWorkflow) -> serde_json::Value {
    let documents = definition_documents_schema(workflow);
    let review = serde_json::json!({
        "type":"object","additionalProperties":false,
        "required":["version","locale","title","description","documents"],
        "properties":{
            "version":{"type":"integer","const":1},
            "locale":{"type":"string","enum":["zh-CN","en-US"]},
            "title":{"type":"string","minLength":1},
            "destinationRef":{"type":"string","minLength":1},
            "description":{"type":"string","minLength":1},
            "documents":documents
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

fn require_published_workflow(
    published: &SchemaBinding,
    current: &SchemaBinding,
) -> Result<(), ErrorInput> {
    if published == current {
        return Ok(());
    }
    Err(workflow_refresh(published, &current.schema, Some(current)))
}

fn workflow_refresh(
    published: &SchemaBinding,
    current_schema: &str,
    current: Option<&SchemaBinding>,
) -> ErrorInput {
    let message = format!(
        "The Project workflow revision changed after these Plan tools were published ({} → {current_schema}). Read the current sdable_create_definition_plan and sdable_edit_definition_plan definitions and resubmit. An already admitted request replays its original receipt.",
        published.schema,
    );
    agents::tool_rejection_data(
        message.clone(),
        serde_json::json!({
            "reason": "plan-workflow-refresh",
            "publishedSchema": published.schema,
            "currentSchema": current_schema,
            "publishedSchemaBinding": published,
            "currentSchemaBinding": current,
            "issues": [{"path": "review", "message": message}]
        }),
    )
}

fn current_workflow(
    state: &RegistryState,
    source: &std::path::Path,
    node: Option<&std::path::Path>,
) -> Result<GovernanceResolution, ErrorInput> {
    sdable_core::openspec::resolve_project_schema(
        crate::control_plane::process::command_executor().as_ref(),
        source,
        &state.resource_dir,
        node,
    )
    .map_err(ErrorInput::source)
}

fn require_plan_workflow(
    stored: &SchemaBinding,
    current: &SchemaBinding,
) -> Result<(), ErrorInput> {
    if stored == current {
        return Ok(());
    }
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
    published: &OpenSpecSchema,
) -> Result<agents::ToolOutcome, ErrorInput> {
    let target = arguments
        .get("planId")
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned);
    let target = target.as_deref().filter(|plan| !plan.trim().is_empty());
    let digest = raw_request_digest(edit, &arguments)?;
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
    if let Some(stored) = replay_request(&repo, id, edit, &arguments, &digest)? {
        return receipt(
            stored.version,
            stored.initiative_plan_id.as_deref(),
            &database,
            &session.project_id,
        );
    }
    if let Some(target) = target.filter(|_| edit) {
        repo.require_editable_project_plan(target)
            .map_err(ErrorInput::source)?;
        repo.require_create_intent_project_plan(target)
            .map_err(ErrorInput::source)?;
    }
    let source = registered_project_source(&state, &session.project_id)?;
    let node = selected_node_command(&state)?;
    let current = current_workflow(&state, &source, node.as_deref())?;
    let binding = published.binding();
    require_published_workflow(binding, current.workflow().binding())?;
    let material_context = super::definition_materials::temporary::MaterialContext {
        on_started: None,
        project_id: &session.project_id,
        change_id: None,
        database_path: &database,
        owner: &validation_owner,
        request_id: id,
    };
    if let Some(target) = target.filter(|_| edit) {
        let version = repo
            .latest_project_plan_version(target)
            .map_err(ErrorInput::source)?
            .ok_or_else(|| {
                super::definition_validation::rejection_at(
                    "planId",
                    "This Plan has no registered version to edit",
                )
            })?;
        let stored = match version.schema_binding.as_ref() {
            Some(binding) => binding.clone(),
            None => history::recover_binding(
                &state,
                &source,
                node.as_deref(),
                &material_context,
                &version,
                binding,
            )?,
        };
        require_plan_workflow(&stored, binding)?;
    }
    let workflow = DocumentsWorkflow::from_contract(published.materials());
    let has_initiative = arguments["initiativePlanId"]
        .as_str()
        .is_some_and(|id| !id.trim().is_empty());
    if !initiative_workflow_allowed(workflow, has_initiative) {
        return Err(agents::tool_rejection_data(
            "Initiative member submissions require the Sdable workflow",
            serde_json::json!({
                "reason": "initiative-workflow-unsupported",
                "schema": current.schema(),
                "issues": [{
                    "path": "initiativePlanId",
                    "message": "Only the Sdable workflow keeps initiative drafts",
                }],
            }),
        ));
    }
    definition_input::validate_shape(&arguments, &schema_for_workflow(edit, workflow), "")?;
    let request = parse(&arguments, edit)?;
    definition_input::validate_document_paths(&request.review.documents, "review.documents")?;
    sdable_core::session::validate_definition_review(&request.review)
        .map_err(super::definition_validation::rejection)?;
    let target = request.plan_id.as_deref();
    if request.review.locale != locale.key() {
        return Err(super::definition_validation::rejection(
            "Definition candidate language differs from the configured output language",
        ));
    }
    let ancestors = request
        .initiative()
        .map(|(initiative, predecessors)| {
            InitiativePlanRepository::open(&database, &session.project_id)
                .and_then(|repository| repository.read_predecessors(initiative, predecessors))
                .map_err(ErrorInput::source)
        })
        .transpose()?;
    let _generation = super::plan_generation::observe_submission(&state, session)?;
    let reserved = repo
        .project_submission_basis(
            id,
            target,
            &request.review,
            request.initiative(),
            Some(&digest),
        )
        .map_err(ErrorInput::source)?;
    let (observed, source_ref) = if let Some(ancestors) = &ancestors {
        let destination = state.git.execute_sync(|git| {
            super::change_draft::resolve_change_ref(
                git,
                &source,
                request.review.destination_ref.clone(),
            )
            .map(|(destination, _)| destination)
        })?;
        if destination != ancestors.destination_ref {
            let message = format!(
                "This initiative draft targets {}; the member submission targets {destination}. Use the draft's destination branch or declare the member in a draft for that branch.",
                ancestors.destination_ref
            );
            return Err(agents::tool_rejection_data(
                message.clone(),
                serde_json::json!({
                    "reason": "initiative-target-branch-mismatch",
                    "initiativeId": ancestors.initiative_id,
                    "draftDestinationRef": ancestors.destination_ref,
                    "submissionDestinationRef": destination,
                    "issues": [{"path": "review.destinationRef", "message": message}],
                }),
            ));
        }
        if reserved
            .as_ref()
            .is_some_and(|commit| commit != &ancestors.base_commit)
        {
            return Err(agents::tool_rejection_data(
                "The reserved Plan material differs from this initiative's fixed base. Submit a new request.",
                serde_json::json!({"reason":"initiative-basis-mismatch"}),
            ));
        }
        (ancestors.base_commit.clone(), destination)
    } else {
        let observed = if let Some(commit) = &reserved {
            commit.clone()
        } else {
            state.git.execute_sync(|git| {
                super::change_draft::resolve_change_ref(
                    git,
                    &source,
                    request.review.destination_ref.clone(),
                )?;
                git.resolve_ref_or_unborn(&source, "HEAD")
                    .map_err(ErrorInput::source)
            })?
        };
        (observed, "HEAD".to_owned())
    };
    let material = match reserved {
        Some(commit) => commit,
        None => repo
            .reserve_project_submission(
                id,
                target,
                &request.review,
                request.initiative(),
                Some(&digest),
                &observed,
            )
            .map_err(ErrorInput::source)?,
    };
    let (review, member_basis) = validate_material(
        &state,
        &source,
        node.as_deref(),
        &material_context,
        &material,
        &request.review,
        published,
        ancestors,
        &source_ref,
    )?;
    let admission = member_basis
        .as_ref()
        .map(|basis| InitiativeMemberAdmission {
            initiative_plan_id: &basis.initiative_id,
            direct_predecessors: &basis.direct_predecessors,
            basis,
        });

    let cancellation = agents::current_tool_request();
    let version = repo
        .publish_project_submission_with_initiative(
            ProjectPlanSubmission {
                request_id: id,
                target,
                review: &review,
                material_commit: &material,
                source_ref: &source_ref,
                source_session: Some(session.id.as_str()),
                source_turn: Some(turn),
            },
            admission,
            Some(&digest),
            || {
                let selection = sdable_core::openspec::governance_selection(&source)
                    .map_err(ErrorInput::source)?;
                if selection.schema != binding.schema {
                    return Err(workflow_refresh(binding, &selection.schema, None));
                }
                let observed = current.reread_binding().map_err(ErrorInput::source)?;
                require_published_workflow(binding, &observed)?;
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
    if let Some(draft) = request.initiative_plan_id.as_deref() {
        crate::commands::initiative_plan::publish_review(&state, &session.project_id, draft);
    }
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
    let digest = raw_request_digest(edit, &arguments)?;
    let database = controller.store_path(&session.project_id)?;
    let repo = DefinitionPlanRepository::open(&database, &session.project_id)
        .map_err(ErrorInput::source)?;
    replay_request(&repo, &invocation.invocation_id, edit, &arguments, &digest)?
        .map(|stored| {
            receipt(
                stored.version,
                stored.initiative_plan_id.as_deref(),
                &database,
                &session.project_id,
            )
        })
        .transpose()
}

fn raw_request_digest(edit: bool, arguments: &serde_json::Value) -> Result<String, ErrorInput> {
    let mut canonical = arguments.clone();
    canonical.sort_all_objects();
    let raw = serde_json::to_vec(&(edit, canonical)).map_err(ErrorInput::source)?;
    Ok(format!("{:x}", Sha256::digest(raw)))
}

fn replay_request(
    repo: &DefinitionPlanRepository,
    id: &str,
    edit: bool,
    arguments: &serde_json::Value,
    digest: &str,
) -> Result<Option<sdable_core::session::ProjectPlanReceipt>, ErrorInput> {
    repo.replay_project_tool_submission(
        id,
        digest,
        |version| {
            let mut schema = schema_for_workflow(edit, input::replay_workflow(version));
            if version.review.legacy_scope.is_some() {
                let review = &mut schema["properties"]["review"];
                review["properties"]["delivery"] = input::legacy_scope_schema();
                review["required"] = serde_json::json!(["version","locale","title","description"]);
            }
            definition_input::validate_shape(arguments, &schema, "")
            .map_err(replay_conflict)
        },
        || {
            let request = parse(arguments, edit).map_err(replay_conflict)?;
            if request.review.schema_binding.is_some() {
                return Err(replay_conflict(super::definition_validation::rejection_at(
                    "review.schemaBinding",
                    "schemaBinding is derived by the Host from the Project workflow and must not be supplied",
                )));
            }
            Ok(ProjectPlanReplayInput {
                target: request.plan_id,
                review: request.review,
                initiative: request.initiative_plan_id.map(|id| (id, request.depends_on)),
            })
        },
    )
}

fn replay_conflict(error: ErrorInput) -> ErrorInput {
    let mut data = error
        .operation_rejection()
        .and_then(|source| source.data.clone())
        .unwrap_or_else(|| serde_json::json!({}));
    data["reason"] = serde_json::json!("plan-request-mismatch");
    let mut rejection = sdable_core::error::OperationRejection::from_input(error);
    rejection.data = Some(data);
    ErrorInput::source(rejection)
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
    fn published_tools_only_accept_references_inside_workflow_documents() {
        for (workflow, mut docs) in [
            (DocumentsWorkflow::Sdable, serde_json::json!({
                "proposal":"List", "design":"Cards", "tasks":"Build", "specs":[]
            })),
            (DocumentsWorkflow::External, serde_json::json!({
                "files":[{"path":"review.md","content":"List"}]
            })),
        ] {
            let schema = schema_for_workflow(false, workflow);
            docs["references"] = serde_json::json!([{
                "original":{"version":"v21","manifest":"digest"}, "requirements":["Layout"]
            }]);
            let mut args = serde_json::json!({"review":{
                "title":"List", "description":"Show layout", "version":1, "locale":"en-US", "documents":docs
            }});
            definition_input::validate_shape(&args, &schema, "").unwrap();
            args["review"]["delivery"] = serde_json::json!({"plan":"Parallel plan"});
            assert!(definition_input::validate_shape(&args, &schema, "").is_err());
            args["review"].as_object_mut().unwrap().remove("documents");
            assert!(definition_input::validate_shape(&args, &schema, "").is_err());
        }
    }

    #[test]
    fn workflow_tools_offer_contexts_only_for_the_sdable_workflow() {
        for edit in [false, true] {
            let official = input_schema(edit, &PlanMaterialContract::Official);
            assert!(official.to_string().contains("\"documents\""));
            assert!(!official.to_string().contains("\"contexts\""));
            let sdable = input_schema(edit, &PlanMaterialContract::Sdable);
            assert!(sdable.to_string().contains("\"contexts\""));
            let external = input_schema(edit, &PlanMaterialContract::External(Vec::new()));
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
    fn edit_requires_a_matching_workflow_identity() {
        let current = binding("sdable-schema-v1", "sha256:sdable");
        let other = binding("spec-driven", "sha256:official");
        let mismatch = require_plan_workflow(&other, &current).unwrap_err();
        let rejection = mismatch.as_error().to_string();
        assert!(rejection.contains("spec-driven"));
        assert!(rejection.contains("sdable-schema-v1"));
        require_plan_workflow(&current, &current).unwrap();
    }

    #[test]
    fn same_shaped_external_workflows_reject_a_plan_bound_to_the_other() {
        let first = binding("workflow-a", "sha256:a");
        let second = binding("workflow-b", "sha256:b");
        require_plan_workflow(&first, &first).unwrap();
        let mismatch = require_plan_workflow(&first, &second).unwrap_err();
        let rejection = mismatch.as_error().to_string();
        assert!(rejection.contains("workflow-a"));
        assert!(rejection.contains("workflow-b"));
    }

    #[test]
    fn unadmitted_writes_from_old_tool_definitions_require_a_refresh() {
        let first = binding("workflow-a", "sha256:a");
        let changed = binding("workflow-a", "sha256:b");
        require_published_workflow(&first, &first).unwrap();
        let stale = require_published_workflow(&first, &changed).unwrap_err();
        let rejection = stale.as_error().to_string();
        assert!(rejection.contains("workflow-a"));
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
        assert!(parse(&base, false).is_ok());
        let mut predecessors = base.clone();
        predecessors["dependsOn"] = serde_json::json!(["plan:a"]);
        let rejection = parse(&predecessors, false).unwrap_err();
        assert!(
            format!("{rejection:?}").contains("requires the initiativePlanId"),
            "{rejection:?}"
        );
        let mut both = base.clone();
        both["initiativePlanId"] = serde_json::json!("initiative:a");
        both["dependsOn"] = serde_json::json!(["plan:a"]);
        let request = parse(&both, false).unwrap();
        assert_eq!(request.initiative_plan_id.as_deref(), Some("initiative:a"));
        assert_eq!(request.depends_on, vec!["plan:a"]);
        let mut blank = base;
        blank["initiativePlanId"] = serde_json::json!(" ");
        assert!(parse(&blank, false).is_err());

        let sdable = input_schema(false, &PlanMaterialContract::Sdable);
        assert!(sdable["properties"]["initiativePlanId"].is_object());
        assert!(sdable["properties"]["dependsOn"].is_object());
        assert!(
            input_schema(false, &PlanMaterialContract::Official)["properties"]
                .get("initiativePlanId")
                .is_none()
        );
        assert!(
            input_schema(false, &PlanMaterialContract::External(Vec::new()))["properties"]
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
    source: &Path,
    node: Option<&Path>,
    context: &super::definition_materials::temporary::MaterialContext<'_>,
    material: &str,
    review: &DefinitionReviewBundle,
    published: &OpenSpecSchema,
    ancestors: Option<InitiativePlanAncestors>,
    source_ref: &str,
) -> Result<(DefinitionReviewBundle, Option<InitiativeMemberBasis>), ErrorInput> {
    state.git.execute_sync(|git| {
        super::definition_materials::temporary::with_material(
            git,
            source,
            context,
            material,
            source_ref,
            |git, workspace, executor| {
                super::definition_materials::check_inputs(workspace)?;
                let binding = published.binding();
                let resolution = sdable_core::openspec::select_project_schema(
                    executor,
                    workspace,
                    &state.resource_dir,
                    node,
                    &binding.schema,
                )
                .map_err(ErrorInput::source)?;
                require_published_workflow(binding, resolution.workflow().binding())?;
                let member_basis = match ancestors {
                    Some(item) => Some(super::predecessor_sync::compose_member_baseline(
                        &super::predecessor_sync::BaselineInputs {
                            git,
                            source,
                            database: context.database_path,
                            project: context.project_id,
                            resources: &state.resource_dir,
                            node,
                        },
                        item,
                        workspace,
                        executor,
                    )?),
                    None => None,
                };
                let mut bound_review = review.clone();
                bound_review.schema_binding = Some(binding.clone());
                super::project_definition::require_project_review_title(&bound_review)?;
                let validated = super::definition_materials::validate_under_workflow(
                    executor,
                    workspace,
                    &state.resource_dir,
                    node,
                    "definition-plan-review",
                    bound_review.title.as_deref().unwrap_or("Project plan"),
                    &bound_review,
                    &super::definition_materials::DirectSteps,
                    None,
                    published,
                )?;
                bound_review
                    .documents
                    .validate_references(validated.requirements.iter().map(|r| r.content.as_str()))
                    .map_err(ErrorInput::source)?;
                if super::trial_archive::has_material_delta(&bound_review.documents) {
                    let capabilities =
                        super::trial_archive::spec_capabilities(&bound_review.documents);
                    super::trial_archive::archive_and_read_back(
                        executor,
                        workspace,
                        &state.resource_dir,
                        node,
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
