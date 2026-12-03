use super::*;
#[cfg(test)]
use sdable_core::{
    action::{ActionKey, ActionStatus, ready_request::ReadyRequestStatus},
    authority::ReviewFacts,
    authority::{AuthorityStore, Stage},
    evidence::review::ReviewInput,
};
use sdable_core::{
    authority_storage::AuthorityRepository,
    error::{ErrorInput, ErrorScope, ScopedError},
    evidence::review::{CodebaseVerdict, RequirementVerdict, ReviewResult},
    session::{AgentSession, AgentTurnStatus, SessionId, SessionStatus, TurnId},
};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Submission {
    codebase: CodebaseVerdict,
    verdicts: Vec<RequirementVerdict>,
}

fn rejected(message: &str) -> ErrorInput {
    agents::tool_rejection(message)
}

fn require_invocation(session: &SessionId) -> Result<(), ErrorInput> {
    let invocation = agents::current_tool_invocation().ok_or_else(|| {
        rejected("Evidence review submission requires an authenticated MCP invocation")
    })?;
    if invocation.session_id != session.as_str() {
        return Err(rejected("Review invocation belongs to another Session"));
    }
    Ok(())
}

pub(super) fn require_active_change(
    session: &AgentSession,
    change: &sdable_core::authority::ChangeRecord,
) -> Result<(), ErrorInput> {
    super::session_capabilities::for_session(session)
        .require(super::session_capabilities::RoleGrant::SubmitEvidenceReview)?;
    AuthorityRepository::require_review_change(session, change)
}

#[cfg(test)]
pub(super) fn bound_input(
    session: &AgentSession,
    authority: &AuthorityStore,
    work: &ReviewFacts,
    basis: &str,
) -> Result<ReviewInput, ErrorInput> {
    super::session_capabilities::for_session(session)
        .require(super::session_capabilities::RoleGrant::SubmitEvidenceReview)?;
    AuthorityRepository::review_input_for_session(session, authority, work, basis)
}

#[cfg(test)]
fn submit(
    repository: &mut AuthorityRepository,
    session: &AgentSession,
    sessions: &sdable_core::session::SessionStore,
    turn: &TurnId,
    read_basis: impl FnOnce(&ChangeRecord) -> Result<String, ErrorInput>,
    revision: u64,
    result: ReviewResult,
) -> Result<Value, ErrorInput> {
    super::session_capabilities::for_session(session)
        .require(super::session_capabilities::RoleGrant::SubmitEvidenceReview)?;
    session
        .change_id()
        .ok_or_else(|| rejected("Reviewer requires a bound Change"))?;
    let accepted = repository
        .submit_evidence_review_for_turn(session, turn, sessions, revision, read_basis, result)?;
    Ok(
        json!({"status":"accepted", "reviewerSessionId": accepted.session_id,
        "readyRequestId": accepted.ready_request_id}),
    )
}

#[derive(Default)]
struct ReportState {
    exception: Option<ScopedError>,
    rejection: Option<ErrorInput>,
}

#[derive(Clone, Default)]
pub(in crate::commands) struct ReportError(Arc<parking_lot::Mutex<ReportState>>);

impl ReportError {
    fn observe<T>(&self, result: Result<T, ErrorInput>) -> Result<T, ErrorInput> {
        match result {
            Ok(value) => {
                let mut state = self.0.lock();
                state.exception = None;
                state.rejection = None;
                Ok(value)
            }
            Err(error) if error.is_rejection() => {
                self.0.lock().rejection = Some(error.clone());
                Err(error)
            }
            Err(error) => {
                let error = ErrorScope::named("agentToolFailed").capture(error);
                self.0.lock().exception = Some(error.clone());
                Err(error.into())
            }
        }
    }

    pub(in crate::commands) fn finish<T>(
        &self,
        settled: Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        let Some(mut primary) = self.0.lock().exception.clone() else {
            return settled;
        };
        if let Err(handling) = settled {
            primary.handling_failed(ErrorScope::named("errorHandlingFailed").capture(handling));
        }
        Err(primary.into())
    }

