use super::*;
use crate::commands::work_round::worker_result::{ResultHandedOff, WorkerResultSource};

#[derive(Clone, Debug)]
pub(in crate::commands) struct ReviewAdmissionBasis {
    material_basis: String,
}

impl ReviewAdmissionBasis {
    pub(in crate::commands) fn new(material_basis: String) -> Self {
        Self { material_basis }
    }
}

pub(in crate::commands) struct ChangeAdmissionFacts {
    change: sdable_core::authority::ChangeRecord,
    accept_closing: bool,
}

pub(in crate::commands) trait AgentTurnRegistrationState {
    fn require_turn_admission(
        &self,
        _session: &sdable_core::session::AgentSession,
        _worker_source: Option<&WorkerResultSource>,
    ) -> Result<(), ErrorInput> {
        Ok(())
    }

    fn admit_automatic_turn(
        &self,
        _session: &sdable_core::session::AgentSession,
        _turn: &sdable_core::session::TurnId,
        _previous: &sdable_core::session::SessionStore,
        _next: &sdable_core::session::SessionStore,
        _worker_basis: Option<sdable_core::work_round::WorkerTurnBasis<'_>>,
    ) -> Result<(), ErrorInput> {
        Err("Automatic WorkRound Turn admission is unavailable".into())
    }
    fn workflow_control(
        &self,
        session: &sdable_core::session::AgentSession,
    ) -> Result<Option<sdable_core::work_round::WorkflowControl>, ErrorInput>;
    fn admit_review_continuation(
        &self,
        _session: &sdable_core::session::AgentSession,
        _turn: &sdable_core::session::TurnId,
        _previous: &sdable_core::session::SessionStore,
        _next: &sdable_core::session::SessionStore,
        _basis: Option<&ReviewAdmissionBasis>,
    ) -> Result<(), ErrorInput> {
        Err("Reviewer continuation admission is unavailable".into())
    }
    fn intent_snapshot(
        &self,
        _session: &sdable_core::session::AgentSession,
    ) -> Result<Option<sdable_core::session::IntentPromptSnapshot>, ErrorInput> {
        Ok(None)
    }
    #[cfg(test)]
    fn require_review_request(
        &self,
        session: &sdable_core::session::AgentSession,
        _basis: Option<&ReviewAdmissionBasis>,
        turn: &sdable_core::session::TurnId,
    ) -> Result<(), ErrorInput> {
        let sessions = self.sessions().lock(&session.project_id)?;
        let path = sessions.path().to_path_buf();
        let repository = sdable_core::authority_storage::AuthorityRepository::open_project(
            &path,
            &session.project_id,
        )?;
        let basis = repository
            .evidence_for_change(
                &session.project_id,
                &session.change_id().ok_or("Reviewer has no Change")?.clone(),
            )?
            .review_for_session(&session.id)
            .ok_or("Reviewer has no persisted request binding")?
            .input
            .material_basis
            .clone();
        require_review_dispatch(&repository, session, &basis, turn)
    }
    #[cfg(not(test))]
    fn require_review_request(
        &self,
        session: &sdable_core::session::AgentSession,
        basis: Option<&ReviewAdmissionBasis>,
        turn: &sdable_core::session::TurnId,
    ) -> Result<(), ErrorInput>;
    fn exit(&self) -> &crate::control_plane::exit::ExitCoordinator;
    fn registry(&self) -> &Mutex<ExecutionRegistry>;
    fn require_workspace_writer(&self, workspace: &std::path::Path) -> Result<(), ErrorInput>;
    fn sessions(&self) -> &Arc<agent_runtime::SessionController>;
    fn change_admission(
        &self,
        session: &sdable_core::session::AgentSession,
    ) -> Result<Option<ChangeAdmissionFacts>, ErrorInput> {
        Ok(self.runtime(session)?.map(|runtime| ChangeAdmissionFacts {
            change: runtime.change,
            accept_closing: runtime
                .accept_progress
                .as_ref()
                .is_some_and(|progress| !progress.done && progress.closing.is_some()),
        }))
    }

    fn runtime(
        &self,
        session: &sdable_core::session::AgentSession,
    ) -> Result<Option<sdable_core::change_runtime::ChangeRuntime>, ErrorInput>;
}

