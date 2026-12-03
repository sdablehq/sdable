use super::*;
use sdable_core::ProjectId;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GitHandoffBasis {
    pub project_id: ProjectId,
    pub change_id: Option<sdable_core::authority::ChangeId>,
    pub command_id: String,
    pub workspace: PathBuf,
    pub session_id: Option<sdable_core::session::SessionId>,
    pub turn_id: Option<sdable_core::session::TurnId>,
    pub attempt_id: Option<sdable_core::authority::AttemptId>,
    pub expected_head: Option<String>,
    pub revision: Option<u64>,
    pub definition_revision: Option<u64>,
    pub definition_fingerprint: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct HandoffFacts {
    pub command_id: Option<String>,
    pub session_id: Option<sdable_core::session::SessionId>,
    pub turn_id: Option<sdable_core::session::TurnId>,
    pub attempt_id: Option<sdable_core::authority::AttemptId>,
    pub expected_head: Option<String>,
    pub revision: Option<u64>,
    pub workspace: Option<PathBuf>,
    pub definition_revision: Option<u64>,
    pub definition_fingerprint: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum HandoffFact {
    Command,
    Session,
    Turn,
    Attempt,
    Head,
    Revision,
    Workspace,
    Definition,
}

impl HandoffFact {
    fn as_str(self) -> &'static str {
        match self {
            Self::Command => "commandId",
            Self::Session => "sessionId",
            Self::Turn => "turnId",
            Self::Attempt => "attemptId",
            Self::Head => "expectedHead",
            Self::Revision => "revision",
            Self::Workspace => "workspace",
            Self::Definition => "definition",
        }
    }
}

impl GitHandoffBasis {
    pub(crate) fn verify(&self, current: &HandoffFacts) -> Result<(), GitMaterialError> {
        if current.command_id.as_deref() != Some(self.command_id.as_str()) {
            return Err(self.stale(HandoffFact::Command, current));
        }
        if let Some(session) = &self.session_id
            && current.session_id.as_ref() != Some(session)
        {
            return Err(self.stale(HandoffFact::Session, current));
        }
        if let Some(turn) = &self.turn_id
            && current.turn_id.as_ref() != Some(turn)
        {
            return Err(self.stale(HandoffFact::Turn, current));
        }
        if let Some(attempt) = &self.attempt_id
            && current.attempt_id.as_ref() != Some(attempt)
        {
            return Err(self.stale(HandoffFact::Attempt, current));
        }
        if let Some(head) = &self.expected_head
            && current.expected_head.as_ref() != Some(head)
        {
            return Err(self.stale(HandoffFact::Head, current));
        }
        if let Some(revision) = self.revision
            && current.revision != Some(revision)
        {
            return Err(self.stale(HandoffFact::Revision, current));
        }
        if current.workspace.as_ref() != Some(&self.workspace) {
            return Err(self.stale(HandoffFact::Workspace, current));
        }
        if let Some(revision) = self.definition_revision
            && current.definition_revision != Some(revision)
        {
            return Err(self.stale(HandoffFact::Definition, current));
        }
        if let Some(fingerprint) = &self.definition_fingerprint
            && current.definition_fingerprint.as_ref() != Some(fingerprint)
        {
            return Err(self.stale(HandoffFact::Definition, current));
        }
        Ok(())
    }

    pub(crate) fn stale(&self, fact: HandoffFact, current: &HandoffFacts) -> GitMaterialError {
        let mut diagnostic = sdable_core::error::ErrorScope::named("gitBasisChanged").message(
            "Business facts changed while the Git operation was running; the business result was not committed",
        );
        diagnostic.context = serde_json::json!({
            "fact": fact.as_str(),
            "expected": handoff_value(self, fact),
            "current": handoff_value(current, fact),
            "projectId": self.project_id,
            "changeId": self.change_id,
        });
        GitMaterialError::BasisChanged(format!(
            "{} changed during the Git operation",
            fact.as_str()
        ))
        .with_cause(diagnostic)
    }
}

fn handoff_value(facts: impl HandoffFactsView, fact: HandoffFact) -> serde_json::Value {
    facts.value(fact)
}

trait HandoffFactsView {
    fn value(&self, fact: HandoffFact) -> serde_json::Value;
}

impl<T: HandoffFactsView + ?Sized> HandoffFactsView for &T {
    fn value(&self, fact: HandoffFact) -> serde_json::Value {
        (*self).value(fact)
    }
}

impl HandoffFactsView for GitHandoffBasis {
    fn value(&self, fact: HandoffFact) -> serde_json::Value {
        match fact {
            HandoffFact::Command => serde_json::json!(self.command_id),
            HandoffFact::Session => serde_json::json!(self.session_id),
            HandoffFact::Turn => serde_json::json!(self.turn_id),
            HandoffFact::Attempt => serde_json::json!(self.attempt_id),
            HandoffFact::Head => serde_json::json!(self.expected_head),
            HandoffFact::Revision => serde_json::json!(self.revision),
            HandoffFact::Workspace => serde_json::json!(self.workspace),
            HandoffFact::Definition => serde_json::json!({
                "revision": self.definition_revision,
                "fingerprint": self.definition_fingerprint,
            }),
        }
    }
}

impl HandoffFactsView for HandoffFacts {
    fn value(&self, fact: HandoffFact) -> serde_json::Value {
        match fact {
            HandoffFact::Command => serde_json::json!(self.command_id),
            HandoffFact::Session => serde_json::json!(self.session_id),
            HandoffFact::Turn => serde_json::json!(self.turn_id),
            HandoffFact::Attempt => serde_json::json!(self.attempt_id),
            HandoffFact::Head => serde_json::json!(self.expected_head),
            HandoffFact::Revision => serde_json::json!(self.revision),
            HandoffFact::Workspace => serde_json::json!(self.workspace),
            HandoffFact::Definition => serde_json::json!({
                "revision": self.definition_revision,
                "fingerprint": self.definition_fingerprint,
            }),
        }
    }
}

impl Git {
    pub(crate) fn forget_all_display(&self) {
        self.display.clear();
    }
}

impl GitSession {
    pub(crate) fn forget_workspace_display(&self, workspace: &Path) {
        self.git.display.invalidate_workspace(workspace);
    }
}

#[cfg(test)]
mod tests;