    pub(super) fn unresolved_rejection(&self) -> Option<ErrorInput> {
        self.0.lock().rejection.clone()
    }
}

fn validate_turn(
    turn: Option<&sdable_core::session::AgentTurn>,
    session: &SessionId,
    expected: &TurnId,
) -> Result<(), ErrorInput> {
    if !turn.is_some_and(|turn| {
        &turn.id == expected
            && &turn.session_id == session
            && turn.status == AgentTurnStatus::Running
    }) {
        return Err(ErrorScope::named("evidenceReviewSession")
            .rejection("Review result is only available in its active bound Turn")
            .into());
    }
    Ok(())
}

pub(super) fn tool(
    app: &tauri::AppHandle,
    state: &RegistryState,
    session: &AgentSession,
    turn: &TurnId,
) -> Result<(agents::DynamicTool, ReportError), ErrorInput> {
    super::session_capabilities::for_session(session)
        .require(super::session_capabilities::RoleGrant::SubmitEvidenceReview)?;
    let change = session
        .change_id()
        .ok_or_else(|| rejected("Review requires a bound Change"))?;
    let revision = state
        .change
        .authority
        .read_owned(&session.project_id, |authority| {
            authority
                .change(&session.project_id, change)
                .map(|change| change.revision)
                .map_err(ErrorInput::from)
        })?;
    let evidence = state
        .change
        .evidence_for_change(&session.project_id, &change)?;
    let review = evidence
        .review_for_session(&session.id)
        .ok_or_else(|| rejected("Turn has no bound Review"))?;
    let execution = review.execution_id.clone();
    let reviewed_basis = review.input.material_basis.clone();
    let app = app.clone();
    let project = session.project_id.clone();
    let change_id = change.clone();
    let reviewer = session.id.clone();
    let turn = turn.clone();
    let report_error = ReportError::default();
    let observer = report_error.clone();
    let mut tool = tool_contract(move |arguments| {
        let result = (|| {
            require_invocation(&reviewer)?;
            let Submission { codebase, verdicts } =
                serde_json::from_value(arguments).map_err(|error| {
                    ErrorScope::named("evidenceReviewInvalidResult")
                        .rejection(format!("Invalid review arguments: {error}"))
                })?;
            let state = app.state::<RegistryState>();
            let observed = state.change.authority.read_owned(&project, |authority| {
                authority
                    .change(&project, &change_id)
                    .map_err(ErrorInput::from)
            })?;
            observed
                .check_reviewed_definition(revision)
                .map_err(|error| {
                    sdable_core::error::ErrorScope::named("evidenceReviewStale").source(error)
                })?;
            let basis = super::capture_evidence::basis_for_change(&state, &observed)?;
            let result = state.sessions.with_session_owned(&reviewer, |sessions| {
                let caller = sessions
                    .session(&reviewer)
                    .ok_or_else(|| rejected("Reviewer Session is unavailable"))?;
                super::session_capabilities::for_session(&caller)
                    .require(super::session_capabilities::RoleGrant::SubmitEvidenceReview)?;
                if caller.status == SessionStatus::Archived
                    || sessions
                        .message_queue(&reviewer)
                        .map_err(sdable_core::error::ErrorInput::message)?
                        .paused
                {
                    return Err(rejected("Reviewer Turn is no longer accepting a result"));
                }
                let active = sessions.active_turn_for_session(&reviewer);
                validate_turn(active.as_ref(), &reviewer, &turn)?;
                crate::git::GitMaterialError::check_material_basis(
                    &reviewed_basis, &basis, "Current working material differs from the bound Review input",
                ).map_err(ErrorInput::source)?;
                let (accepted, round_id) = state.change.authority.write_owned(&project, |authority| {
                    authority.submit_observed_evidence_review_for_turn(
                        &caller,
                        &turn,
                        sessions,
                        revision,
                        &observed,
                        &basis,
                        ReviewResult { codebase, verdicts },
                    )
                })?;
                Ok::<_, ErrorInput>((
                    json!({"status":"accepted", "reviewerSessionId": accepted.session_id,
                    "readyRequestId": accepted.ready_request_id}),
                    round_id,
                ))
            })?;
            if let Some(round_id) = result.1.as_ref() {
                super::work_round::publish_round_change(&state, &project, &change_id, std::slice::from_ref(round_id), None);
            }
            emit_change_resource_projection_invalidation(&state, &project, &change_id);
            state.publish_change_summaries(&project, std::slice::from_ref(&change_id));
            Ok(result.0)
        })();
        if result.as_ref().err().and_then(crate::git::GitMaterialError::material_change).is_some() {
            return agents::continue_on_git_change(
                result, "Git material changed. Read the current material first. If it differs from the bound review input, a new Ready request must establish a review of that material.",
            );
        }
        observer.observe(result).map(Into::into)
    });
    tool.action_execution_id = Some(execution.as_str().to_string());
    Ok((tool, report_error))
}

