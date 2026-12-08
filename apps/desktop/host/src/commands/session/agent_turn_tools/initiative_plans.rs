use super::*;
use sdable_core::initiative_plan::{
    InitiativeMemberInput, InitiativeMemberRequest, InitiativePlanTarget, InitiativePlanUpdate,
};
use sdable_core::session::TurnId;

const CREATE_DESCRIPTION: &str = "Declare one initiative draft before its member Plans are registered. Send the goal title, description, target and the destination branch; the Host fixes the base commit and returns initiativePlanId plus the current draft version. target uses {\"kind\":\"create\"} for a new initiative, or {\"kind\":\"revise\",\"initiativeId\":\"...\"} to revise a confirmed initiative. Declaration does not submit anything for review. Register members with sdable_create_definition_plan, link existing Plans or Changes with sdable_link_initiative_plan_member, then call sdable_submit_initiative_plan. Repeating the same invocation returns the original draft.";
const LINK_DESCRIPTION: &str = "Append or replace one existing member of an initiative draft. Send initiativePlanId, one typed member reference, and dependsOn (member keys already in this candidate). A Plan member requires the exact registered planId and versionId; a Change member requires changeId. The Host applies the same initiative admission used by member submission: the draft must be active, references must exist in this Project, and the graph must stay acyclic. A dependency must name a member already present in the candidate. The call creates one new draft version and returns it; it does not submit or confirm the group.";
const SUBMIT_DESCRIPTION: &str = "Submit one initiative candidate version for Human review. Send initiativePlanId and the exact versionId the Agent observed. The Host runs the same whole-graph composition check used by group confirmation; only a passed result records the reviewable proposal and returns its exact version, check and member bases. A conflict keeps the draft unchanged and returns the failing stage, member, Requirement or predecessors so the Agent can repair the member Plan (sdable_edit_definition_plan) or the links, then submit again. Submission is not Human confirmation and creates no Changes.";

#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CreateRequest {
    title: String,
    description: String,
    target: InitiativePlanTarget,
    #[serde(default)]
    destination_ref: Option<String>,
}

#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct LinkRequest {
    initiative_plan_id: String,
    member: InitiativeMemberInput,
    #[serde(default)]
    depends_on: Vec<String>,
}

#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SubmitRequest {
    initiative_plan_id: String,
    version_id: String,
}

fn require_sdable(state: &RegistryState, project: &ProjectId) -> Result<(), ErrorInput> {
    let source = registered_project_source(state, project)?;
    let schema = sdable_core::openspec::governance_selection(&source)
        .map_err(ErrorInput::source)?
        .schema;
    if schema == sdable_core::openspec::SDABLE_SCHEMA_NAME {
        return Ok(());
    }
    Err(agents::tool_rejection_data(
        "Initiative drafts require the Sdable workflow",
        serde_json::json!({
            "reason": "initiative-workflow-unsupported",
            "schema": schema,
            "issues": [{
                "path": "initiativePlanId",
                "message": "Only the Sdable workflow keeps initiative drafts",
            }],
        }),
    ))
}

fn invocation_id(session: &sdable_core::session::AgentSession) -> Result<String, ErrorInput> {
    let invocation = agents::current_tool_invocation().ok_or("Authenticated request missing")?;
    if invocation.session_id != session.id.as_str() {
        return Err("Request Session differs".into());
    }
    Ok(invocation.invocation_id)
}

fn member_request(
    member: &sdable_core::initiative_plan::InitiativePlanMember,
) -> InitiativeMemberRequest {
    use sdable_core::initiative_plan::InitiativeMemberRef;
    let input = match &member.member {
        InitiativeMemberRef::Plan {
            plan_id,
            version_id,
        } => InitiativeMemberInput::Plan {
            plan_id: plan_id.clone(),
            version_id: version_id.clone(),
        },
        InitiativeMemberRef::Change { change_id, .. } => InitiativeMemberInput::Change {
            change_id: change_id.clone(),
        },
    };
    InitiativeMemberRequest {
        member: input,
        depends_on: member.depends_on.clone(),
    }
}

