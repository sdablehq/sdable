use super::*;
use crate::{
    action::{ActionExecution, ActionKey, ActionStatus},
    candidate::CandidateStore,
    candidate_gate::{CandidateGateOutcome, CandidateGateResult, CandidateGateStore},
    error::ErrorInput,
    work_storage::RecordSelection,
};
impl AuthorityRepository {
    pub fn seal_candidate(
        &mut self,
        project: &ProjectId,
        change: &ChangeId,
        attempt: &crate::authority::AttemptId,
        basis: String,
        requirements: Vec<String>,
        review_session_id: &crate::session::SessionId,
        review_input: &crate::evidence::review::ReviewInput,
        request: &crate::action::ready_request::ReadyRequest,
        material: String,
        node_basis: &str,
        command: String,
    ) -> Result<crate::candidate::CandidateRecord, ErrorInput> {
        let mut transaction = self.begin_change(project, change, &[], &[])?;
        transaction.require_registered_workspace_recovery(project, change)?;
        if transaction.has_pending_change_commit(change)? {
            return Err("Change has an incomplete durable commit".into());
        }
        let actions = transaction.action_receipts(&request.execution_id)?;
        let evidence = transaction.evidence_for_change(change)?;
        let gates = transaction.gates_for_change(change)?;
        let candidate =
            transaction.edit_domains(change, |_, candidates: &mut CandidateStore| {
                let gate = gates
                    .gate(project)
                    .map(|gate| gate.bind_runtime(node_basis));
                candidates
                    .seal_exact(
                        project,
                        change,
                        attempt,
                        basis,
                        requirements,
                        &evidence,
                        &actions,
                        request,
                        review_session_id,
                        review_input,
                        material,
                        gate.as_ref(),
                        Some(&gates),
                        command,
                    )
                    .map_err(|error| ErrorInput::source(error.into_scoped()))
            })?;
        transaction.commit()?;
        Ok(candidate)
    }
    pub fn replay_agent_evidence(
        &self,
        project: &ProjectId,
        change: &ChangeId,
        input: &crate::evidence::EvidenceInput,
        bindings: &[crate::evidence::EvidenceBindingInput],
        command: &str,
    ) -> Result<Option<crate::evidence::EvidenceSubmissionResult>, ErrorInput> {
        self.replay_submission(
            project,
            change,
            input.kind,
            &input.content,
            &input.summary,
            None,
            bindings,
            command,
        )
    }
    pub fn replay_snapshot_evidence(
        &self,
        project: &ProjectId,
        change: &ChangeId,
        input: &crate::evidence::EvidenceSnapshot,
        bindings: &[crate::evidence::EvidenceBindingInput],
        command: &str,
    ) -> Result<Option<crate::evidence::EvidenceSubmissionResult>, ErrorInput> {
        self.replay_submission(
            project,
            change,
            input.kind,
            &input.content,
            &input.summary,
            input.origin.as_ref(),
            bindings,
            command,
        )
    }
    #[allow(clippy::too_many_arguments)]
    fn replay_submission(
        &self,
        project: &ProjectId,
        change: &ChangeId,
        kind: crate::evidence::EvidenceKind,
        content: &str,
        summary: &str,
        origin: Option<&crate::evidence::EvidenceOrigin>,
        bindings: &[crate::evidence::EvidenceBindingInput],
        command: &str,
    ) -> Result<Option<crate::evidence::EvidenceSubmissionResult>, ErrorInput> {
        let evidence = self.evidence_for_change(project, change)?;
        let Some(receipt) = evidence.submission_receipt(command) else {
            return Ok(None);
        };
        let summary = crate::evidence::normalize_summary(summary)
            .map_err(crate::evidence::EvidenceError::into_admission_input)?;
        let original: Vec<_> = receipt
            .bindings
            .iter()
            .map(|binding| crate::evidence::EvidenceBindingInput {
                requirement_key: binding.requirement_key.clone(),
                applicability_rationale: binding.applicability_rationale.clone(),
                limitations: binding.limitations.clone(),
            })
            .collect();
        if &receipt.evidence.project_id != project
            || &receipt.evidence.change_id != change
            || receipt.evidence.kind != kind
            || receipt.evidence.content != content
            || receipt.evidence.summary.as_deref() != Some(summary.as_str())
            || receipt.evidence.origin.as_ref() != origin
            || original != bindings
            || receipt.evidence.source != EvidenceSource::AgentReport
            || receipt.evidence.source_action_execution.is_some()
        {
            return Err(
                crate::evidence::EvidenceError::CommandPayloadMismatch(command.into())
                    .into_admission_input(),
            );
        }
        Ok(Some(receipt))
    }
    pub fn replay_referenced_evidence(
        &self,
        project: &ProjectId,
        change: &ChangeId,
        kind: crate::evidence::EvidenceKind,
        reference: &crate::evidence::EvidenceReference,
        summary: &str,
        bindings: &[crate::evidence::EvidenceBindingInput],
        command: &str,
    ) -> Result<Option<crate::evidence::EvidenceSubmissionResult>, ErrorInput> {
        let evidence = self.evidence_for_change(project, change)?;
        let Some(receipt) = evidence.submission_receipt(command) else {
            return Ok(None);
        };
        let summary = crate::evidence::normalize_summary(summary)
            .map_err(crate::evidence::EvidenceError::into_admission_input)?;
        let original: Vec<_> = receipt
            .bindings
            .iter()
            .map(|binding| crate::evidence::EvidenceBindingInput {
                requirement_key: binding.requirement_key.clone(),
                applicability_rationale: binding.applicability_rationale.clone(),
                limitations: binding.limitations.clone(),
            })
            .collect();
        if &receipt.evidence.project_id != project
            || &receipt.evidence.change_id != change
            || receipt.evidence.kind != kind
            || receipt.evidence.summary.as_deref() != Some(summary.as_str())
            || original != bindings
            || receipt.evidence.source != EvidenceSource::AgentReport
            || receipt.evidence.source_action_execution.is_some()
            || !receipt
                .evidence
                .origin
                .as_ref()
                .is_some_and(|origin| reference.matches(origin))
        {
            return Err(
                crate::evidence::EvidenceError::CommandPayloadMismatch(command.into())
                    .into_admission_input(),
            );
        }
        Ok(Some(receipt))
    }
    #[allow(clippy::too_many_arguments)]
    pub fn submit_evidence(
        &mut self,
        project: &ProjectId,
        change: &ChangeId,
        attempt: &AttemptId,
        session: Option<crate::session::SessionId>,
        input: crate::evidence::EvidenceInput,
        bindings: Vec<crate::evidence::EvidenceBindingInput>,
        basis: String,
        provenance: crate::evidence::EvidenceProvenance,
        command: String,
        action: Option<ActionExecution>,
    ) -> Result<crate::evidence::EvidenceSubmissionResult, ErrorInput> {
        self.submit_snapshot(
            project,
            change,
            attempt,
            session,
            input.into(),
            bindings,
            basis,
            provenance,
            command,
            action,
        )
    }
    #[allow(clippy::too_many_arguments)]
    pub fn submit_snapshot(
        &mut self,
        project: &ProjectId,
        change: &ChangeId,
        attempt: &AttemptId,
        session: Option<crate::session::SessionId>,
        input: crate::evidence::EvidenceSnapshot,
        bindings: Vec<crate::evidence::EvidenceBindingInput>,
        basis: String,
        provenance: crate::evidence::EvidenceProvenance,
        command: String,
        action: Option<ActionExecution>,
    ) -> Result<crate::evidence::EvidenceSubmissionResult, ErrorInput> {
        self.edit_change_domains(
            project,
            change,
            &[],
            &[],
            |authority,
             (actions, evidence): &mut (
                crate::action::ActionStore,
                crate::evidence::EvidenceStore,
            )| {
                let current = authority
                    .changes()
                    .find(|record| &record.id == change)
                    .ok_or_else(|| AuthorityError::ChangeNotFound(change.clone()))?;
                if current.attempt_id.as_ref() != Some(attempt)
                    || bindings
                        .iter()
                        .any(|binding| !current.requirement_keys.contains(&binding.requirement_key))
                {
                    return Err(crate::evidence::EvidenceError::EvidenceAuthorityMismatch
                        .into_admission_input());
                }
                if let Some(action) = &action {
                    if action.kind != ActionKey::AdmitEvidence
                        || action.status != ActionStatus::Completed
                        || &action.project_id != project
                        || action.change_id.as_ref() != Some(change)
                        || action.attempt_id.as_ref() != Some(attempt)
                        || action.material_basis.as_ref() != Some(&basis)
                        || provenance.source_action_execution.as_ref() != Some(&action.id)
                    {
                        return Err(crate::action::ActionStoreError::InvalidExecution(
                            "Evidence result does not match its original Action".into(),
                        )
                        .into());
                    }
                } else if provenance.source_action_execution.is_some() {
                    return Err(crate::action::ActionStoreError::InvalidExecution(
                        "Evidence admission requires its Action".into(),
                    )
                    .into());
                }
                let expected_provenance = provenance.clone();
                let result = evidence
                    .submit_snapshot(
                        project, change, attempt, session, input, bindings, basis, provenance,
                        command,
                    )
                    .map_err(crate::evidence::EvidenceError::into_admission_input)?;
                if result.evidence.source != expected_provenance.source
                    || result.evidence.source_action_execution
                        != expected_provenance.source_action_execution
                {
                    return Err(ErrorInput::source(
                        crate::evidence::EvidenceError::EvidenceAuthorityMismatch,
                    ));
                }
                if let Some(action) = action {
                    if let Some(prior) = actions.execution(&action.id) {
                        let mut replay = action.clone();
                        replay.revision = prior.revision;
                        replay.started_at_ms = prior.started_at_ms;
                        replay.updated_at_ms = prior.updated_at_ms;
                        replay.deadline_at_ms = prior.deadline_at_ms;
                        if serde_json::to_value(prior)? != serde_json::to_value(&replay)? {
                            return Err(crate::action::ActionStoreError::InvalidExecution(
                                "Evidence Action conflicts with committed result".into(),
                            )
                            .into());
                        }
                    } else {
                        actions.put(action)?;
                    }
                }
                Ok(result)
            },
        )
    }
    #[allow(clippy::too_many_arguments)]
    pub fn bind_evidence(
        &mut self,
        project: &ProjectId,
        change: &ChangeId,
        attempt: &AttemptId,
        evidence: &crate::evidence::EvidenceId,
        bindings: Vec<crate::evidence::EvidenceBindingInput>,
        basis: String,
        provenance: crate::evidence::EvidenceProvenance,
        command: String,
    ) -> Result<Vec<crate::evidence::EvidenceBinding>, ErrorInput> {
        self.edit_change_domains(
            project,
            change,
            &[],
            &[],
            |authority,
             (actions, evidence_store): &mut (
                crate::action::ActionStore,
                crate::evidence::EvidenceStore,
            )| {
                let current = authority
                    .changes()
                    .find(|record| &record.id == change)
                    .ok_or_else(|| AuthorityError::ChangeNotFound(change.clone()))?;
                if current.attempt_id.as_ref() != Some(attempt)
                    || bindings
                        .iter()
                        .any(|binding| !current.requirement_keys.contains(&binding.requirement_key))
                {
                    return Err(crate::evidence::EvidenceError::EvidenceAuthorityMismatch
                        .into_admission_input());
                }
                if let Some(id) = &provenance.source_action_execution {
                    let action = actions
                        .execution(id)
                        .ok_or_else(|| crate::action::ActionStoreError::NotFound(id.clone()))?;
                    if action.kind != ActionKey::AdmitEvidence
                        || action.status != ActionStatus::Completed
                        || &action.project_id != project
                        || action.change_id.as_ref() != Some(change)
                        || action.attempt_id.as_ref() != Some(attempt)
                        || action.material_basis.as_ref() != Some(&basis)
                    {
                        return Err(ErrorInput::source(
                            crate::evidence::EvidenceError::EvidenceAuthorityMismatch,
                        ));
                    }
                }
                evidence_store
                    .bind_evidence(
                        project, change, attempt, evidence, bindings, basis, provenance, command,
                    )
                    .map_err(crate::evidence::EvidenceError::into_admission_input)
            },
        )
    }
    pub fn commit_gate_result(
        &mut self,
        action: ActionExecution,
        result: CandidateGateResult,
    ) -> Result<ActionExecution, ErrorInput> {
        let project = action.project_id.clone();
        let change = action
            .change_id
            .clone()
            .ok_or("Gate Action requires a Change")?;
        if action.kind != ActionKey::VerifyCandidate
            || action.status == ActionStatus::Active
            || action.id != result.action_execution_id
            || action.project_id != result.project_id
            || action.change_id.as_ref() != Some(&result.change_id)
            || action.attempt_id.as_ref() != Some(&result.attempt_id)
            || action.material_basis.as_ref() != Some(&result.material_basis)
            || action.configuration_basis.as_ref() != Some(&result.configuration_basis)
            || action.result_reason != result.reason
            || match result.outcome {
                CandidateGateOutcome::Succeeded => action.status != ActionStatus::Completed,
                CandidateGateOutcome::Failed => !matches!(
                    action.status,
                    ActionStatus::NeedsInput | ActionStatus::Failed
                ),
                CandidateGateOutcome::Interrupted => action.status != ActionStatus::Cancelled,
            }
        {
            return Err(crate::action::ActionStoreError::InvalidExecution(
                "Gate result does not match its Action".into(),
            )
            .into());
        }
        self.edit_domains(
            &project,
            &RecordSelection::Change(change),
            |(actions, gates): &mut (
                crate::action::ActionStore,
                crate::candidate_gate::CandidateGateStore,
            )| {
                if !record_gate_once(gates, result)? {
                    let prior = actions.execution(&action.id).cloned().ok_or_else(|| {
                        crate::action::ActionStoreError::NotFound(action.id.clone())
                    })?;
                    let mut replay = action.clone();
                    replay.revision = prior.revision;
                    replay.updated_at_ms = prior.updated_at_ms;
                    if serde_json::to_value(&prior)? != serde_json::to_value(&replay)? {
                        return Err(crate::action::ActionStoreError::InvalidExecution(
                            "Gate Action conflicts with committed result".into(),
                        )
                        .into());
                    }
                    return Ok(prior);
                }
                let current = actions
                    .execution(&action.id)
                    .ok_or_else(|| crate::action::ActionStoreError::NotFound(action.id.clone()))?;
                if current.revision != action.revision {
                    return Err(crate::action::ActionStoreError::StaleRevision {
                        expected: action.revision,
                        actual: current.revision,
                    }
                    .into());
                }
                if current.kind != action.kind
                    || current.project_id != action.project_id
                    || current.change_id != action.change_id
                    || current.attempt_id != action.attempt_id
                    || current.material_basis != action.material_basis
                    || current.configuration_basis != action.configuration_basis
                    || current.status != ActionStatus::Active
                {
                    return Err(crate::action::ActionStoreError::InvalidExecution(
                        "Gate result lost its admitted Action basis".into(),
                    )
                    .into());
                }
                actions.put(action).map_err(ErrorInput::source)
            },
        )
    }
}
pub(super) fn record_gate_once(
    gates: &mut CandidateGateStore,
    result: CandidateGateResult,
) -> Result<bool, ErrorInput> {
    if let Some(prior) = gates
        .results_for_change(&result.project_id, &result.change_id)
        .iter()
        .find(|prior| prior.action_execution_id == result.action_execution_id)
    {
        return if prior == &result {
            Ok(false)
        } else {
            Err(crate::action::ActionStoreError::InvalidExecution(
                "Gate result conflicts with committed execution".into(),
            )
            .into())
        };
    }
    gates.record(result);
    Ok(true)
}

