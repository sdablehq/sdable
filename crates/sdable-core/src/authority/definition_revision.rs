use super::*;
use crate::error::ErrorInput;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DefinitionRevisionProposal {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preparation: Option<crate::session::DefinitionPreparation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_document_files: Option<std::collections::BTreeMap<String, String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_context_files: Option<std::collections::BTreeMap<String, String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub projection_metadata: Option<String>,
    pub source_documents_fingerprint: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub documents: Option<DefinitionDocuments>,
    pub spec_impacts: Vec<SpecImpact>,
    pub requirements: Vec<RequirementDefinition>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub review: Option<DefinitionRevisionSnapshot>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_directory_exists: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DefinitionRevisionSnapshot {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previous_title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previous_description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previous_documents: Option<DefinitionDocuments>,
    pub impact: DefinitionRevisionImpact,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DefinitionRevisionImpact {
    pub title_changed: bool,
    pub description_changed: bool,
    pub documents_changed: bool,
    pub definition_changed: bool,
}

impl DefinitionRevisionImpact {
    pub fn definition_changed(&self) -> bool {
        self.definition_changed
    }
}

#[cfg(test)]
mod tests;

impl DefinitionRevisionProposal {
    pub fn fingerprint(&self) -> Result<String, ErrorInput> {
        use sha2::{Digest, Sha256};
        Ok(format!("{:x}", Sha256::digest(serde_json::to_vec(self)?)))
    }

    fn actual_impact(&self, change: &ChangeRecord) -> DefinitionRevisionImpact {
        let description_changed = self
            .description
            .as_ref()
            .is_some_and(|description| description != &change.description);
        let documents_changed = self
            .documents
            .as_ref()
            .is_some_and(|documents| Some(documents) != change.definition_documents.as_ref());
        DefinitionRevisionImpact {
            title_changed: self
                .title
                .as_ref()
                .is_some_and(|title| title != &change.title),
            description_changed,
            documents_changed,
            definition_changed: description_changed || documents_changed,
        }
    }

    pub fn impact(&self, change: &ChangeRecord) -> DefinitionRevisionImpact {
        self.review
            .as_ref()
            .map(|review| review.impact.clone())
            .unwrap_or_else(|| self.actual_impact(change))
    }

    pub fn requires_projection(&self, change: &ChangeRecord) -> bool {
        self.review.is_none()
            && change
                .definition_revision
                .as_ref()
                .is_some_and(|pending| pending.approved)
            || self.impact(change).documents_changed
    }

    pub fn capture_review_for(&mut self, change: &ChangeRecord) {
        if self.review.is_none() {
            self.review = Some(self.capture_review(change));
        }
    }

    fn capture_review(&self, change: &ChangeRecord) -> DefinitionRevisionSnapshot {
        DefinitionRevisionSnapshot {
            previous_title: self.title.as_ref().map(|_| change.title.clone()),
            previous_description: self
                .description
                .as_ref()
                .map(|_| change.description.clone()),
            previous_documents: self
                .documents
                .as_ref()
                .and(change.definition_documents.clone()),
            impact: self.actual_impact(change),
        }
    }

    pub fn prepared_basis(&self) -> Result<&crate::session::DefinitionRevisionBasis, ErrorInput> {
        let preparation = self.preparation.as_ref().ok_or(
            "Definition proposal has no prepared material binding; prepare and submit again",
        )?;
        preparation.validate_revision()
    }

    fn validate_projection(&self, impact: &DefinitionRevisionImpact) -> Result<(), ErrorInput> {
        if (impact.documents_changed || (self.review.is_none() && self.documents.is_some()))
            && self
                .projection_metadata
                .as_deref()
                .is_none_or(|value| value.trim().is_empty())
        {
            return Err("Definition proposal has no validated projection metadata; prepare and submit again".into());
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DefinitionRevision {
    pub revision: Revision,
    pub base_frozen_revision: Option<Revision>,
    pub proposal: Option<DefinitionRevisionProposal>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version_id: Option<String>,
    pub approved: bool,
}

impl ChangeRecord {
    pub fn check_definition_revision_confirmation(
        &self,
        proposal_revision: Revision,
    ) -> Result<(), ErrorInput> {
        if !matches!(self.stage, Stage::Draft | Stage::Running | Stage::Ready) {
            return Err("Definition revision requires an editable Change".into());
        }
        let pending = self
            .definition_revision
            .as_ref()
            .ok_or("No Definition proposal is pending")?;
        if pending.revision != proposal_revision
            || pending.approved
            || self
                .frozen_definition
                .as_ref()
                .map(|frozen| frozen.revision)
                != pending.base_frozen_revision
        {
            return Err("Definition confirmation is stale; review the current proposal".into());
        }
        let proposal = pending
            .proposal
            .as_ref()
            .ok_or("Agent has not proposed a Definition revision")?;
        let basis = proposal.prepared_basis()?;
        basis.check_confirmation(self)?;
        if proposal.title.is_some() {
            basis.check_title(self)?;
        }
        proposal.validate_projection(&proposal.actual_impact(self))
    }
}

impl AuthorityStore {
    fn revision_subject(
        &self,
        project: &ProjectId,
        id: &ChangeId,
    ) -> Result<ChangeRecord, ErrorInput> {
        self.ensure_change_mutable(
            id,
            crate::authority::cleanup::OrdinaryMutationOperation::Definition,
        )
        .map_err(ErrorInput::from)?;
        let change = self.changes.get(id).ok_or("Change is missing")?;
        if &change.project_id != project
            || !matches!(change.stage, Stage::Draft | Stage::Running | Stage::Ready)
            || (change.stage == Stage::Draft) == change.frozen_definition.is_some()
        {
            return Err("Definition revision requires the bound Running or Ready Change".into());
        }
        Ok(change.clone())
    }

    fn revision_receipt(
        &self,
        command: &CommandId,
        payload: &str,
    ) -> Result<Option<ChangeRecord>, ErrorInput> {
        match self
            .existing_command(command, payload)
            .map_err(ErrorInput::from)?
        {
            Some(CommandOutcome::Change(change)) => Ok(Some(change)),
            Some(_) => Err("Definition revision command has a different outcome".into()),
            None => Ok(None),
        }
    }

    fn finish_revision_command(
        &mut self,
        change: ChangeRecord,
        command: CommandId,
        payload: &str,
    ) -> ChangeRecord {
        self.changes.insert(change.id.clone(), change.clone());
        self.record_command(command, payload, CommandOutcome::Change(change.clone()));
        change
    }

    fn advance_definition_edit_revision(change: &mut ChangeRecord) -> Result<Revision, ErrorInput> {
        change.definition_edit_revision = change
            .definition_edit_revision
            .checked_add(1)
            .ok_or("Definition edit revision exhausted")?;
        Ok(change.definition_edit_revision)
    }

    pub fn save_definition_description(
        &mut self,
        project: &ProjectId,
        id: &ChangeId,
        expected_revision: Revision,
        description: String,
        command: CommandId,
    ) -> Result<ChangeRecord, ErrorInput> {
        let payload = serde_json::to_string(&(
            "definition-description",
            project,
            id,
            expected_revision,
            &description,
        ))
        .map_err(ErrorInput::from)?;
        if let Some(result) = self.revision_receipt(&command, &payload)? {
            return Ok(result);
        }
        let mut change = self.revision_subject(project, id)?;
        if change.stage == Stage::Draft {
            return Err("Draft Description edits use the existing Draft edit command".into());
        }
        if change.stage != Stage::Running {
            return Err("Description edits require a Draft or Running Change".into());
        }
        if change.revision != expected_revision {
            return Err("Definition edit is stale; reload before saving".into());
        }
        if !change_has_saved_content(&description) {
            return Err("Edited Description must not be empty".into());
        }
        if change
            .definition_revision
            .as_ref()
            .is_some_and(|r| r.approved)
        {
            return Err("Finish the approved Definition projection before another edit".into());
        }
        let description = description.trim();
        if change.description != description {
            change.description = description.to_owned();
            change.candidate_basis = None;
            definition::advance_material_revision(&mut change).map_err(ErrorInput::from)?;
            if let Some(frozen) = change.frozen_definition.as_mut() {
                frozen.revision = change.revision;
                frozen.requirement_keys = change.requirement_keys.clone();
                frozen.spec_keys = change.spec_keys.clone();
            }
        }
        Ok(self.finish_revision_command(change, command, &payload))
    }

    pub fn propose_definition_revision(
        &mut self,
        project: &ProjectId,
        id: &ChangeId,
        frozen_revision: impl Into<Option<Revision>>,
        proposal: DefinitionRevisionProposal,
        command: CommandId,
    ) -> Result<ChangeRecord, ErrorInput> {
        let frozen_revision = frozen_revision.into();
        let payload = serde_json::to_string(&(
            "definition-proposal",
            project,
            id,
            frozen_revision,
            &proposal,
        ))
        .map_err(ErrorInput::from)?;
        self.register_definition_proposal(project, id, frozen_revision, proposal, command, &payload)
    }

    pub fn register_definition_proposal(
        &mut self,
        project: &ProjectId,
        id: &ChangeId,
        frozen_revision: Option<Revision>,
        mut proposal: DefinitionRevisionProposal,
        command: CommandId,
        payload: &str,
    ) -> Result<ChangeRecord, ErrorInput> {
        if let Some(result) = self.revision_receipt(&command, payload)? {
            return Ok(result);
        }
        let mut change = self.revision_subject(project, id)?;
        let basis = proposal.prepared_basis()?;
        if basis.frozen_revision != frozen_revision {
            return Err("Definition proposal does not match its actual preparation".into());
        }
        basis.check_current(&change)?;
        if proposal.title.is_some() {
            basis.check_title(&change)?;
        }
        crate::session::validate_definition_revision_fields(
            proposal.title.as_deref(),
            proposal.description.as_deref(),
            proposal.documents.as_ref(),
        )?;
        let review = proposal.capture_review(&change);
        proposal.review = Some(review.clone());
        proposal.validate_projection(&review.impact)?;
        if review.impact.documents_changed {
            let mut projected = change.clone();
            definition::project_definition_requirements(
                &mut projected,
                proposal.requirements.clone(),
            )
            .map_err(ErrorInput::from)?;
        }
        let revision = Self::advance_definition_edit_revision(&mut change)?;
        change.definition_revision = Some(DefinitionRevision {
            revision,
            base_frozen_revision: frozen_revision,
            proposal: Some(proposal),
            plan_id: None,
            version_id: None,
            approved: false,
        });
        Ok(self.finish_revision_command(change, command, &payload))
    }

    pub fn definition_approval_result(mut result: ChangeRecord) -> ChangeRecord {
        if result
            .definition_revision
            .as_ref()
            .is_some_and(|pending| pending.approved)
        {
            result.definition_revision = None;
        }
        result
    }

    pub fn approve_definition_revision(
        &mut self,
        project: &ProjectId,
        id: &ChangeId,
        proposal_revision: Revision,
        command: CommandId,
    ) -> Result<ChangeRecord, ErrorInput> {
        let payload = serde_json::to_string(&(
            "approve-definition-revision",
            project,
            id,
            proposal_revision,
        ))
        .map_err(ErrorInput::from)?;
        if let Some(result) = self.revision_receipt(&command, &payload)? {
            return Ok(Self::definition_approval_result(result));
        }
        let mut change = self.revision_subject(project, id)?;
        change.check_definition_revision_confirmation(proposal_revision)?;
        let pending = change
            .definition_revision
            .clone()
            .ok_or("No Definition proposal is pending")?;
        let proposal = pending
            .proposal
            .as_ref()
            .ok_or("Agent has not proposed a Definition revision")?;
        let impact = proposal.actual_impact(&change);
        self.apply_revision_contents(&mut change, proposal, &impact)?;
        self.changes.insert(id.clone(), change.clone());

        let mut receipt = change.clone();
        if impact.documents_changed && change.stage != Stage::Draft {
            receipt.definition_revision = Some(DefinitionRevision {
                approved: true,
                ..pending
            });
        }
        self.record_command(command, &payload, CommandOutcome::Change(receipt));
        Ok(change)
    }

    fn apply_revision_contents(
        &mut self,
        change: &mut ChangeRecord,
        proposal: &DefinitionRevisionProposal,
        impact: &DefinitionRevisionImpact,
    ) -> Result<(), ErrorInput> {
        if impact.documents_changed {
            let documents = proposal
                .documents
                .as_ref()
                .ok_or("Changed documents are missing")?;
            documents.check_draft_originals(&change.draft_originals)?;
            definition::project_definition_requirements(change, proposal.requirements.clone())
                .map_err(ErrorInput::from)?;
            change.definition_documents = Some(documents.clone());
            change.draft_originals.clear();
            change.verify_references()?;
            change.definition_fingerprint = Some(definition_documents_fingerprint(documents));
            change.spec_impacts = proposal.spec_impacts.clone();
            if change.stage == Stage::Draft {
                let preparation = proposal
                    .preparation
                    .as_ref()
                    .ok_or("Draft proposal has no prepared material")?;
                change.observation = Some(DraftGitObservation {
                    restoration: change.observation.as_ref().and_then(|o| o.restoration.clone()),
                    ref_name: preparation
                        .source_ref
                        .clone()
                        .ok_or("Draft proposal has no prepared source")?,
                    commit: preparation.material_commit.clone(),
                });
            }
        }
        if let Some(description) = &proposal.description {
            change.description = description.clone();
        }
        if let Some(title) = &proposal.title {
            change.title = title.clone();
        }
        if impact.definition_changed() {
            change.candidate_basis = None;
            if change.stage == Stage::Ready {
                let now = self.command_time_ms().map_err(ErrorInput::from)?;
                change.enter_stage(Stage::Running, now);
            }
        }
        if impact.title_changed || impact.definition_changed() {
            definition::advance_material_revision(change).map_err(ErrorInput::from)?;
        }
        if impact.definition_changed() {
            if let Some(frozen) = change.frozen_definition.as_mut() {
                frozen.revision = change.revision;
                frozen.requirement_keys = change.requirement_keys.clone();
                frozen.spec_keys = change.spec_keys.clone();
            }
        }
        Self::advance_definition_edit_revision(change)?;
        change.definition_revision = None;
        Ok(())
    }

    pub fn apply_revision_plan_decision(
        &mut self,
        project: &ProjectId,
        id: &ChangeId,
        revision: Revision,
        plan_id: Option<&str>,
        version_id: Option<&str>,
        proposal: Option<DefinitionRevisionProposal>,
        action: &str,
        command: CommandId,
    ) -> Result<ChangeRecord, ErrorInput> {
        let payload = serde_json::to_string(&(
            "revision-plan-decision",
            project,
            id,
            revision,
            plan_id,
            version_id,
            action,
            proposal
                .as_ref()
                .and_then(|proposal| proposal.fingerprint().ok()),
        ))
        .map_err(ErrorInput::from)?;
        if let Some(result) = self.revision_receipt(&command, &payload)? {
            return Ok(if action == "accept" {
                Self::definition_approval_result(result)
            } else {
                result
            });
        }
        let mut change = self.revision_subject(project, id)?;
        if action != "accept" {
            return Ok(self.finish_revision_command(change, command, &payload));
        }
        let proposal = proposal.ok_or("The exact Definition proposal is unavailable")?;
        let basis = proposal.prepared_basis()?;
        basis.check_plan_eligibility(
            &change,
            proposal.title.is_some(),
            proposal.documents.is_some(),
        )?;
        crate::session::validate_definition_revision_fields(
            proposal.title.as_deref(),
            proposal.description.as_deref(),
            proposal.documents.as_ref(),
        )?;
        let impact = proposal.impact(&change);
        proposal.validate_projection(&impact)?;
        let base_frozen_revision = basis.frozen_revision;
        self.apply_revision_contents(&mut change, &proposal, &impact)?;
        self.changes.insert(id.clone(), change.clone());

        let mut receipt = change.clone();
        if impact.documents_changed && change.stage != Stage::Draft {
            receipt.definition_revision = Some(DefinitionRevision {
                revision,
                base_frozen_revision,
                proposal: Some(proposal),
                plan_id: plan_id.map(str::to_owned),
                version_id: version_id.map(str::to_owned),
                approved: true,
            });
        }
        self.record_command(command, &payload, CommandOutcome::Change(receipt));
        Ok(change)
    }

    pub fn complete_definition_revision_projection(
        &mut self,
        project: &ProjectId,
        id: &ChangeId,
        proposal_revision: Revision,
        command: CommandId,
    ) -> Result<ChangeRecord, ErrorInput> {
        let payload = serde_json::to_string(&(
            "complete-definition-revision",
            project,
            id,
            proposal_revision,
        ))
        .map_err(ErrorInput::from)?;
        if let Some(result) = self.revision_receipt(&command, &payload)? {
            return Ok(result);
        }
        let mut change = self.revision_subject(project, id)?;
        let pending = change
            .definition_revision
            .as_ref()
            .ok_or("No Definition projection is pending")?;
        if pending.revision != proposal_revision || !pending.approved {
            return Err("Definition projection is not approved at this revision".into());
        }
        change.definition_revision = None;
        Ok(self.finish_revision_command(change, command, &payload))
    }

    pub(super) fn record_definition_workspace_completion(
        &mut self,
        project: &ProjectId,
        id: &ChangeId,
        proposal_revision: Revision,
        command: CommandId,
    ) -> Result<(), ErrorInput> {
        let payload = serde_json::to_string(&(
            "complete-definition-revision",
            project,
            id,
            proposal_revision,
        ))?;
        if self.revision_receipt(&command, &payload)?.is_none() {
            let change = self.revision_subject(project, id)?;
            self.record_command(command, &payload, CommandOutcome::Change(change));
        }
        Ok(())
    }

    pub fn withdraw_definition_proposal(
        &mut self,
        project: &ProjectId,
        id: &ChangeId,
        revision: Revision,
        command: CommandId,
    ) -> Result<ChangeRecord, ErrorInput> {
        let payload =
            serde_json::to_string(&("withdraw-definition-proposal", project, id, revision))
                .map_err(ErrorInput::from)?;
        if let Some(result) = self.revision_receipt(&command, &payload)? {
            return Ok(result);
        }
        let mut change = self.revision_subject(project, id)?;
        {
            let pending = change
                .definition_revision
                .as_ref()
                .ok_or("No Definition proposal is pending")?;
            if pending.revision != revision || pending.approved || pending.proposal.is_none() {
                return Err("Definition proposal cannot be withdrawn on this basis".into());
            }
        }
        change.definition_revision = None;
        Self::advance_definition_edit_revision(&mut change)?;
        Ok(self.finish_revision_command(change, command, &payload))
    }

    pub fn discard_definition_revision(
        &mut self,
        project: &ProjectId,
        id: &ChangeId,
        pending_revision: Revision,
        command: CommandId,
    ) -> Result<ChangeRecord, ErrorInput> {
        let payload =
            serde_json::to_string(&("discard-definition-revision", project, id, pending_revision))
                .map_err(ErrorInput::from)?;
        if let Some(result) = self.revision_receipt(&command, &payload)? {
            return Ok(result);
        }
        let mut change = self.revision_subject(project, id)?;
        let pending = change
            .definition_revision
            .as_ref()
            .ok_or("No Definition revision is pending")?;
        if pending.revision != pending_revision || pending.approved {
            return Err("Cannot discard a stale or already approved Definition revision".into());
        }
        change.definition_revision = None;
        Self::advance_definition_edit_revision(&mut change)?;
        Ok(self.finish_revision_command(change, command, &payload))
    }
}
