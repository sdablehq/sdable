use super::*;
use sdable_core::error::ErrorInput;
use sdable_core::{
    authority::AuthorityError, change_read_projection::ChangeReadProjection,
    change_runtime::ChangeRuntime,
};

fn review_input_from_snapshot(
    authority: &sdable_core::authority::AuthorityStore,
    evidence: &EvidenceStore,
    change: &sdable_core::authority::ChangeRecord,
    basis: &str,
    candidate_message: Option<String>,
) -> Result<sdable_core::evidence::review::ReviewInput, ErrorInput> {
    let attempt = change
        .attempt_id
        .as_ref()
        .ok_or("Review requires a current Attempt")?;
    let mut input = evidence.review_input(
        &change.project_id,
        &change.id,
        attempt,
        basis,
        change.requirements.clone(),
        change
            .frozen_definition
            .as_ref()
            .ok_or("Review requires a frozen Definition")?
            .revision,
    );
    input.human_review = authority.latest_rework_review(&change.id).cloned();
    input.commit_message = candidate_message;
    Ok(input)
}

impl ChangeController {
    pub(crate) fn current_review_input(
        &self,
        project: &ProjectId,
        change: &ChangeId,
        basis: &str,
    ) -> Result<sdable_core::evidence::review::ReviewInput, ErrorInput> {
        self.current_review_input_with_owner(project, change, basis, None)
    }
    pub(crate) fn current_review_input_with_continuation(
        &self,
        project: &ProjectId,
        change: &ChangeId,
        basis: &str,
        permit: &crate::control_plane::project_handle::ProjectContinuation,
    ) -> Result<sdable_core::evidence::review::ReviewInput, ErrorInput> {
        self.current_review_input_with_owner(project, change, basis, Some(permit))
    }
    fn current_review_input_with_owner(
        &self,
        project: &ProjectId,
        change: &ChangeId,
        basis: &str,
        permit: Option<&crate::control_plane::project_handle::ProjectContinuation>,
    ) -> Result<sdable_core::evidence::review::ReviewInput, ErrorInput> {
        let read = |repository: &sdable_core::authority_storage::AuthorityRepository| {
            repository.with_read_snapshot(|repository| {
                let authority = repository.authority_for_change(project, change)?;
                let record = authority
                    .changes()
                    .find(|record| &record.id == change && &record.project_id == project)
                    .ok_or_else(|| AuthorityError::ChangeNotFound(change.clone()))?;
                let message = if record.stage == sdable_core::authority::Stage::Ready {
                    let actions = repository.actions_for_change(project, change)?;
                    let candidates = repository.candidates_for_change(project, change)?;
                    let (request, _) = sdable_core::rework_context::successful_ready_candidate(
                        &actions,
                        &candidates,
                        record,
                        &authority,
                    )
                    .map_err(ErrorInput::source)?
                    .ok_or("Ready has no identifiable original successful request and Candidate")?;
                    request.commit_message
                } else {
                    None
                };
                let evidence = repository.evidence_for_change(project, change)?;
                review_input_from_snapshot(&authority, &evidence, record, basis, message)
            })
        };
        match permit {
            Some(permit) => self
                .authority
                .read_owned_continuation(project, permit, read),
            None => self.authority.read_owned(project, read),
        }
    }

    pub(crate) fn request_review_input(
        &self,
        project: &ProjectId,
        change: &ChangeId,
        basis: &str,
    ) -> Result<sdable_core::evidence::review::ReviewInput, ErrorInput> {
        self.authority.read_owned(project, |repository| {
            repository.with_read_snapshot(|repository| {
                let authority = repository.authority_for_change(project, change)?;
                let record = authority
                    .changes()
                    .find(|record| &record.id == change && &record.project_id == project)
                    .ok_or_else(|| AuthorityError::ChangeNotFound(change.clone()))?;
                let evidence = repository.evidence_for_change(project, change)?;
                review_input_from_snapshot(&authority, &evidence, record, basis, None)
            })
        })
    }

    pub(crate) fn ready_presented_basis(
        authority: &sdable_core::authority::AuthorityStore,
        actions: &ActionStore,
        evidence: &EvidenceStore,
        candidates: &CandidateStore,
        change: &sdable_core::authority::ChangeRecord,
        input: &sdable_core::evidence::review::ReviewInput,
    ) -> Result<Option<sdable_core::acceptance::AcceptPresentedBasis>, ErrorInput> {
        let Some((_, candidate)) = sdable_core::rework_context::successful_ready_candidate(
            actions, candidates, change, authority,
        )
        .map_err(ErrorInput::source)?
        else {
            return Ok(None);
        };
        sdable_core::acceptance::AcceptPresentedBasis::for_current(
            &candidate, evidence, actions, input,
        )
        .map(Some)
        .map_err(ErrorInput::from)
    }