impl AgentTurnRegistrationState for RegistryState {
    fn require_turn_admission(
        &self,
        session: &sdable_core::session::AgentSession,
        worker_source: Option<&WorkerResultSource>,
    ) -> Result<(), ErrorInput> {
        if let Some(source) = worker_source
            && source.handed_off(self, session)?
        {
            return Err(ErrorInput::source(ResultHandedOff));
        }
        crate::commands::work_round::require_worker_turn_admission(
            &self.change.authority,
            session,
            worker_source.is_some(),
        )
    }

    fn admit_automatic_turn(
        &self,
        session: &sdable_core::session::AgentSession,
        turn: &sdable_core::session::TurnId,
        previous: &sdable_core::session::SessionStore,
        next: &sdable_core::session::SessionStore,
        worker_basis: Option<sdable_core::work_round::WorkerTurnBasis<'_>>,
    ) -> Result<(), ErrorInput> {
        let handoff_source = self.change
            .authority
            .write_owned(&session.project_id, |repository| {
                crate::commands::work_round::admission::commit_turn(
                    repository, session, turn, previous, next, worker_basis,
                )
            })?;
        if let (Some(source), Some(change)) = (handoff_source, session.change_id()) {
            crate::commands::work_round::publish_round_change(self, &session.project_id, change, &[source], None);
        }
        Ok(())
    }
    fn workflow_control(
        &self,
        session: &sdable_core::session::AgentSession,
    ) -> Result<Option<sdable_core::work_round::WorkflowControl>, ErrorInput> {
        self.change
            .authority
            .read_owned(&session.project_id, |repository| {
                repository.read_workflow_control(
                    &session.project_id,
                    session.change_id().ok_or("Automatic Turn has no Change")?,
                )
            })
    }
    fn require_review_request(
        &self,
        session: &sdable_core::session::AgentSession,
        basis: Option<&ReviewAdmissionBasis>,
        turn: &sdable_core::session::TurnId,
    ) -> Result<(), ErrorInput> {
        let basis = basis.ok_or("Reviewer admission material basis is unavailable")?;
        self.change
            .authority
            .read_owned(&session.project_id, |repository| {
                require_review_dispatch(repository, session, &basis.material_basis, turn)
            })
    }
    fn admit_review_continuation(
        &self,
        session: &sdable_core::session::AgentSession,
        turn: &sdable_core::session::TurnId,
        previous: &sdable_core::session::SessionStore,
        next: &sdable_core::session::SessionStore,
        basis: Option<&ReviewAdmissionBasis>,
    ) -> Result<(), ErrorInput> {
        let basis = basis.ok_or("Reviewer admission material basis is unavailable")?;
        self.change
            .authority
            .write_owned(&session.project_id, |repository| {
                repository.admit_evidence_review_continuation(
                    previous,
                    next,
                    &session.id,
                    turn,
                    &basis.material_basis,
                )
            })
    }
    fn intent_snapshot(
        &self,
        session: &sdable_core::session::AgentSession,
    ) -> Result<Option<sdable_core::session::IntentPromptSnapshot>, ErrorInput> {
        crate::commands::agent_intents::snapshot(self, session).map(Some)
    }
    fn exit(&self) -> &crate::control_plane::exit::ExitCoordinator {
        &self.exit_coordinator
    }
    fn registry(&self) -> &Mutex<ExecutionRegistry> {
        &self.execution_registry
    }
    fn require_workspace_writer(&self, workspace: &std::path::Path) -> Result<(), ErrorInput> {
        self.git.execute_sync(|git| {
            git.ensure_workspace_writer_admission(workspace)
                .map_err(ErrorInput::source)
        })
    }
    fn sessions(&self) -> &Arc<agent_runtime::SessionController> {
        &self.sessions
    }
    fn change_admission(
        &self,
        session: &sdable_core::session::AgentSession,
    ) -> Result<Option<ChangeAdmissionFacts>, ErrorInput> {
        if crate::commands::session_capabilities::for_session(session).context
            != crate::commands::session_capabilities::ContextSource::EvidenceReview
        {
            return Ok(None);
        }
        let Some(change_id) = session.change_id() else {
            return Ok(None);
        };
        self.change
            .authority
            .read_owned(&session.project_id, |repository| {
                Ok(Some(ChangeAdmissionFacts {
                    change: repository.change(&session.project_id, change_id)?,
                    accept_closing: repository
                        .accept_progress(change_id)?
                        .is_some_and(|progress| !progress.done && progress.closing.is_some()),
                }))
            })
    }

