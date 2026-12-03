use super::super::review::{ReviewComments, ReviewDraft};
use super::*;
use crate::{action::ActionStore, error::ErrorInput, work_round::RoundStore};
impl AuthorityRepository {
    pub fn set_draft_observation(
        &mut self,
        project_id: &ProjectId,
        change_id: &ChangeId,
        ref_name: String,
        commit: String,
    ) -> Result<ChangeRecord, ErrorInput> {
        self.update_change(project_id, change_id, &[], &[], |store| {
            store
                .set_draft_observation(project_id, change_id, ref_name, commit)
                .map_err(ErrorInput::from)
        })
        .map_err(ErrorInput::from)
    }
    pub fn update_change_draft(
        &mut self,
        project_id: &ProjectId,
        change_id: &ChangeId,
        command_id: CommandId,
        expected_revision: Revision,
        title: String,
        description: String,
        spec_keys: Vec<String>,
        requirement_keys: Vec<String>,
        principle_keys: Vec<String>,
        destination_ref: Option<String>,
    ) -> Result<ChangeRecord, ErrorInput> {
        self.update_change(project_id, change_id, &[command_id.clone()], &[], |store| {
            store
                .update_change_draft(
                    project_id,
                    change_id,
                    command_id,
                    expected_revision,
                    title,
                    description,
                    spec_keys,
                    requirement_keys,
                    principle_keys,
                    destination_ref,
                )
                .map_err(ErrorInput::from)
        })
        .map_err(ErrorInput::from)
    }
    pub fn record_definition(
        &mut self,
        project_id: &ProjectId,
        change_id: &ChangeId,
        command_id: CommandId,
        expected_revision: Revision,
        base_ref: String,
        base_head: String,
        fingerprint: String,
        documents: DefinitionDocuments,
        spec_impacts: Vec<SpecImpact>,
        requirements: Vec<RequirementDefinition>,
    ) -> Result<ChangeRecord, ErrorInput> {
        self.update_change(project_id, change_id, &[command_id.clone()], &[], |store| {
            store
                .record_definition(
                    project_id,
                    change_id,
                    command_id,
                    expected_revision,
                    base_ref,
                    base_head,
                    fingerprint,
                    documents,
                    spec_impacts,
                    requirements,
                )
                .map_err(ErrorInput::from)
        })
        .map_err(ErrorInput::from)
    }
    pub fn add_draft_requirement(
        &mut self,
        project_id: &ProjectId,
        change_id: &ChangeId,
        command_id: CommandId,
        expected_revision: Revision,
        definition: RequirementDefinition,
    ) -> Result<ChangeRecord, ErrorInput> {
        self.update_change(project_id, change_id, &[command_id.clone()], &[], |store| {
            store
                .add_draft_requirement(
                    project_id,
                    change_id,
                    command_id,
                    expected_revision,
                    definition,
                )
                .map_err(ErrorInput::from)
        })
        .map_err(ErrorInput::from)
    }
    pub fn remove_draft_requirement(
        &mut self,
        project_id: &ProjectId,
        change_id: &ChangeId,
        command_id: CommandId,
        expected_revision: Revision,
        requirement_id: &RequirementId,
    ) -> Result<ChangeRecord, ErrorInput> {
        self.update_change(project_id, change_id, &[command_id.clone()], &[], |store| {
            store
                .remove_draft_requirement(
                    project_id,
                    change_id,
                    command_id,
                    expected_revision,
                    requirement_id,
                )
                .map_err(ErrorInput::from)
        })
        .map_err(ErrorInput::from)
    }
    pub fn set_context_changes(
        &mut self,
        project_id: &ProjectId,
        change_id: &ChangeId,
        command_id: CommandId,
        expected_revision: Revision,
        context_change_ids: Vec<ChangeId>,
    ) -> Result<ChangeRecord, ErrorInput> {
        self.update_change(
            project_id,
            change_id,
            &[command_id.clone()],
            &context_change_ids.clone(),
            |store| {
                store
                    .set_context_changes(
                        project_id,
                        change_id,
                        command_id,
                        expected_revision,
                        context_change_ids,
                    )
                    .map_err(ErrorInput::from)
            },
        )
        .map_err(ErrorInput::from)
    }
    pub fn freeze_change(
        &mut self,
        project_id: &ProjectId,
        change_id: &ChangeId,
        command_id: CommandId,
        expected_revision: Revision,
        destination_ref: String,
        destination_head: String,
        semantic_fingerprint: String,
        effective_principle_keys: Vec<String>,
    ) -> Result<ChangeRecord, ErrorInput> {
        self.update_change(project_id, change_id, &[command_id.clone()], &[], |store| {
            store
                .freeze_change(
                    project_id,
                    change_id,
                    command_id,
                    expected_revision,
                    destination_ref,
                    destination_head,
                    semantic_fingerprint,
                    effective_principle_keys,
                )
                .map_err(ErrorInput::from)
        })
        .map_err(ErrorInput::from)
    }
    pub fn begin_running_with_basis(
        &mut self,
        project_id: &ProjectId,
        change_id: &ChangeId,
        command_id: CommandId,
        expected_revision: Revision,
        attempt_id: AttemptId,
        workspace_id: WorkspaceId,
        destination_ref: String,
        destination_head: String,
        semantic_fingerprint: String,
        effective_principle_keys: Vec<String>,
    ) -> Result<ChangeRecord, ErrorInput> {
        self.update_change(project_id, change_id, &[command_id.clone()], &[], |store| {
            store
                .begin_running_with_basis(
                    project_id,
                    change_id,
                    command_id,
                    expected_revision,
                    attempt_id,
                    workspace_id,
                    destination_ref,
                    destination_head,
                    semantic_fingerprint,
                    effective_principle_keys,
                )
                .map_err(ErrorInput::from)
        })
        .map_err(ErrorInput::from)
    }
    pub fn discard_draft_preparation(
        &mut self,
        project_id: &ProjectId,
        change_id: &ChangeId,
    ) -> Result<ChangeRecord, ErrorInput> {
        self.update_change(project_id, change_id, &[], &[], |store| {
            store
                .discard_draft_preparation(project_id, change_id)
                .map_err(ErrorInput::from)
        })
        .map_err(ErrorInput::from)
    }
    pub fn begin_running(
        &mut self,
        project_id: &ProjectId,
        change_id: &ChangeId,
        command_id: CommandId,
        expected_revision: Revision,
    ) -> Result<ChangeRecord, ErrorInput> {
        self.update_change(project_id, change_id, &[command_id.clone()], &[], |store| {
            store
                .begin_running(project_id, change_id, command_id, expected_revision)
                .map_err(ErrorInput::from)
        })
        .map_err(ErrorInput::from)
    }
    pub fn stop_change(
        &mut self,
        project_id: &ProjectId,
        change_id: &ChangeId,
        command_id: CommandId,
        expected_revision: Revision,
    ) -> Result<ChangeRecord, ErrorInput> {
        let mut transaction =
            self.begin_change(project_id, change_id, &[command_id.clone()], &[])?;
        let (change, _) =
            transaction.stop_change(project_id, change_id, command_id, expected_revision)?;
        transaction.commit()?;
        Ok(change)
    }