    pub(crate) fn operation_runtime(
        &self,
        project: &ProjectId,
        change: &ChangeId,
        continuation: Option<&crate::control_plane::project_handle::ProjectContinuation>,
    ) -> Result<ChangeRuntime, ErrorInput> {
        let read = |repository: &sdable_core::authority_storage::AuthorityRepository| {
            repository.with_read_snapshot(|repository| {
                let (authority, actions) = repository.change_detail_snapshot(project, change)?;
                if repository.has_pending_change_commit(project, change)? {
                    return Err(AuthorityError::Persistence(
                        "Change has an incomplete durable commit; retry its operation to recover"
                            .into(),
                    )
                    .into());
                }
                let record = authority
                    .changes()
                    .find(|record| &record.id == change)
                    .cloned()
                    .ok_or_else(|| AuthorityError::ChangeNotFound(change.clone()))?;
                let sessions =
                    crate::commands::work_round::change_operation_activity_in(repository, &record)?;
                Ok(ChangeRuntime::build_with_session_projection(
                    record,
                    &authority,
                    sessions,
                    &actions,
                    &Default::default(),
                    &Default::default(),
                    &Default::default(),
                ))
            })
        };
        match continuation {
            Some(permit) => self
                .authority
                .read_owned_continuation(project, permit, read),
            None => self.authority.read_owned(project, read),
        }
    }

    pub(crate) fn agent_context_runtime(
        &self,
        work: crate::commands::work_round::CoordinatorRead<'_>,
        project: &ProjectId,
        change: &ChangeId,
    ) -> Result<ChangeRuntime, ErrorInput> {
        self.context_runtime(project, change, Some(work))
    }

    pub(crate) fn current_runtime_for_context(
        &self,
        project: &ProjectId,
        change: &ChangeId,
    ) -> Result<ChangeRuntime, ErrorInput> {
        self.context_runtime(project, change, None)
    }

    fn context_runtime(
        &self,
        project: &ProjectId,
        change: &ChangeId,
        work: Option<crate::commands::work_round::CoordinatorRead<'_>>,
    ) -> Result<ChangeRuntime, ErrorInput> {
        self.authority.read_owned(project, |repository| {
            repository.with_read_snapshot(|repository| {
                let (authority, actions) = if work.is_some() {
                    (
                        repository.authority_for_change(project, change)?,
                        repository.actions_for_change(project, change)?,
                    )
                } else {
                    repository.discussion_context_snapshot(project, change)?
                };
                let record = authority
                    .changes()
                    .find(|record| &record.id == change)
                    .cloned()
                    .ok_or_else(|| AuthorityError::ChangeNotFound(change.clone()))?;
                let has_pending_commit = if work.is_some() {
                    actions.has_pending_commit(project, change)
                } else {
                    repository.has_pending_change_commit(project, change)?
                };
                if has_pending_commit {
                    return Err(AuthorityError::Persistence(
                        "Change has an incomplete durable commit; retry its operation to recover"
                            .into(),
                    )
                    .into());
                }
                let (evidence, candidates, activity) = if let Some(work) = work {
                    (
                        repository.evidence_for_change(project, change)?,
                        repository.candidates_for_change(project, change)?,
                        work.change_presentation(repository, &record)?,
                    )
                } else {
                    authority.human_decisions(&record, &actions)?;
                    (
                        EvidenceStore::default(),
                        CandidateStore::default(),
                        sdable_core::change_runtime::ChangeRuntimeSessions::from_activity(
                            false,
                            Vec::new(),
                        ),
                    )
                };
                Ok(ChangeRuntime::build_with_session_projection(
                    record,
                    &authority,
                    activity,
                    &actions,
                    &evidence,
                    &candidates,
                    &Default::default(),
                ))
            })
        })
    }

    pub(crate) fn change_detail_ordered(
        &self,
        work: crate::commands::work_round::CoordinatorRead<'_>,
        project: &ProjectId,
        change: &ChangeId,
        order: &std::sync::atomic::AtomicU64,
    ) -> Result<(ChangeRuntime, ActionStore, u64), ErrorInput> {
        self.authority
            .read_owned_ordered(project, order, |repository, revision| {
                let (authority, actions) = repository.change_detail_snapshot(project, change)?;
                let record = authority
                    .changes()
                    .find(|record| &record.id == change)
                    .cloned()
                    .ok_or_else(|| AuthorityError::ChangeNotFound(change.clone()))?;
                let activity = work.change_presentation(repository, &record)?;
                let runtime = ChangeRuntime::build_with_session_projection(
                    record,
                    &authority,
                    activity,
                    &actions,
                    &Default::default(),
                    &Default::default(),
                    &Default::default(),
                );
                Ok((runtime, actions, revision))
            })
    }