    fn runtime(
        &self,
        session: &sdable_core::session::AgentSession,
    ) -> Result<Option<sdable_core::change_runtime::ChangeRuntime>, ErrorInput> {
        session
            .change_id()
            .map(|change| load_change_runtime(self, &session.project_id, change))
            .transpose()
    }
}

pub(in crate::commands) fn require_open_turn_scope(
    registry: &ExecutionRegistry,
    session: &sdable_core::session::AgentSession,
) -> Result<(), ErrorInput> {
    if registry.blocks_project_starts(&session.project_id) {
        return Err("project execution is stopping".into());
    }
    if session
        .change_id()
        .is_some_and(|change| registry.is_change_stopping(&session.project_id, change))
    {
        return Err("change execution is stopping".into());
    }
    if let Some(change) = session.change_id() {
        let key = (session.project_id.clone(), change.clone());
        if registry.revising_changes.contains(&key) {
            return Err("Definition projection is in progress".into());
        }
        if registry.approved_definitions.contains(&key) {
            return Err("Finish the approved Definition projection before starting another Agent Turn".into());
        }
        if registry.cleaning_changes.contains(&key) {
            return Err("Change cleanup is pending; retry deletion before modifying it".into());
        }
        if registry.closing_accepts.contains(&key) {
            return Err("Accept resource closure is pending; new Turn admission is closed".into());
        }
    }
    Ok(())
}

pub(in crate::commands) fn register_active_agent_turn(
    state: &impl AgentTurnRegistrationState,
    stream_key: String,
    turn_id: sdable_core::session::TurnId,
    input_fingerprint: String,
    session: &sdable_core::session::AgentSession,
    turn_selection: &agents::AgentModelSelection,
    permission_mode: agents::AgentPermissionMode,
    human_event: Option<sdable_core::session::SessionEvent>,
    event_id: String,
    cancel: mpsc::Sender<()>,
    workspace: &std::path::Path,
    review_input: Option<sdable_core::session::QueuedMessageInput>,
    review_basis: Option<ReviewAdmissionBasis>,
    queued_snapshot: Option<sdable_core::session::IntentPromptSnapshot>,
    worker_basis: Option<sdable_core::work_round::WorkerTurnBasis<'_>>,
    worker_source: Option<&WorkerResultSource>,
) -> Result<agent_runtime::SessionTurnGuard, ErrorInput> {
    let review_basis = review_basis.as_ref();
    state.exit().admit(|| {
        let registry = state
            .registry()
            .lock()
            .map_err(|_| "execution registry lock poisoned")?;
        require_open_turn_scope(&registry, session)?;
        if crate::commands::work_round::admission::is_automatic_input(session, human_event.as_ref())
        {
            crate::commands::work_round::admission::require_playing(
                state.workflow_control(session)?,
            )?;
        }
        state.require_workspace_writer(workspace)?;
        let change_admission = state.change_admission(session)?;
        if change_admission
            .as_ref()
            .is_some_and(|facts| facts.accept_closing)
        {
            return Err("Accept resource closure is pending; new Turn admission is closed".into());
        }

        if crate::commands::session_capabilities::for_session(session).context
            == crate::commands::session_capabilities::ContextSource::EvidenceReview
        {
            let current = change_admission.as_ref().ok_or_else(|| {
                sdable_core::error::ErrorScope::named("changeAuthorityRejected")
                    .message("Reviewer requires a current Change runtime")
            })?;
            crate::commands::evidence_review_submission::require_active_change(
                session,
                &current.change,
            )?;
            if review_input.is_none() {
                state.require_review_request(session, review_basis, &turn_id)?;
            }
        }
        if change_admission.as_ref().is_some_and(|facts| {
            facts
                .change
                .definition_revision
                .as_ref()
                .is_some_and(|revision| revision.approved)
        }) {
            return Err(
                "Finish the approved Definition projection before starting another Agent Turn"
                    .into(),
            );
        }
        let intent_snapshot = match queued_snapshot {
            Some(mut snapshot) => {
                let role = agent_runtime::capabilities::for_session(session);
                snapshot.prompt = role.stamp_prompt(
                    sdable_core::session::strip_session_role_revision(&snapshot.prompt),
                );
                Some(snapshot)
            }
            None => state.intent_snapshot(session)?,
        };
        let review_input = review_input.map(|mut input| {
            input.intent_snapshot = intent_snapshot.clone();
            input
        });
        let mut admit = |previous: &sdable_core::session::SessionStore,
                         next: &sdable_core::session::SessionStore| {
            state.admit_review_continuation(session, &turn_id, previous, next, review_basis)
        };
        let automatic = crate::commands::work_round::admission::is_automatic_input(
            session,
            human_event.as_ref(),
        );
        let mut admit_automatic =
            |previous: &sdable_core::session::SessionStore,
             next: &sdable_core::session::SessionStore| {
                state.admit_automatic_turn(session, &turn_id, previous, next, worker_basis)
            };
        let guard = state.sessions().register_turn_with_review_event(
            stream_key,
            session.project_id.clone(),
            session.id.clone(),
            turn_selection.model.clone(),
            turn_selection.reasoning_effort.clone(),
            turn_selection.service_tier.clone(),
            Some(
                match permission_mode {
                    agents::AgentPermissionMode::RequestApproval => "requestApproval",
                    agents::AgentPermissionMode::ApproveForMe => "approveForMe",
                    agents::AgentPermissionMode::FullAccess => "fullAccess",
                }
                .to_string(),
            ),
            turn_id.clone(),
            input_fingerprint,
            event_id,
            human_event,
            intent_snapshot,
            cancel,
            || state.require_turn_admission(session, worker_source),
            review_input.map(|input| {
                (
                    input,
                    &mut admit
                        as &mut dyn FnMut(
                            &sdable_core::session::SessionStore,
                            &sdable_core::session::SessionStore,
                        ) -> Result<(), ErrorInput>,
                )
            }),
            if automatic || worker_basis.is_some() {
                Some(&mut admit_automatic)
            } else {
                None
            },
            true,
        )?;
        guard.bind_workspace(workspace)?;
        Ok(guard)
    })
}

