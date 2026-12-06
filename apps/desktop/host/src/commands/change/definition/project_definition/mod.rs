use super::*;
use sdable_core::error::ErrorInput;
use sdable_core::session::DefinitionReviewBundle;
use sdable_core::session::{AgentSession, AgentTurn, TurnId};

pub(super) fn require_project_session(session: &AgentSession) -> Result<(), ErrorInput> {
    if session.session_space != Some(sdable_core::session::SessionSpace::Changes)
        || session.subject.is_some()
        || session.is_legacy()
    {
        return Err(agents::tool_rejection(
            "Complete Change creation requires a Changes Project Session",
        ));
    }
    Ok(())
}

pub(crate) fn admit_project_change_creation(
    session: &AgentSession,
    turn: &AgentTurn,
) -> Result<(), ErrorInput> {
    require_project_session(session)?;
    if turn.session_id != session.id || turn.status.is_terminal() {
        return Err(agents::tool_rejection(
            "Creation Turn is no longer active in this Session",
        ));
    }
    if turn.confirmed_definition_event_id.is_some() {
        return Err(agents::tool_rejection(
            "A confirmed complete plan cannot be downgraded to simple creation",
        ));
    }
    Ok(())
}

pub(super) fn validate_project_review(review: &DefinitionReviewBundle) -> Result<(), ErrorInput> {
    sdable_core::session::validate_definition_review(review)
        .map_err(definition_validation::rejection)?;
    if review
        .title
        .as_ref()
        .is_none_or(|title| title.trim().is_empty())
    {
        return Err(definition_validation::rejection(
            "Project Definition review requires the exact new Change title",
        ));
    }
    Ok(())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SimpleChangeInput {
    title: String,
    description: String,
    destination_ref: Option<String>,
}

pub(super) fn create_change_from_chat(
    app: &tauri::AppHandle,
    session: &AgentSession,
    turn_id: &TurnId,
    _locale: sdable_core::session_context::OutputLocale,
    arguments: serde_json::Value,
) -> Result<serde_json::Value, ErrorInput> {
    let state = app.state::<RegistryState>();
    let turn = state
        .sessions
        .read(&session.project_id)?
        .turn(turn_id)
        .ok_or("Turn unavailable")?;
    admit_project_change_creation(session, &turn)?;
    let input: SimpleChangeInput = agents::decode_tool_arguments(arguments, "Change")?;
    let change = create_change_result(
        &state,
        session.project_id.as_str().into(),
        input.title,
        runtime_event_id("create-change-from-chat"),
        Some(input.description),
        None,
        None,
        input.destination_ref,
        None,
    )?;
    serde_json::to_value(change).map_err(ErrorInput::from)
}

pub(crate) fn edit_plan_description() -> &'static str {
    "Register a new reviewable version of an existing Project plan. Send its planId and the full Definition Review. A plan may declare a new first-level Context and capabilities under it in documents.contexts. Saving a version as a Draft Change requires separate Human confirmation."
}

pub(crate) fn create_plan_description() -> &'static str {
    "Register one complete Project plan for Human review. Use this when asked to generate a plan or proposal for review. \
     Before drafting, look for outcomes the Human could choose to deliver separately. In a Project with fine-grained Specs, \
     changes spanning several Specs are a cue to look for such outcomes. With broader Specs, examine the behaviors in their Requirements and Scenarios. \
     Prefer separate plans when each outcome can be accepted once its prerequisites are met and delivering one would still be useful if later work were deferred. \
     State each plan's outcome, acceptance criteria and prerequisites. Keep implementation steps, failure handling and verification together when they serve one outcome, \
     even across Specs or modules. Send the full Definition Review and call once per plan. To introduce a first-level Context, include its id and complete context.yaml text in documents.contexts; capabilities under it may travel in the same version. The result includes planId and versionId. \
     A Draft Change is created only when the Human separately confirms the version."
}

pub(crate) fn creation_description() -> &'static str {
    "Immediately create one independent Draft Change with a title and Description. Call only after the Human explicitly confirms that exact title and Description for creating the Draft Change. For a complete plan requested for review, use sdable_create_definition_plan. The Project Session and its history remain project-scoped."
}

pub(crate) fn creation_schema() -> serde_json::Value {
    serde_json::json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["title", "description"],
        "properties": {
            "title": { "type": "string", "minLength": 1 },
            "description": { "type": "string", "minLength": 1 },
            "destinationRef": { "type": "string", "minLength": 1 }
        }
    })
}

#[cfg(test)]
mod tests;