fn tool_contract<T: Into<agents::ToolOutcome> + 'static>(
    handler: impl Fn(Value) -> Result<T, ErrorInput> + Send + Sync + 'static,
) -> agents::DynamicTool {
    agents::DynamicTool {
        name: agents::SdableTool::SubmitEvidenceReview.into(),
        effects: agents::ToolEffects::new(false, Some(false), None, Some(false)),
        description: ("Submit one complete Host-bound codebase and Requirement review. Review this Change's code and necessary related context; missing observation alone is not a code defect. Supply a required author summary and detailed reason for codebase and exactly one conclusion for every supplied Requirement, including ones with no binding. Each summary must preserve major gaps and, after trimming, contain 1-160 Unicode characters of single-paragraph plain text without line breaks; never truncate. Optional evidenceFeedback addresses only selected bindings of that Requirement. An empty verdicts array is required when there are no Requirements. Host derives all identities and rechecks the bound Turn, request and current input before durable acceptance. Correct rejected arguments in this Turn; retry the same result after an uncertain response. A conflicting result is rejected. This receipt does not create Ready or Human Accept. Ordinary replies do not submit a result.").to_string(),
        input_schema: json!({
            "type": "object", "additionalProperties": false, "required": ["codebase", "verdicts"],
            "properties": {
                "codebase": {"type": "object", "additionalProperties": false,
                    "required": ["approved", "summary", "reason"],
                    "properties": {
                        "approved": {"type": "boolean"},
                        "summary": {"type": "string", "description": "Author conclusion preserving material gaps; trimmed 1-160 Unicode characters, single-paragraph plain text without line breaks. Core validates; no truncation."},
                        "reason": {"type": "string", "minLength": 1}
                    }
                },
                "verdicts": {
                "type": "array", "items": {
                    "type": "object", "additionalProperties": false,
                    "required": ["requirementKey", "approved", "summary", "reason"],
                    "properties": {
                        "requirementKey": {"type": "string", "minLength": 1},
                        "approved": {"type": "boolean"},
                        "summary": {"type": "string", "description": "Author conclusion preserving material gaps; trimmed 1-160 Unicode characters, single-paragraph plain text without line breaks. Core validates; no truncation."},
                        "reason": {"type": "string", "minLength": 1},
                        "evidenceFeedback": {"type": "array", "items": {
                            "type": "object", "additionalProperties": false,
                            "required": ["bindingId", "reason"],
                            "properties": {
                                "bindingId": {"type": "string", "minLength": 1},
                                "reason": {"type": "string", "minLength": 1}
                            }
                        }}
                    }
                }
            }}
        }),
        action_execution_id: None,
        handler: agents::tool_handler(handler),
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
pub(crate) mod test_support;

#[cfg(test)]
mod result_tests;

#[cfg(test)]
mod pending_ready_tests;

#[cfg(test)]
mod callback_tests;