impl AuthorityRepository {
    #[allow(clippy::too_many_arguments)]
    pub fn submit_capture_evidence(
        &mut self,
        project: &ProjectId,
        change: &ChangeId,
        attempt: &AttemptId,
        observer: Option<crate::session::SessionId>,
        capture: &crate::runtime::PreviewCapture,
        image_reference: &str,
        summary: &str,
        bindings: Vec<crate::evidence::EvidenceBindingInput>,
        basis: &str,
        command: &str,
        read_basis: impl FnOnce(&ChangeRecord) -> Result<String, ErrorInput>,
    ) -> Result<
        (
            crate::evidence::EvidenceSubmissionResult,
            crate::evidence::EvidenceSubmissionResult,
        ),
        ErrorInput,
    > {
        let observed = self.change(project, change)?;
        if observed.attempt_id.as_ref() != Some(attempt)
            || capture.verification_basis.as_deref() != Some(basis)
        {
            return Err(ErrorInput::source(
                crate::evidence::EvidenceError::EvidenceAuthorityMismatch,
            ));
        }
        let observed_basis = read_basis(&observed)?;
        self.edit_change_domains(
            project,
            change,
            &[],
            &[],
            |authority, evidence: &mut crate::evidence::EvidenceStore| {
                let current = authority
                    .changes()
                    .find(|record| &record.id == change)
                    .ok_or_else(|| AuthorityError::ChangeNotFound(change.clone()))?;
                if current != &observed
                    || current.attempt_id.as_ref() != Some(attempt)
                    || capture.verification_basis.as_deref() != Some(basis)
                    || observed_basis != basis
                    || bindings
                        .iter()
                        .any(|binding| !current.requirement_keys.contains(&binding.requirement_key))
                {
                    return Err(ErrorInput::source(
                        crate::evidence::EvidenceError::EvidenceAuthorityMismatch,
                    ));
                }
                submit_pair(
                    evidence,
                    project,
                    change,
                    attempt,
                    observer,
                    capture,
                    image_reference,
                    summary,
                    bindings,
                    basis,
                    command,
                )
            },
        )
    }
    pub(crate) fn fail_evidence_review(
        &mut self,
        project: &ProjectId,
        change: &ChangeId,
        session: &crate::session::SessionId,
        primary: &crate::error::ScopedError,
    ) -> Result<(), ErrorInput> {
        self.edit_domains(
            project,
            &RecordSelection::Change(change.clone()),
            |evidence: &mut crate::evidence::EvidenceStore| {
                let review = evidence
                    .review_for_session(session)
                    .ok_or("Review Session is unavailable")?;
                if &review.input.project_id != project || &review.input.change_id != change {
                    return Err(ErrorInput::source(
                        crate::evidence::EvidenceError::EvidenceAuthorityMismatch,
                    ));
                }
                evidence.fail_review_error(session, primary);
                Ok(())
            },
        )
    }
}