fn create(
    app: &tauri::AppHandle,
    session: &sdable_core::session::AgentSession,
    turn: &TurnId,
    arguments: serde_json::Value,
) -> Result<agents::ToolOutcome, ErrorInput> {
    let request: CreateRequest = agents::decode_tool_arguments(arguments, "initiative draft")?;
    let invocation = invocation_id(session)?;
    let state = app.state::<RegistryState>();
    let project = session.project_id.clone();
    let database = super::super::definition_instructions::project_database_path(&state, &project)?;
    require_sdable(&state, &project)?;
    let source = registered_project_source(&state, &project)?;
    let (destination, base) = state.git.execute_sync(|git| {
        super::super::initiative_plan::resolve_base(git, &source, request.destination_ref)
    })?;
    let draft = super::super::initiative_plan::create_draft(
        &database,
        &project,
        &invocation,
        &request.title,
        &request.description,
        &request.target,
        &destination,
        &base,
        &[],
        Some(session.id.as_str()),
        Some(turn.as_str()),
    )?;
    super::super::initiative_plan::publish_review(&state, &project, &draft.initiative_id);
    Ok(agents::ToolOutcome::success(
        "Initiative draft declared; register members before submitting it for review",
        serde_json::to_value(draft).map_err(ErrorInput::from)?,
    ))
}

fn link(
    app: &tauri::AppHandle,
    session: &sdable_core::session::AgentSession,
    arguments: serde_json::Value,
) -> Result<agents::ToolOutcome, ErrorInput> {
    let request: LinkRequest = agents::decode_tool_arguments(arguments, "initiative member")?;
    let invocation = invocation_id(session)?;
    let state = app.state::<RegistryState>();
    let project = session.project_id.clone();
    require_sdable(&state, &project)?;
    let repository = super::super::initiative_plan::repository(&state, &project)?;
    let draft = repository
        .read_draft(&request.initiative_plan_id, None)
        .map_err(ErrorInput::source)?;
    let current = draft.current.ok_or_else(|| {
        agents::tool_rejection_data(
            "The initiative draft has no candidate version to extend",
            serde_json::json!({
                "reason": "initiative-version-missing",
                "issues": [{"path": "initiativePlanId", "message": "No candidate version"}],
            }),
        )
    })?;
    let mut members = current
        .members
        .iter()
        .map(member_request)
        .collect::<Vec<_>>();
    members.retain(|member| member.member.key() != request.member.key());
    members.push(InitiativeMemberRequest {
        member: request.member,
        depends_on: request.depends_on,
    });
    let version = repository
        .update_draft(InitiativePlanUpdate {
            request_id: &invocation,
            initiative_id: &request.initiative_plan_id,
            title: &current.title,
            description: &current.description,
            members: &members,
        })
        .map_err(ErrorInput::source)?;
    repository
        .link_session(&request.initiative_plan_id, session.id.as_str())
        .map_err(ErrorInput::source)?;
    super::super::initiative_plan::publish_review(&state, &project, &request.initiative_plan_id);
    let data = serde_json::to_value(&version).map_err(ErrorInput::from)?;
    Ok(agents::ToolOutcome::success(
        "Initiative member linked into a new candidate version",
        data,
    ))
}

fn submit(
    app: &tauri::AppHandle,
    session: &sdable_core::session::AgentSession,
    turn: &TurnId,
    arguments: serde_json::Value,
) -> Result<agents::ToolOutcome, ErrorInput> {
    let request: SubmitRequest = agents::decode_tool_arguments(arguments, "initiative submission")?;
    let invocation = invocation_id(session)?;
    let state = app.state::<RegistryState>();
    let project = session.project_id.clone();
    require_sdable(&state, &project)?;
    let repository = super::super::initiative_plan::repository(&state, &project)?;
    let draft = repository
        .read_draft(&request.initiative_plan_id, Some(&request.version_id))
        .map_err(ErrorInput::source)?;
    let version = draft.current.ok_or_else(|| {
        agents::tool_rejection_data(
            "The submitted initiative version is unavailable",
            serde_json::json!({
                "reason": "initiative-version-missing",
                "issues": [{"path": "versionId", "message": "Version unavailable"}],
            }),
        )
    })?;
    if version.version_id != request.version_id {
        return Err(agents::tool_rejection_data(
            "The submitted initiative version is unavailable",
            serde_json::json!({
                "reason": "initiative-version-missing",
                "issues": [{"path": "versionId", "message": "Version unavailable"}],
            }),
        ));
    }
    let check = super::super::initiative_plan::evaluate_version(
        &state,
        &project,
        &request.initiative_plan_id,
        &version.version_id,
    )?;
    if check.status != "passed" {
        return Err(agents::tool_rejection_data(
            "The initiative graph has not passed its final check",
            serde_json::json!({
                "reason": "initiative-check-conflict",
                "initiativeId": request.initiative_plan_id,
                "versionId": version.version_id,
                "check": check,
                "issues": [{
                    "path": "members",
                    "message": "Repair the reported member or Requirement conflict, then submit this draft again",
                }],
            }),
        ));
    }
    repository
        .record_view_source(
            &invocation,
            &request.initiative_plan_id,
            &version.version_id,
            turn.as_str(),
        )
        .map_err(ErrorInput::source)?;
    super::super::initiative_plan::publish_review(&state, &project, &request.initiative_plan_id);
    let data = serde_json::json!({
        "initiativeId": request.initiative_plan_id,
        "versionId": version.version_id,
        "sequence": version.sequence,
        "title": version.title,
        "description": version.description,
        "fingerprint": version.fingerprint,
        "destinationRef": draft.destination_ref,
        "baseCommit": draft.base_commit,
        "members": version.members,
        "check": check,
    });
    Ok(agents::ToolOutcome::success(
        "Initiative candidate passed its whole-graph check and is ready for Human group confirmation",
        data,
    ))
}

