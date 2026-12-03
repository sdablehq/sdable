use super::*;
use sdable_core::{
    action::*,
    authority::AttemptId,
    error::ErrorInput,
    evidence::{
        EvidenceBindingInput, EvidenceInput, EvidenceKind, EvidenceProvenance, EvidenceRecord,
        EvidenceSource,
    },
    session::SessionId,
};

pub(crate) struct CaptureEvidenceAdmission {
    pub project: ProjectId,
    pub change: ChangeId,
    pub attempt: AttemptId,
    pub session: SessionId,
    pub material_basis: String,
    pub capture_id: String,
    pub summary: String,
    pub content: String,
    pub bindings: Vec<EvidenceBindingInput>,
    pub command: String,
}

impl ChangeController {
    pub(crate) fn replay_capture_admission(
        &self,
        project: &ProjectId,
        change: &ChangeId,
        capture: &str,
        requirements: &[String],
        summary: &str,
        command: &str,
    ) -> Result<Option<EvidenceRecord>, ErrorInput> {
        self.authority.read_owned(project, |repository| {
            repository.with_read_snapshot(|repository| {
                let Some(action) = repository.action_for_change_command(
                    project,
                    change,
                    ActionKey::AdmitEvidence,
                    command,
                )?
                else {
                    return Ok(None);
                };
                let receipt = repository
                    .evidence_for_change(project, change)?
                    .submission_receipt(command)
                    .ok_or_else(|| {
                        ErrorInput::source(
                            sdable_core::evidence::EvidenceError::EvidenceAuthorityMismatch,
                        )
                    })?;
                let original = &receipt.evidence;
                let same_capture = action.steps.iter().any(|step| {
                    step.key == "admitEvidence" && step.detail.as_deref() == Some(capture)
                });
                if original.source_action_execution.as_ref() != Some(&action.id)
                    || original.source != EvidenceSource::HumanAdmission
                    || original.summary.as_deref() != Some(summary)
                    || !same_capture
                    || !receipt
                        .bindings
                        .iter()
                        .map(|binding| &binding.requirement_key)
                        .eq(requirements)
                {
                    return Err(
                        sdable_core::evidence::EvidenceError::CommandPayloadMismatch(
                            command.into(),
                        )
                        .into_admission_input(),
                    );
                }
                Ok(Some(receipt.evidence))
            })
        })
    }

    pub(crate) fn admit_capture_evidence(
        &self,
        request: CaptureEvidenceAdmission,
    ) -> Result<EvidenceRecord, ErrorInput> {
        let CaptureEvidenceAdmission {
            project,
            change,
            attempt,
            session,
            material_basis,
            capture_id,
            summary,
            content,
            bindings,
            command,
        } = request;
        let summary =
            sdable_core::evidence::normalize_summary(&summary).map_err(ErrorInput::source)?;
        let id = ActionExecutionId::from(format!("human-evidence-admission:{command}"));
        let definition = ActionDefinition::registered(ActionKey::AdmitEvidence);
        let now = crate::control_plane::now_ms()?;
        let action = ActionExecution {
            id: id.clone(),
            project_id: project.clone(),
            change_id: Some(change.clone()),
            attempt_id: Some(attempt.clone()),
            session_id: Some(session),
            domain: definition.domain,
            actor: ActionActor::Human,
            kind: definition.key,
            title: definition.title.into(),
            presentation: definition.presentation,
            status: ActionStatus::Completed,
            started_at_ms: now,
            updated_at_ms: now,
            deadline_at_ms: now,
            objective: None,
            trigger: None,
            supersedes_execution_id: None,
            material_basis: Some(material_basis.clone()),
            configuration_basis: None,
            result_reason: None,
            result_source_turn_id: None,
            source_command_id: Some(command.clone()),
            confirmation_basis: None,
            steps: definition
                .steps
                .iter()
                .map(|key| ActionStep {
                    key: (*key).into(),
                    depends_on: Some(Vec::new()),
                    status: ActionStepStatus::Completed,
                    detail: Some(capture_id.clone()),
                    ..Default::default()
                })
                .collect(),
            outputs: Vec::new(),
            blocker: None,
            next_action: None,
            error_code: None,
            recoverable: false,
            result_summary: None,
            projection_revision: None,
            revision: 0,
        };
        self.authority.write_owned(&project, |authority| {
            authority
                .submit_evidence(
                    &project,
                    &change,
                    &attempt,
                    None,
                    EvidenceInput {
                        kind: EvidenceKind::Image,
                        summary,
                        content,
                    },
                    bindings,
                    material_basis,
                    EvidenceProvenance {
                        source: EvidenceSource::HumanAdmission,
                        source_action_execution: Some(id),
                    },
                    command,
                    Some(action),
                )
                .map(|submission| submission.evidence)
        })
    }
}

#[cfg(test)]
mod tests;