use crate::evidence::{EvidenceInput, EvidenceKind, EvidenceProvenance, EvidenceSource};
fn submit_pair(
    store: &mut crate::evidence::EvidenceStore,
    project: &ProjectId,
    change: &crate::authority::ChangeId,
    attempt: &crate::authority::AttemptId,
    observer: Option<crate::session::SessionId>,
    capture: &crate::runtime::PreviewCapture,
    image_reference: &str,
    summary: &str,
    bindings: Vec<crate::evidence::EvidenceBindingInput>,
    basis: &str,
    command: &str,
) -> Result<
    (
        crate::evidence::EvidenceSubmissionResult,
        crate::evidence::EvidenceSubmissionResult,
    ),
    ErrorInput,
> {
    let mut next = store.clone();
    let provenance = || EvidenceProvenance {
        source: EvidenceSource::AgentReport,
        source_action_execution: None,
    };
    let image = next
        .submit_evidence(
            project,
            change,
            attempt,
            observer.clone(),
            EvidenceInput {
                kind: EvidenceKind::Image,
                summary: summary.into(),
                content: image_reference.into(),
            },
            bindings.clone(),
            basis.into(),
            provenance(),
            format!("{command}:image"),
        )
        .map_err(ErrorInput::source)?;
    let facts = next
        .submit_evidence(
            project,
            change,
            attempt,
            observer,
            EvidenceInput {
                kind: EvidenceKind::Text,
                summary: summary.into(),
                content: serde_json::to_string(&serde_json::json!({
                    "capture": capture, "imageEvidenceId": image.evidence.id,
                    "projectId": project, "changeId": change, "attemptId": attempt,
                }))
                .map_err(ErrorInput::source)?,
            },
            bindings,
            basis.into(),
            provenance(),
            format!("{command}:facts"),
        )
        .map_err(ErrorInput::source)?;
    *store = next;
    Ok((image, facts))
}

#[cfg(test)]
mod tests;

#[cfg(feature = "test-support")]
impl AuthorityRepository {
    #[allow(clippy::too_many_arguments)]
    pub fn capture_pair_for_test(
        store: &mut crate::evidence::EvidenceStore,
        project: &ProjectId,
        change: &ChangeId,
        attempt: &AttemptId,
        observer: Option<crate::session::SessionId>,
        capture: &crate::runtime::PreviewCapture,
        image_reference: &str,
        summary: &str,
        bindings: Vec<crate::evidence::EvidenceBindingInput>,
        basis: &str,
        command: &str,
    ) -> Result<
        (
            crate::evidence::EvidenceSubmissionResult,
            crate::evidence::EvidenceSubmissionResult,
        ),
        ErrorInput,
    > {
        submit_pair(
            store,
            project,
            change,
            attempt,
            observer,
            capture,
            image_reference,
            summary,
            bindings,
            basis,
            command,
        )
    }
}
