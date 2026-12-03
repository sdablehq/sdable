use super::*;
use sdable_core::session::{AgentTrigger, SessionEvent, SessionEventKind, SessionMessageSource};

#[cfg(feature = "definition-command-test-support")]
pub(crate) struct WorkerAdmissionBarrier {
    pub command: String,
    pub entered: std::sync::mpsc::Sender<()>,
    pub proceed: tokio::sync::Notify,
}

#[derive(Debug)]
pub(crate) struct DispatchPaused;
impl std::fmt::Display for DispatchPaused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("WorkRound is paused; no new automatic Turn was admitted")
    }
}
impl std::error::Error for DispatchPaused {}

pub(in crate::commands) fn is_automatic_input(
    session: &AgentSession,
    event: Option<&SessionEvent>,
) -> bool {
    session.change_id().is_some()
        && matches!(
            session.trigger,
            Some(
                AgentTrigger::ApproveAndRun
                    | AgentTrigger::Run
                    | AgentTrigger::Rerun
                    | AgentTrigger::EvidenceReview
            )
        )
        && event.is_some_and(|event| {
            event.kind == SessionEventKind::SystemNotice
                && event.source == Some(SessionMessageSource::Sdable)
        })
}

pub(in crate::commands) fn require_playing(
    control: Option<WorkflowControl>,
) -> Result<(), ErrorInput> {
    if control.is_some_and(|control| !control.playing) {
        return Err(
            sdable_core::error::ErrorScope::named("changeAuthorityRejected")
                .source(DispatchPaused)
                .into(),
        );
    }
    Ok(())
}

pub(in crate::commands) fn is_paused(error: &ErrorInput) -> bool {
    error.find_source::<DispatchPaused>().is_some()
        || error.find_source::<sdable_core::authority::HumanDecisionPending>().is_some()
}

pub(in crate::commands) fn pause(
    registry: &std::sync::Mutex<ExecutionRegistry>,
    authority: &crate::control_plane::change::ProjectAuthorityRegistry,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
) -> Result<WorkflowControl, ErrorInput> {
    let _registry = registry
        .lock()
        .map_err(|_| "execution registry lock poisoned")?;
    let control = WorkflowControl::paused(change.clone(), "humanPaused", now());
    authority.write_owned(project, |repository| {
        repository.save_workflow_control(project, &control)
    })?;
    Ok(control)
}

pub(in crate::commands) fn worker_resume_command(round: &WorkRound) -> String {
    format!(
        "work-round:{}:{}:{}:resume",
        round.change_id.as_str(),
        round.attempt_id.as_str(),
        round.ordinal
    )
}

pub(in crate::commands) fn reviewer_resume_turn(
    change: &sdable_core::authority::ChangeId,
    session: &sdable_core::session::SessionId,
) -> sdable_core::session::TurnId {
    format!("review-continue:{}:{}", change.as_str(), session.as_str()).into()
}

pub(in crate::commands) fn commit_turn(
    repository: &mut sdable_core::authority_storage::AuthorityRepository,
    session: &AgentSession,
    turn: &sdable_core::session::TurnId,
    previous: &sdable_core::session::SessionStore,
    next: &sdable_core::session::SessionStore,
    worker_basis: Option<sdable_core::work_round::WorkerTurnBasis<'_>>,
) -> Result<Option<String>, ErrorInput> {
    let change = session.change_id().ok_or("Automatic Turn has no Change")?;
    let round = repository.current_work_round(&session.project_id, change)?;
    let resume = round.as_ref().filter(|round| {
        session.attempt_id.as_ref() == Some(&round.attempt_id)
            && ((round.worker_session_id == session.id
                && *turn
                    == crate::commands::startup_execution::target::turn_id(
                        &worker_resume_command(round),
                    ))
                || (round.review_session_id.as_ref() == Some(&session.id)
                    && *turn == reviewer_resume_turn(change, &session.id)))
    });
    repository.admit_work_round_turn(
        previous,
        next,
        &session.id,
        turn,
        resume.map(|round| round.round_id.as_str()),
        worker_basis,
    )
}