    pub fn resume_change(
        &mut self,
        project_id: &ProjectId,
        change_id: &ChangeId,
        command_id: CommandId,
        expected_revision: Revision,
    ) -> Result<ChangeRecord, ErrorInput> {
        self.update_change(project_id, change_id, &[command_id.clone()], &[], |store| {
            store
                .resume_change(project_id, change_id, command_id, expected_revision)
                .map_err(ErrorInput::from)
        })
        .map_err(ErrorInput::from)
    }
    pub fn reserve_attempt(
        &mut self,
        project_id: &ProjectId,
        change_id: &ChangeId,
        command_id: CommandId,
        expected_revision: Revision,
        attempt_id: AttemptId,
        target_ref: String,
        workspace_id: WorkspaceId,
    ) -> Result<AttemptRecord, ErrorInput> {
        self.update_change(project_id, change_id, &[command_id.clone()], &[], |store| {
            store
                .reserve_attempt(
                    project_id,
                    change_id,
                    command_id,
                    expected_revision,
                    attempt_id,
                    target_ref,
                    workspace_id,
                )
                .map_err(ErrorInput::from)
        })
        .map_err(ErrorInput::from)
    }
    pub fn form_ready(
        &mut self,
        project_id: &ProjectId,
        change_id: &ChangeId,
        command_id: CommandId,
        expected_revision: Revision,
        attempt_id: AttemptId,
        candidate_basis: String,
        candidate_id: &crate::candidate::CandidateId,
        ready_request_id: &str,
        current_input: &crate::evidence::review::ReviewInput,
    ) -> Result<ChangeRecord, ErrorInput> {
        let mut transaction = self.begin_change(
            project_id,
            change_id,
            std::slice::from_ref(&command_id),
            &[],
        )?;
        let candidates = transaction.candidates_for_change(change_id)?;
        let evidence = transaction.evidence_for_change(change_id)?;
        let ready = transaction.edit_domains(
            change_id,
            |store, (actions, rounds): &mut (ActionStore, RoundStore)| {
                let ready = store
                    .form_ready(
                        project_id,
                        change_id,
                        command_id,
                        expected_revision,
                        attempt_id,
                        candidate_basis,
                        candidate_id,
                        ready_request_id,
                        &candidates,
                        &evidence,
                        actions,
                        current_input,
                    )
                    .map_err(ErrorInput::from)?;
                let candidate = candidates
                    .candidate(candidate_id)
                    .ok_or("Selected Candidate disappeared")?;
                let review = evidence
                    .review_for_session(
                        &candidate
                            .review_basis
                            .as_ref()
                            .ok_or("Candidate review basis disappeared")?
                            .review_session_id,
                    )
                    .ok_or("Candidate review disappeared")?;
                let submission = actions.complete_formed_ready(
                    &ready,
                    ready_request_id,
                    review,
                    ready.stage_entered_at_ms.unwrap_or_default(),
                )?;
                crate::action::ActionStore::close_round_for_submission(
                    rounds,
                    &submission,
                    crate::work_round::WorkRoundOutcome::Ready,
                    ready
                        .stage_entered_at_ms
                        .unwrap_or(submission.updated_at_ms),
                );
                Ok(ready)
            },
        )?;
        transaction.commit()?;
        Ok(ready)
    }
    pub fn commit_rework(
        &mut self,
        project: &ProjectId,
        id: &ChangeId,
        command: CommandId,
        revision: Revision,
    ) -> Result<ChangeRecord, ErrorInput> {
        self.update_change(project, id, &[command.clone()], &[], |store| {
            store
                .commit_rework(project, id, command, revision)
                .map_err(ErrorInput::from)
        })
        .map_err(ErrorInput::from)
    }