pub(super) fn append(
    app: &tauri::AppHandle,
    session: &sdable_core::session::AgentSession,
    turn: &TurnId,
    selected: &[agents::ToolName],
    tools: &mut Vec<agents::DynamicTool>,
) {
    use agents::SdableTool;
    for (tool, description) in [
        (SdableTool::CreateInitiativePlan, CREATE_DESCRIPTION),
        (SdableTool::LinkInitiativePlanMember, LINK_DESCRIPTION),
        (SdableTool::SubmitInitiativePlan, SUBMIT_DESCRIPTION),
    ] {
        if !selected.iter().any(|name| name.as_str() == tool.as_str()) {
            continue;
        }
        let app = app.clone();
        let session = session.clone();
        let turn = turn.clone();
        let input_schema = match tool {
            SdableTool::CreateInitiativePlan => serde_json::json!({
                "type":"object","additionalProperties":false,
                "required":["title","description","target"],
                "properties":{
                    "title":{"type":"string","minLength":1},
                    "description":{"type":"string"},
                    "target":{"oneOf":[
                        {"type":"object","additionalProperties":false,"required":["kind"],"properties":{
                            "kind":{"type":"string","const":"create"}}},
                        {"type":"object","additionalProperties":false,"required":["kind","initiativeId"],"properties":{
                            "kind":{"type":"string","const":"revise"},
                            "initiativeId":{"type":"string","minLength":1}}}
                    ]},
                    "destinationRef":{"type":"string","minLength":1}
                }
            }),
            SdableTool::LinkInitiativePlanMember => serde_json::json!({
                "type":"object","additionalProperties":false,
                "required":["initiativePlanId","member"],
                "properties":{
                    "initiativePlanId":{"type":"string","minLength":1},
                    "member":{"oneOf":[
                        {"type":"object","additionalProperties":false,"required":["kind","planId","versionId"],"properties":{
                            "kind":{"type":"string","const":"plan"},
                            "planId":{"type":"string","minLength":1},
                            "versionId":{"type":"string","minLength":1}}},
                        {"type":"object","additionalProperties":false,"required":["kind","changeId"],"properties":{
                            "kind":{"type":"string","const":"change"},
                            "changeId":{"type":"string","minLength":1}}}
                    ]},
                    "dependsOn":{"type":"array","items":{"type":"string","minLength":1}}
                }
            }),
            _ => serde_json::json!({
                "type":"object","additionalProperties":false,
                "required":["initiativePlanId","versionId"],
                "properties":{
                    "initiativePlanId":{"type":"string","minLength":1},
                    "versionId":{"type":"string","minLength":1}
                }
            }),
        };
        let handler_turn = turn.clone();
        tools.push(agents::DynamicTool {
            effects: agents::ToolEffects::new(false, Some(false), None, Some(false)),
            name: tool.into(),
            description: description.to_owned(),
            input_schema,
            action_execution_id: None,
            handler: agents::tool_handler(move |arguments| match tool {
                SdableTool::CreateInitiativePlan => {
                    create(&app, &session, &handler_turn, arguments)
                }
                SdableTool::LinkInitiativePlanMember => link(&app, &session, arguments),
                _ => submit(&app, &session, &handler_turn, arguments),
            }),
        });
    }
}