    pub(crate) fn change_verification(
        &self,
        project: &ProjectId,
        change: &ChangeId,
        expected_revision: u64,
    ) -> Result<
        (
            ChangeReadProjection,
            Option<sdable_core::error::ScopedError>,
        ),
        ErrorInput,
    > {
        self.authority.read_owned(project, |repository| {
            let (authority, work) =
                repository.change_verification_snapshot(project, change, expected_revision)?;
            let record = authority
                .changes()
                .find(|record| &record.id == change)
                .cloned()
                .ok_or_else(|| AuthorityError::ChangeNotFound(change.clone()))?;
            let runtime = ChangeRuntime::build_with_session_projection(
                record,
                &authority,
                sdable_core::change_runtime::ChangeRuntimeSessions::from_activity(
                    false,
                    Vec::new(),
                ),
                &work.actions,
                &work.evidence,
                &work.candidates,
                &Default::default(),
            );
            Ok(work.read_recorded_projection(&runtime, &authority))
        })
    }
    pub(crate) fn action_project(
        &self,
        id: &sdable_core::action::ActionExecutionId,
    ) -> Result<ProjectId, ErrorInput> {
        let mut owner = None;
        for project in self.authority.active_projects()? {
            let actions =
                self.action_snapshot(&project, &ActionReadScope::Execution(id.clone()))?;
            let found = actions.execution(id).is_some()
                || actions
                    .pending_commits()
                    .iter()
                    .any(|commit| &commit.execution.id == id);
            if found {
                if owner.is_some() {
                    return Err("Action identity is ambiguous across Project databases".into());
                }
                owner = Some(project);
            }
        }
        owner.ok_or_else(|| "Action has no activated Project owner".into())
    }
    pub(crate) fn action_receipts(
        &self,
        project: &ProjectId,
        id: &sdable_core::action::ActionExecutionId,
    ) -> Result<ActionStore, ErrorInput> {
        self.persisted_action_snapshot(project, &ActionReadScope::Execution(id.clone()))
    }


    #[cfg(test)]
    pub(crate) fn project_actions(&self, project: &ProjectId) -> Result<ActionStore, ErrorInput> {
        self.authority
            .read_owned(project, |repo| Ok(repo.project_actions(project)?))
    }

    #[cfg(test)]
    pub(crate) fn read_fixture_domains(
        &self,
        project: &ProjectId,
        selection: &sdable_core::work_storage::FixtureSelection,
    ) -> Result<FixtureDomains, ErrorInput> {
        self.authority.read_owned(project, |repo| {
            Ok(repo.read_fixture_domains(project, selection)?)
        })
    }

    pub(crate) fn persisted_action_snapshot(
        &self,
        project: &ProjectId,
        scope: &ActionReadScope,
    ) -> Result<ActionStore, ErrorInput> {
        self.persisted_action_snapshot_with_recovery(project, scope, None)
    }
    pub(in crate::control_plane) fn persisted_action_snapshot_with_recovery(
        &self,
        project: &ProjectId,
        scope: &ActionReadScope,
        recovery: Option<&std::sync::Arc<crate::control_plane::project_handle::ProjectLifecycle>>,
    ) -> Result<ActionStore, ErrorInput> {
        let read = |repository: &sdable_core::authority_storage::AuthorityRepository| {
            scope.read(repository, project)
        };
        match recovery {
            Some(recovery) => self.authority.read_owned_recovery(project, recovery, read),
            None => self.authority.read_owned(project, read),
        }
    }
    pub(crate) fn persisted_action_snapshot_with_continuation(
        &self,
        project: &ProjectId,
        scope: &ActionReadScope,
        permit: &crate::control_plane::project_handle::ProjectContinuation,
    ) -> Result<ActionStore, ErrorInput> {
        self.authority
            .read_owned_continuation(project, permit, |repository| {
                scope.read(repository, project)
            })
    }

    pub(crate) fn action_snapshot(
        &self,
        project: &ProjectId,
        scope: &ActionReadScope,
    ) -> Result<ActionStore, ErrorInput> {
        self.authority.read_owned(project, |authority| {
            authority.with_read_snapshot(|authority| {
                project_accept_actions(authority, project, scope.read(authority, project)?)
            })
        })
    }
    pub(crate) fn evidence_for_change(
        &self,
        project: &ProjectId,
        change: &ChangeId,
    ) -> Result<EvidenceStore, ErrorInput> {
        self.authority.read_owned(project, |repo| {
            Ok(repo.evidence_for_change(project, change)?)
        })
    }

    pub(crate) fn candidates_for_change(
        &self,
        project: &ProjectId,
        change: &ChangeId,
    ) -> Result<CandidateStore, ErrorInput> {
        self.authority.read_owned(project, |repo| {
            Ok(repo.candidates_for_change(project, change)?)
        })
    }

    pub(crate) fn gate_configuration(
        &self,
        project: &ProjectId,
    ) -> Result<CandidateGateStore, ErrorInput> {
        self.authority
            .read_owned(project, |repo| Ok(repo.gate_configuration(project)?))
    }
}

pub(crate) fn project_accept_actions(
    authority: &AuthorityRepository,
    project: &ProjectId,
    mut actions: ActionStore,
) -> Result<ActionStore, ErrorInput> {
    let changes = actions
        .executions_for_project(project)
        .into_iter()
        .filter(|action| {
            action.kind == sdable_core::action::ActionKey::AcceptChange
                && action.status == sdable_core::action::ActionStatus::Active
                && action.source_command_id.is_some()
        })
        .filter_map(|action| action.change_id)
        .collect::<std::collections::BTreeSet<_>>();
    for change in changes {
        if let Some(progress) = authority.accept_progress(&change)? {
            actions.project_accept_progress(&progress);
        }
    }
    Ok(actions)
}
