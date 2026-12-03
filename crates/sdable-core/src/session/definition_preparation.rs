use super::*;
use crate::{
    authority::{ChangeRecord, Revision, WorkspaceId},
    error::{ErrorInput, OperationRejection},
};
mod reservations;
pub use reservations::DefinitionPreparationReservation;

fn reject(message: &str) -> ErrorInput {
    ErrorInput::source(OperationRejection {
        message: message.into(),
        data: Some(serde_json::json!({"issues":[{"path":"preparation","message":message}]})),
        source: None,
    })
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DefinitionRevisionBasis {
    pub change_id: ChangeId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub change_revision: Option<Revision>,
    pub frozen_revision: Option<Revision>,
    pub frozen_fingerprint: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub draft_revision: Option<Revision>,
    pub definition_fingerprint: Option<String>,
    pub intent_revision: Option<Revision>,
    pub definition_edit_revision: Revision,
    pub destination_ref: String,
    pub workspace_id: Option<WorkspaceId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
}

impl DefinitionRevisionBasis {
    pub fn from_change(change: &ChangeRecord) -> Result<Self, ErrorInput> {
        let frozen = change.frozen_definition.as_ref();
        if !matches!(change.stage, Stage::Draft | Stage::Running | Stage::Ready)
            || (change.stage == Stage::Draft && frozen.is_some())
            || (change.stage != Stage::Draft && frozen.is_none())
            || change
                .definition_revision
                .as_ref()
                .is_some_and(|pending| pending.approved)
        {
            return Err(reject("Definition revision is not accepting preparation"));
        }
        let destination_ref = change
            .destination_ref
            .as_ref()
            .filter(|value| !value.trim().is_empty())
            .ok_or_else(|| reject("Definition revision destinationRef is missing"))?;
        Ok(Self {
            change_id: change.id.clone(),
            change_revision: Some(change.revision),
            frozen_revision: frozen.map(|value| value.revision),
            frozen_fingerprint: frozen.map(|value| value.semantic_fingerprint.clone()),
            draft_revision: (change.stage == Stage::Draft).then_some(change.revision),
            definition_fingerprint: change.definition_fingerprint.clone(),
            definition_edit_revision: change.definition_edit_revision,
            intent_revision: change
                .definition_revision
                .as_ref()
                .map(|pending| pending.revision),
            destination_ref: destination_ref.clone(),
            workspace_id: change.workspace.id.clone(),
            title: Some(change.title.clone()),
        })
    }

    fn check_material(&self, change: &ChangeRecord) -> Result<(), ErrorInput> {
        if change.id != self.change_id
            || !matches!(change.stage, Stage::Draft | Stage::Running | Stage::Ready)
            || (change.stage == Stage::Draft) == change.frozen_definition.is_some()
        {
            return Err(reject("Definition revision is not accepting preparation"));
        }
        if self.change_revision != Some(change.revision) {
            return Err(reject(
                "Target material advanced after preparation; prepare the current Definition again",
            ));
        }
        if change.destination_ref.as_deref() != Some(self.destination_ref.as_str()) {
            return Err(reject(
                "Definition proposal target destination changed; prepare again",
            ));
        }
        Ok(())
    }

    pub fn check_current(&self, change: &ChangeRecord) -> Result<(), ErrorInput> {
        self.check_material(change)
    }

    pub fn check_title(&self, change: &ChangeRecord) -> Result<(), ErrorInput> {
        if self.title.as_deref() != Some(change.title.as_str()) {
            return Err(reject(
                "Prepared title is missing or changed; prepare the current title again",
            ));
        }
        Ok(())
    }

    pub(crate) fn check_confirmation(&self, change: &ChangeRecord) -> Result<(), ErrorInput> {
        self.check_material(change)
    }

    pub fn check_plan_eligibility(
        &self,
        change: &ChangeRecord,
        title_used: bool,
        documents_used: bool,
    ) -> Result<(), ErrorInput> {
        self.check_material(change)?;
        if title_used && self.title.as_deref() != Some(change.title.as_str()) {
            return Err(reject(
                "Prepared title changed after the proposal was prepared; prepare again",
            ));
        }
        if documents_used && self.definition_fingerprint != change.definition_fingerprint {
            return Err(reject(
                "Definition documents changed after the proposal was prepared; prepare again",
            ));
        }
        if change
            .definition_revision
            .as_ref()
            .is_some_and(|pending| pending.approved)
        {
            return Err(reject(
                "Finish the approved Definition projection before confirming another proposal",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DefinitionPreparation {
    pub turn_id: TurnId,
    pub request_id: Option<String>,
    pub source_ref: Option<String>,
    pub material_commit: String,
    pub revision_basis: Option<DefinitionRevisionBasis>,
}

impl DefinitionPreparation {
    #[cfg(test)]
    pub(crate) fn revision_fixture(change: &ChangeRecord) -> Self {
        let basis = DefinitionRevisionBasis::from_change(change).unwrap();
        Self {
            turn_id: "prepared-turn".to_owned().into(),
            request_id: Some("prepared-request".into()),
            source_ref: Some(basis.destination_ref.clone()),
            material_commit: "prepared-commit".into(),
            revision_basis: Some(basis),
        }
    }

    pub(crate) fn validate_revision(&self) -> Result<&DefinitionRevisionBasis, ErrorInput> {
        let basis = self.revision_basis.as_ref().ok_or_else(|| {
            reject("Definition proposal has no prepared revision basis; prepare and submit again")
        })?;
        if self.material_commit.trim().is_empty()
            || self
                .request_id
                .as_deref()
                .is_none_or(|id| id.trim().is_empty())
            || self.source_ref.as_deref() != Some(basis.destination_ref.as_str())
        {
            return Err(reject(
                "Definition revision has no exact prepared request and material binding",
            ));
        }
        Ok(basis)
    }
}

impl SessionStore {
    pub fn definition_preparation_binding(&self, turn: &TurnId) -> Option<DefinitionPreparation> {
        if self
            .turns
            .get(turn)
            .is_some_and(|owner| self.latest_preparation_pending(&owner.session_id, turn))
        {
            return None;
        }
        self.definition_preparations.get(turn).cloned()
    }

    pub(crate) fn record_definition_preparation_binding(
        &mut self,
        session: &SessionId,
        turn: &TurnId,
        preparation: DefinitionPreparation,
        expected: Option<&DefinitionPreparation>,
    ) -> Result<DefinitionPreparation, SessionError> {
        let owner = self
            .turns
            .get(turn)
            .ok_or_else(|| SessionError::TurnNotFound(turn.clone()))?;
        if &owner.session_id != session
            || &preparation.turn_id != turn
            || owner.outcome.is_some()
            || owner.status == AgentTurnStatus::Cancelling
            || preparation.material_commit.trim().is_empty()
            || preparation
                .request_id
                .as_deref()
                .is_none_or(|id| id.trim().is_empty())
            || preparation
                .source_ref
                .as_deref()
                .is_none_or(|source| source.trim().is_empty())
        {
            return Err(SessionError::InvalidSessionTransition);
        }
        let basis = preparation
            .validate_revision()
            .map_err(|error| SessionError::InvalidSessionTransition.with_cause(error))?;
        if self.sessions.get(session).and_then(AgentSession::change_id) != Some(&basis.change_id) {
            return Err(SessionError::InvalidSessionTransition);
        }
        let prior = self.definition_preparations.get(turn);
        if prior == Some(&preparation) {
            return Ok(preparation);
        }
        if prior != expected {
            return Err(SessionError::InvalidSessionTransition
                .with_cause("Definition preparation changed during this request"));
        }
        if let Some(prior) = prior {
            if prior.request_id == preparation.request_id {
                return Err(SessionError::InvalidSessionTransition.with_cause(
                    "A prepared request cannot silently switch material or business basis",
                ));
            }
        }
        self.definition_preparations
            .insert(turn.clone(), preparation.clone());
        Ok(preparation)
    }

    pub fn record_definition_revision_preparation(
        &mut self,
        session: &SessionId,
        turn: &TurnId,
        preparation: DefinitionPreparation,
        expected: Option<&DefinitionPreparation>,
    ) -> Result<DefinitionPreparation, SessionError> {
        if preparation.revision_basis.is_none() {
            return Err(SessionError::InvalidSessionTransition);
        }
        let reservation = self.require_reservation(session, turn, &preparation, expected)?;
        if reservation.completed {
            return Ok(reservation.preparation);
        }
        if self.definition_preparations.get(turn) != reservation.expected.as_ref() {
            return Err(SessionError::InvalidSessionTransition
                .with_cause("Revision preparation basis changed before completion"));
        }
        let result =
            self.record_definition_preparation_binding(session, turn, preparation, expected)?;
        self.complete_reservation(
            session,
            turn,
            result.request_id.as_deref().expect("validated request"),
        );
        Ok(result)
    }

    pub fn ensure_definition_revision_preparation(
        &self,
        session: &SessionId,
        turn: &TurnId,
        preparation: &DefinitionPreparation,
    ) -> Result<(), ErrorInput> {
        let basis = preparation.validate_revision()?;
        if self.latest_preparation_pending(session, turn)
            || &preparation.turn_id != turn
            || self.definition_preparations.get(turn) != Some(preparation)
            || !self.turns.get(turn).is_some_and(|owner| {
                &owner.session_id == session
                    && owner.outcome.is_none()
                    && owner.status != AgentTurnStatus::Cancelling
            })
            || self.sessions.get(session).and_then(AgentSession::change_id)
                != Some(&basis.change_id)
        {
            return Err(reject(
                "Definition preparation no longer belongs to this active request; prepare again",
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