    pub fn save_review_draft(
        &mut self,
        project: &ProjectId,
        id: &ChangeId,
        candidate: &str,
        expected_draft_version: Revision,
        comments: ReviewComments,
        command: CommandId,
    ) -> Result<ReviewDraft, ErrorInput> {
        self.update_change(project, id, &[command.clone()], &[], |store| {
            store.save_review_draft(
                project,
                id,
                candidate,
                expected_draft_version,
                comments,
                command,
            )
        })
    }
    pub fn prepare_accept_finalization(
        &mut self,
        project: &ProjectId,
        id: &ChangeId,
        lease: &WriterLease,
    ) -> Result<AcceptProgress, ErrorInput> {
        self.update_change(project, id, &[], &[], |store| {
            store
                .prepare_accept_finalization(project, id, lease)
                .map_err(ErrorInput::from)
        })
        .map_err(ErrorInput::from)
    }
    pub fn complete_accept_finalization(
        &mut self,
        project: &ProjectId,
        id: &ChangeId,
        lease: &WriterLease,
    ) -> Result<AcceptProgress, ErrorInput> {
        self.update_change(project, id, &[], &[], |store| {
            store
                .complete_accept_finalization(project, id, lease)
                .map_err(ErrorInput::from)
        })
        .map_err(ErrorInput::from)
    }
    pub fn prepare_change_effect(
        &mut self,
        command_id: CommandId,
        lease: &WriterLease,
        change_id: &ChangeId,
        description: String,
    ) -> Result<EffectReceipt, ErrorInput> {
        self.update_change(
            &lease.project_id,
            change_id,
            &[command_id.clone()],
            &[],
            |store| {
                store
                    .prepare_change_effect(command_id, lease, change_id, description)
                    .map_err(ErrorInput::from)
            },
        )
        .map_err(ErrorInput::from)
    }
}