pub(super) fn require_initial_review_request(
    repository: &sdable_core::authority_storage::AuthorityRepository,
    session: &sdable_core::session::AgentSession,
    material_basis: &str,
) -> Result<(), ErrorInput> {
    let change = session.change_id().ok_or("Reviewer has no Change")?;
    repository.with_read_snapshot(|repository| {
        let authority = repository.authority_for_change(&session.project_id, change)?;
        let work = repository.review_facts(&session.project_id, change)?;
        let request = work
            .evidence
            .review_for_session(&session.id)
            .and_then(|review| review.ready_request_id.as_ref())
            .and_then(|id| work.actions.submission_by_id(id));
        let sessions = crate::agent_runtime::SessionController::read_in(
            repository,
            &session.project_id,
            &sdable_core::session::SessionReadScope::InitialReviewDispatch {
                reviewer: session.id.clone(),
                requester: request
                    .as_ref()
                    .and_then(|r| r.requester_session_id.clone()),
                turn: request.and_then(|r| r.requester_turn_id),
            },
        )?;
        sdable_core::authority_storage::AuthorityRepository::review_initial_dispatch_input(
            session,
            &sessions,
            &authority,
            &work,
            material_basis,
        )
        .map(|_| ())
    })
}

fn require_review_dispatch(
    repository: &sdable_core::authority_storage::AuthorityRepository,
    session: &sdable_core::session::AgentSession,
    basis: &str,
    turn: &sdable_core::session::TurnId,
) -> Result<(), ErrorInput> {
    let change = session.change_id().ok_or("Reviewer has no Change")?;
    if *turn != crate::commands::work_round::admission::reviewer_resume_turn(change, &session.id) {
        return require_initial_review_request(repository, session, basis);
    }
    repository.with_read_snapshot(|repository| {
        let sessions = crate::agent_runtime::SessionController::read_in(
            repository,
            &session.project_id,
            &sdable_core::session::SessionReadScope::Change(change.clone()),
        )?;
        let authority = repository.authority_for_change(&session.project_id, change)?;
        let work = repository.review_facts(&session.project_id, change)?;
        sdable_core::authority_storage::AuthorityRepository::review_automatic_continuation_input(
            session, &sessions, &authority, &work, basis,
        )
        .map(|_| ())
    })
}
