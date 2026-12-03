use crate::{agent_runtime::AgentInputDisplay, agents};
use sdable_core::{
    authority::decisions::HumanDecisionRecord,
    session::{AgentSession, TurnId},
    session_context::{AgentInput, SessionContextEnvelope},
};
use serde_json::{Value, json};

const DECISION_REFERENCE_LIMIT: usize = 8;
const BOUNDARY: &str = "The Host binds these facts to the current scope. Tool visibility, historical approvals and idempotency hints do not authorize writes or retries of unknown results.";

pub(in crate::commands) struct ToolContext {
    projection: Value,
}

impl ToolContext {
    pub(in crate::commands) fn from_current(
        session: &AgentSession,
        turn: &TurnId,
        user_event_id: &str,
        display: &AgentInputDisplay,
        facts: &SessionContextEnvelope,
        decisions: &[HumanDecisionRecord],
        permission_mode: agents::AgentPermissionMode,
    ) -> Self {
        let change = facts.change.as_ref().filter(|change| {
            change.project_id == session.project_id && session.change_id() == Some(&change.id)
        });
        let attempt = facts.attempt.as_ref().filter(|attempt| {
            change.is_some_and(|change| {
                attempt.project_id == session.project_id
                    && attempt.change_id == change.id
                    && change.attempt_id.as_ref() == Some(&attempt.id)
                    && session.attempt_id.as_ref() == Some(&attempt.id)
            })
        });
        let definition = change.and_then(|change| change.frozen_definition.as_ref());
        let execution = facts.implementation_execution.as_ref().filter(|execution| {
            execution.project_id == session.project_id
                && execution.change_id.as_ref() == session.change_id()
                && attempt.is_some_and(|attempt| execution.attempt_id.as_ref() == Some(&attempt.id))
        });
        let effective: Vec<_> = decisions
            .iter()
            .filter(|record| {
                record.effective
                    && change.is_some_and(|change| {
                        record.resolution.change.project_id == session.project_id
                            && record.resolution.change.id == change.id
                            && record
                                .resolution
                                .change
                                .frozen_definition
                                .as_ref()
                                .map(|d| d.revision)
                                == definition.map(|d| d.revision)
                    })
            })
            .collect();
        let decision_refs: Vec<_> = effective
            .iter()
            .rev()
            .take(DECISION_REFERENCE_LIMIT)
            .map(|record| json!({
                "kind": "humanDecision",
                "key": record.resolution.command_id,
                "definitionRevision": definition.map(|d| d.revision),
                "read": "Read the original scoped decision by key in the current material directory.",
            }))
            .collect();
        let mut gaps = vec!["Native approval consumption of this context is unverified."];
        if change.is_none() {
            gaps.push("This Session has no bound Change, Attempt or execution decision.");
        } else if definition.is_none() {
            gaps.push("This Change has no frozen Definition.");
        }
        if execution.is_none() {
            gaps.push("No active implementation receipt applies to this Session and Attempt.");
        }
        Self {
            projection: json!({
                "target": {
                    "projectId": session.project_id,
                    "sessionId": session.id,
                    "turnId": turn,
                    "space": session.session_space,
                    "subject": session.subject,
                    "changeId": change.map(|change| &change.id),
                    "attemptId": attempt.map(|attempt| &attempt.id),
                    "stage": change.map(|change| change.stage),
                    "workspace": facts.workspace,
                },
                "sources": {
                    "currentInput": {
                        "sessionId": session.id, "turnId": turn, "eventId": user_event_id,
                        "kind": display.kind, "source": display.source,
                        "contentLocation": "input.user_message",
                        "meaning": "The original request and its limits are in this Turn's input.",
                    },
                    "delegation": session.parent_session_id.as_ref().map(|parent| json!({
                        "parentSessionId": parent, "sourceTurnId": session.delegated_from_turn_id,
                        "meaning": "The parent Session delegated this work.",
                    })),
                    "definition": definition.map(|definition| json!({
                        "kind":"coreFrozenDefinition", "revision":definition.revision,
                        "meaning":"The Definition revision frozen by Core.",
                    })),
                    "implementation": execution.map(|execution| json!({
                        "kind":"executionResult", "key":execution.id,
                        "trigger":execution.trigger,
                        "meaning":"The current implementation receipt is readable by exact material reference.",
                    })),
                    "humanDecisions": decision_refs,
                    "omittedHumanDecisions": effective.len().saturating_sub(DECISION_REFERENCE_LIMIT),
                },
                "nativeApproval": {
                    "owner":"provider", "client":session.adapter,
                    "requestedPermissionMode":permission_mode,
                    "contextChannel":"acpPromptText", "consumption":"unproven",
                    "meaning":"Native approval follows the Provider's negotiated policy.",
                },
                "gaps": gaps,
                "boundary": BOUNDARY,
            }),
        }
    }

    pub(in crate::commands) fn apply_to_input(&self, input: &mut AgentInput) {
        let mut projection = self.projection.clone();
        if let Some(scope) = input.context.get("scope").and_then(Value::as_object)
            && let Some(target) = projection["target"].as_object_mut()
        {
            for key in ["space", "subject", "workspace"] {
                if scope.get(key).is_some() && scope.get(key) == target.get(key) {
                    target.remove(key);
                }
            }
            if input.context.get("stage").is_some()
                && input.context.get("stage") == target.get("stage")
            {
                target.remove("stage");
            }
        }
        input.context["toolContext"] = projection;
    }
}

#[cfg(test)]
mod tests;
