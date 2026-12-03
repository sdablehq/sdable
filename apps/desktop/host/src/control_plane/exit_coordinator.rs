use super::{AppCloseIntent, AppCloseStage, AppExitPhase, AppExitRequest};
use crate::runtime_log::host_diagnostics;
use sdable_core::error::ErrorInput;
use std::sync::Mutex;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CloseOwner {
    Exit,
    Update,
}

#[derive(Debug, Clone)]
pub(crate) struct CloseAdmission {
    pub(crate) request_id: String,
    pub(crate) resumed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum ExitState {
    #[default]
    Idle,
    Reviewing,
    ReviewFailed,
    AwaitingConfirmation,
    AwaitingDecision,
    Stopping(AppExitPhase),
    Failed,
    AllowOnce,
}

impl ExitState {
    fn phase(self) -> Option<AppExitPhase> {
        match self {
            Self::Reviewing => Some(AppExitPhase::StoppingWork),
            Self::ReviewFailed => Some(AppExitPhase::Failed),
            Self::AwaitingConfirmation => Some(AppExitPhase::AwaitingConfirmation),
            Self::AwaitingDecision => Some(AppExitPhase::AwaitingDecision),
            Self::Stopping(phase) => Some(phase),
            Self::Failed => Some(AppExitPhase::Failed),
            Self::Idle | Self::AllowOnce => None,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Reviewing => "reviewing",
            Self::ReviewFailed => "reviewFailed",
            Self::AwaitingConfirmation => "awaitingConfirmation",
            Self::AwaitingDecision => "awaitingDecision",
            Self::Stopping(_) => "stopping",
            Self::Failed => "failed",
            Self::AllowOnce => "allowOnce",
        }
    }
}

fn recovery_observation(status: &ExitStatus) -> serde_json::Value {
    serde_json::json!({"state": status.state.label(), "reason": "previousPanic"})
}

#[derive(Debug, Default)]
struct ExitStatus {
    state: ExitState,
    request: Option<AppExitRequest>,
    next_request_id: u64,
    progress_round: Option<u64>,
    decision_revision: u64,
    close_stage: AppCloseStage,
    owner: Option<CloseOwner>,
    close_complete: bool,
}

impl ExitStatus {
    fn transition(&mut self, state: ExitState) {
        if self.state == ExitState::Idle && state.phase().is_some() && self.request.is_none() {
            self.next_request_id = self
                .next_request_id
                .checked_add(1)
                .expect("app exit request sequence exhausted");
        }
        self.state = state;
        match state {
            ExitState::Idle => {
                self.request = None;
                self.progress_round = None;
                self.close_stage = AppCloseStage::Running;
                self.owner = None;
                self.close_complete = false;
            }
            ExitState::AllowOnce => {
                self.close_stage = AppCloseStage::Terminated;
                self.close_complete = true;
                if let Some(request) = self.request.as_mut() {
                    request.phase = AppExitPhase::Finishing;
                    request.notices.clear();
                    request.revision += 1;
                }
            }
            _ => {
                if self.close_stage == AppCloseStage::Running {
                    self.close_stage = AppCloseStage::Quiescing;
                }
                if matches!(state, ExitState::Stopping(_)) {
                    self.close_complete = false;
                }
                let phase = state.phase().expect("phase state");
                let request_id = self.next_request_id.to_string();
                let request = self.request.get_or_insert_with(|| {
                    let mut request = AppExitRequest::empty(phase);
                    request.request_id = request_id;
                    request
                });
                request.phase = phase;
                request.close_stage = self.close_stage;
                request.close_intent = match self.owner {
                    Some(CloseOwner::Update) => AppCloseIntent::Update,
                    Some(CloseOwner::Exit) | None => AppCloseIntent::Exit,
                };
                request.revision += 1;
            }
        }
    }

    fn current_request(&self) -> Option<AppExitRequest> {
        self.request.as_ref().map(|request| {
            let mut request = request.clone();
            request.close_stage = self.close_stage;
            request.close_intent = match self.owner {
                Some(CloseOwner::Update) => AppCloseIntent::Update,
                Some(CloseOwner::Exit) | None => AppCloseIntent::Exit,
            };
            request
        })
    }

    fn matches_request(&self, request_id: &str) -> bool {
        self.request
            .as_ref()
            .is_some_and(|request| request.request_id == request_id)
    }

    fn owns_owner_round(&self, request_id: &str, round: u64) -> bool {
        self.matches_request(request_id)
            && self.progress_round == Some(round)
            && matches!(
                self.state,
                ExitState::Stopping(_) | ExitState::AwaitingDecision
            )
    }

    fn await_decision(
        &mut self,
        request_id: &str,
        mut request: AppExitRequest,
        notices: Vec<String>,
    ) {
        request.request_id = request_id.to_owned();
        let previous = self.request.as_ref().expect("current exit request");
        request.revision = previous.revision;
        request.steps = previous.steps.clone();
        request.phase = AppExitPhase::AwaitingDecision;
        request.failures = previous.failures.clone();
        request.diagnostics = previous.diagnostics.clone();
        request.notices = notices;
        self.request = Some(request);
        self.transition(ExitState::AwaitingDecision);
        self.progress_round = None;
    }

    fn fail(
        &mut self,
        failures: &[String],
        diagnostics: &[crate::response::AppResponse],
    ) -> AppExitRequest {
        self.transition(
            if matches!(
                self.state,
                ExitState::Reviewing | ExitState::AwaitingConfirmation | ExitState::ReviewFailed
            ) {
                ExitState::ReviewFailed
            } else {
                ExitState::Failed
            },
        );
        let request = self.request.as_mut().expect("failed exit request");
        for failure in failures {
            if !request.failures.iter().any(|known| known == failure) {
                request.failures.push(failure.clone());
            }
        }
        for diagnostic in diagnostics {
            let value = serde_json::to_value(diagnostic).unwrap_or(serde_json::Value::Null);
            let known = request
                .diagnostics
                .iter()
                .any(|known| serde_json::to_value(known).ok() == Some(value.clone()));
            if !known {
                request.diagnostics.push(diagnostic.clone());
            }
        }
        self.current_request().expect("failed exit request")
    }

    fn resume_retry(&mut self) {
        self.transition(ExitState::Stopping(AppExitPhase::StoppingWork));
        self.bind_decision();
        self.progress_round = None;
        if let Some(request) = self.request.as_mut() {
            request.notices.clear();
            request.blockers.clear();
        }
    }

    fn bind_decision(&mut self) {
        if let Some(request) = &self.request {
            self.decision_revision = request.revision;
        }
    }

    fn clear_failures(&mut self) {
        if let Some(request) = self.request.as_mut() {
            request.failures.clear();
            request.diagnostics.clear();
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ExitDecision {
    Allow,
    Cleanup,
    Pending,
}

#[derive(Debug, Default)]
pub(crate) struct ExitCoordinator {
    state: Mutex<ExitStatus>,
}

impl ExitCoordinator {
    fn lock_status(&self) -> Result<std::sync::MutexGuard<'_, ExitStatus>, ErrorInput> {
        match self.state.lock() {
            Ok(status) => Ok(status),
            Err(poisoned) => {
                self.state.clear_poison();
                host_diagnostics::record_observation(
                    "exitCoordinatorLockRecovered",
                    recovery_observation(poisoned.get_ref()),
                );
                Ok(poisoned.into_inner())
            }
        }
    }

    pub(crate) fn admit<T>(
        &self,
        register: impl FnOnce() -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        let status = self.lock_status()?;
        if status.state != ExitState::Idle {
            return Err(ErrorInput::source(
                crate::response::NotAdmitted::APPLICATION_CLOSING,
            ));
        }
        register()
    }

    pub(crate) fn with_owner_round<T>(
        &self,
        request_id: &str,
        round: u64,
        register: impl FnOnce() -> Result<T, ErrorInput>,
    ) -> Result<Option<T>, ErrorInput> {
        let status = self.lock_status()?;
        if !status.owns_owner_round(request_id, round) {
            return Ok(None);
        }
        register().map(Some)
    }

    pub(crate) fn begin_update(&self) -> Result<CloseAdmission, ErrorInput> {
        let mut status = self.lock_status()?;
        if status.owner == Some(CloseOwner::Update)
            && matches!(
                status.state,
                ExitState::AwaitingDecision | ExitState::Failed
            )
            && let Some(request_id) = status
                .request
                .as_ref()
                .map(|request| request.request_id.clone())
        {
            status.resume_retry();
            return Ok(CloseAdmission {
                request_id,
                resumed: true,
            });
        }
        if status.owner == Some(CloseOwner::Update)
            && matches!(status.state, ExitState::Stopping(_))
        {
            return Err("application close is already in progress".into());
        }
        if status.state != ExitState::Idle {
            return Err("application exit or update is already pending".into());
        }
        status.owner = Some(CloseOwner::Update);
        status.transition(ExitState::Stopping(AppExitPhase::StoppingWork));
        let request_id = status
            .current_request()
            .expect("update close request")
            .request_id;
        Ok(CloseAdmission {
            request_id,
            resumed: false,
        })
    }

    pub(crate) fn finish_update(&self) -> bool {
        let Ok(mut status) = self.lock_status() else {
            return false;
        };
        if status.state == ExitState::Idle {
            return true;
        }
        if status.owner != Some(CloseOwner::Update) {
            return false;
        }
        if matches!(
            status.state,
            ExitState::Failed | ExitState::AwaitingDecision
        ) {
            return false;
        }
        if matches!(status.state, ExitState::Stopping(_)) && status.close_complete {
            status.transition(ExitState::Idle);
            return true;
        }
        if matches!(status.state, ExitState::Stopping(_))
            && status.close_stage == AppCloseStage::Closing
        {
            return false;
        }
        status.transition(ExitState::Idle);
        true
    }

    pub(crate) fn mark_close_complete(&self, request_id: &str) -> Result<bool, ErrorInput> {
        let mut status = self.lock_status()?;
        if status.owner != Some(CloseOwner::Update)
            || !status.matches_request(request_id)
            || !matches!(status.state, ExitState::Stopping(_))
        {
            return Ok(false);
        }
        status.close_complete = true;
        Ok(true)
    }

    pub(crate) fn release_completed_update_close(
        &self,
        request_id: &str,
    ) -> Result<bool, ErrorInput> {
        let mut status = self.lock_status()?;
        if status.owner != Some(CloseOwner::Update)
            || !status.matches_request(request_id)
            || !status.close_complete
            || !matches!(status.state, ExitState::Stopping(_))
        {
            return Ok(false);
        }
        status.transition(ExitState::Idle);
        Ok(true)
    }

    pub(crate) fn review_exit(&self) -> Result<(Option<AppExitRequest>, ExitDecision), ErrorInput> {
        self.begin_exit(false)
    }

    pub(crate) fn begin_exit_review(
        &self,
    ) -> Result<(Option<AppExitRequest>, ExitDecision), ErrorInput> {
        self.begin_exit(true)
    }

    fn begin_exit(
        &self,
        review: bool,
    ) -> Result<(Option<AppExitRequest>, ExitDecision), ErrorInput> {
        let mut status = self.lock_status()?;
        let decision = match status.state {
            ExitState::AllowOnce => {
                status.transition(ExitState::Idle);
                ExitDecision::Allow
            }
            ExitState::Stopping(AppExitPhase::WaitingForPreparation) if review => {
                ExitDecision::Pending
            }
            ExitState::Idle | ExitState::Stopping(AppExitPhase::WaitingForPreparation) => {
                if status.owner.is_none() {
                    status.owner = Some(CloseOwner::Exit);
                }
                status.transition(if review {
                    ExitState::Reviewing
                } else {
                    ExitState::Stopping(AppExitPhase::StoppingWork)
                });
                ExitDecision::Cleanup
            }
            ExitState::AwaitingDecision | ExitState::Failed
                if status.owner == Some(CloseOwner::Update) =>
            {
                status.owner = Some(CloseOwner::Exit);
                status.resume_retry();
                if review {
                    status.transition(ExitState::Reviewing);
                }
                ExitDecision::Cleanup
            }
            ExitState::Reviewing
            | ExitState::ReviewFailed
            | ExitState::AwaitingConfirmation
            | ExitState::AwaitingDecision
            | ExitState::Failed
            | ExitState::Stopping(_) => ExitDecision::Pending,
        };
        Ok((status.current_request(), decision))
    }

    pub(crate) fn update_review(
        &self,
        id: &str,
        mut activity: AppExitRequest,
    ) -> Result<Option<ExitDecision>, ErrorInput> {
        let mut status = self.lock_status()?;
        if !matches!(
            status.state,
            ExitState::Reviewing | ExitState::AwaitingConfirmation
        ) || !status.matches_request(id)
        {
            return Ok(None);
        }
        let active = activity.is_active();
        if active
            && status.state == ExitState::AwaitingConfirmation
            && status.request.as_ref().is_some_and(|previous| {
                previous.scope_identity == activity.scope_identity
                    && previous.blockers == activity.blockers
            })
        {
            return Ok(None);
        }
        if let Some(previous) = &status.request {
            activity.request_id = id.to_owned();
            activity.revision = previous.revision;
            activity.failures = previous.failures.clone();
            activity.diagnostics = previous.diagnostics.clone();
        }
        status.request = Some(activity);
        if active {
            status.transition(ExitState::AwaitingConfirmation);
            Ok(Some(ExitDecision::Pending))
        } else {
            status.transition(ExitState::Stopping(AppExitPhase::StoppingWork));
            Ok(Some(ExitDecision::Cleanup))
        }
    }

    pub(crate) fn fail_review(
        &self,
        id: &str,
        detail: &str,
        diagnostic: crate::response::AppResponse,
    ) -> Result<Option<AppExitRequest>, ErrorInput> {
        let mut status = self.lock_status()?;
        if !status.matches_request(id)
            || !matches!(
                status.state,
                ExitState::Reviewing | ExitState::AwaitingConfirmation
            )
        {
            return Ok(None);
        }
        Ok(Some(status.fail(&[detail.to_owned()], &[diagnostic])))
    }

    pub(crate) fn retry_review(&self, id: &str) -> Result<bool, ErrorInput> {
        let mut status = self.lock_status()?;
        if status.state == ExitState::ReviewFailed && status.matches_request(id) {
            status.transition(ExitState::Reviewing);
            status.bind_decision();
            return Ok(true);
        }
        Ok(false)
    }

    pub(crate) fn confirm_interrupt(&self, id: &str) -> Result<bool, ErrorInput> {
        let mut status = self.lock_status()?;
        if status.state == ExitState::AwaitingConfirmation && status.matches_request(id) {
            status.transition(ExitState::Stopping(AppExitPhase::StoppingWork));
            status.bind_decision();
            return Ok(true);
        }
        Ok(false)
    }

    pub(crate) fn observation_expired(
        &self,
        id: &str,
        round: u64,
        owner: &str,
    ) -> Result<Option<AppExitRequest>, ErrorInput> {
        let mut status = self.lock_status()?;
        if !status.owns_owner_round(id, round) {
            return Ok(None);
        }
        if let Some(request) = status.request.as_mut() {
            let notice = format!("{owner} is still closing");
            if request.notices.contains(&notice) {
                return Ok(None);
            }
            request.notices.push(notice);
        }
        status.transition(ExitState::AwaitingDecision);
        Ok(status.current_request())
    }

    pub(crate) fn retry(&self, request_id: &str) -> Result<(), ErrorInput> {
        let mut status = self.lock_status()?;
        if !status.matches_request(request_id)
            || !matches!(
                status.state,
                ExitState::AwaitingDecision | ExitState::Failed
            )
        {
            return Err("no app exit decision is pending".into());
        }
        status.resume_retry();
        Ok(())
    }

    pub(crate) fn await_decision(
        &self,
        request_id: &str,
        request: AppExitRequest,
        notices: Vec<String>,
    ) -> Result<(), ErrorInput> {
        let mut status = self.lock_status()?;
        if !status.matches_request(request_id) || !matches!(status.state, ExitState::Stopping(_)) {
            return Err("app exit cleanup is not in progress".into());
        }
        status.await_decision(request_id, request, notices);
        Ok(())
    }

    pub(crate) fn cancel(&self, request_id: &str) -> bool {
        if let Ok(mut status) = self.lock_status()
            && status.matches_request(request_id)
            && matches!(
                status.state,
                ExitState::AwaitingConfirmation
                    | ExitState::ReviewFailed
                    | ExitState::AwaitingDecision
                    | ExitState::Failed
            )
        {
            status.transition(ExitState::Idle);
            return true;
        }
        false
    }

    pub(crate) fn settle_owner_round(
        &self,
        request_id: &str,
        round: u64,
        request: AppExitRequest,
    ) -> Result<ExitDecision, ErrorInput> {
        let mut status = self.lock_status()?;
        if !status.owns_owner_round(request_id, round) {
            return Ok(ExitDecision::Pending);
        }
        if !request.failures.is_empty() {
            let mut failed = status.fail(&request.failures, &request.diagnostics);
            failed.notices = request.notices;
            status.request = Some(failed);
            return Ok(ExitDecision::Pending);
        }
        if !request.notices.is_empty() {
            let notices = request.notices.clone();
            status.await_decision(request_id, request, notices);
            return Ok(ExitDecision::Pending);
        }
        status.clear_failures();
        status.transition(ExitState::AllowOnce);
        Ok(ExitDecision::Allow)
    }

    pub(crate) fn take_exit_permission(&self) -> bool {
        if let Ok(mut status) = self.lock_status()
            && status.state == ExitState::AllowOnce
        {
            status.transition(ExitState::Idle);
            return true;
        }
        false
    }

    pub(crate) fn allow_once(&self, request_id: &str) -> bool {
        if let Ok(mut status) = self.lock_status() {
            if status.matches_request(request_id) && matches!(status.state, ExitState::Stopping(_))
            {
                status.clear_failures();
                status.transition(ExitState::AllowOnce);
                return true;
            }
        }
        false
    }

    pub(crate) fn allow_update_once(&self, request_id: &str) -> Result<(), ErrorInput> {
        let mut status = self.lock_status()?;
        if status.owner != Some(CloseOwner::Update)
            || !status.matches_request(request_id)
            || !matches!(status.state, ExitState::Stopping(_))
        {
            return Err("app update no longer owns exit admission".into());
        }
        status.clear_failures();
        status.transition(ExitState::AllowOnce);
        Ok(())
    }

    pub(crate) fn fail_with_report(
        &self,
        failures: &[String],
        diagnostics: &[crate::response::AppResponse],
        notices: &[String],
    ) -> Result<AppExitRequest, ErrorInput> {
        self.lock_status().map(|mut status| {
            let mut request = status.fail(failures, diagnostics);
            request.notices = notices.to_vec();
            status.request = Some(request.clone());
            request
        })
    }

    pub(crate) fn fail_with_report_if_current(
        &self,
        request_id: &str,
        failures: &[String],
        diagnostics: &[crate::response::AppResponse],
        notices: &[String],
    ) -> Result<Option<AppExitRequest>, ErrorInput> {
        self.fail_for_decision(request_id, None, failures, diagnostics, notices)
    }

    pub(crate) fn decision_revision(&self, id: &str) -> Result<Option<u64>, ErrorInput> {
        let status = self.lock_status()?;
        Ok(status
            .matches_request(id)
            .then_some(status.decision_revision))
    }

    pub(crate) fn fail_for_decision(
        &self,
        request_id: &str,
        decision: Option<u64>,
        failures: &[String],
        diagnostics: &[crate::response::AppResponse],
        notices: &[String],
    ) -> Result<Option<AppExitRequest>, ErrorInput> {
        let mut status = self.lock_status()?;
        if !status.matches_request(request_id)
            || decision.is_some_and(|value| {
                value != status.decision_revision || status.state == ExitState::AllowOnce
            })
        {
            return Ok(None);
        }
        let mut request = status.fail(failures, diagnostics);
        request.notices = notices.to_vec();
        status.request = Some(request.clone());
        Ok(Some(request))
    }

    pub(crate) fn authorize_force_quit(&self, request_id: &str) -> Result<(), ErrorInput> {
        let mut status = self.lock_status()?;
        if !status.matches_request(request_id)
            || !matches!(
                status.state,
                ExitState::AwaitingDecision | ExitState::Failed
            )
        {
            return Err("force quit requires an attempted normal app exit".into());
        }
        status.transition(ExitState::Stopping(AppExitPhase::Forcing));
        status.bind_decision();
        status.progress_round = None;
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn phase(&self) -> Result<Option<AppExitPhase>, ErrorInput> {
        self.lock_status().map(|status| status.state.phase())
    }

    pub(crate) fn phase_for_request(
        &self,
        request_id: &str,
    ) -> Result<Option<AppExitPhase>, ErrorInput> {
        self.lock_status().map(|status| {
            status
                .matches_request(request_id)
                .then(|| status.state.phase())
                .flatten()
        })
    }

    pub(crate) fn request_id(&self) -> Result<Option<String>, ErrorInput> {
        self.lock_status().map(|status| {
            status
                .request
                .as_ref()
                .map(|request| request.request_id.clone())
        })
    }

    pub(crate) fn request(&self) -> Result<Option<AppExitRequest>, ErrorInput> {
        self.lock_status().map(|status| status.current_request())
    }

    #[cfg(test)]
    pub(crate) fn close_stage(&self) -> Result<AppCloseStage, ErrorInput> {
        self.lock_status().map(|status| status.close_stage)
    }

    pub(crate) fn enter_closing(&self, request_id: &str) -> Result<bool, ErrorInput> {
        let mut status = self.lock_status()?;
        if !status.matches_request(request_id) || !matches!(status.state, ExitState::Stopping(_)) {
            return Ok(false);
        }
        if status.close_stage == AppCloseStage::Quiescing {
            status.close_stage = AppCloseStage::Closing;
            if let Some(request) = status.request.as_mut() {
                request.close_stage = AppCloseStage::Closing;
                request.revision += 1;
            }
        }
        Ok(true)
    }

    pub(crate) fn is_accepting(&self) -> Result<bool, ErrorInput> {
        self.lock_status()
            .map(|status| status.state == ExitState::Idle)
    }

    pub(crate) fn begin_owner_progress(&self, request_id: &str) -> Result<Option<u64>, ErrorInput> {
        let mut status = self.lock_status()?;
        if !status.matches_request(request_id) || !matches!(status.state, ExitState::Stopping(_)) {
            return Ok(None);
        }
        status.close_stage = AppCloseStage::Closing;
        let request = status.request.as_mut().expect("current exit request");
        request.close_stage = AppCloseStage::Closing;
        request.revision += 1;
        request.steps.clear();
        let round = request.revision;
        status.progress_round = Some(round);
        Ok(Some(round))
    }

    pub(crate) fn observe_owner_step(
        &self,
        request_id: &str,
        round: u64,
        step: sdable_core::action::ActionStep,
    ) -> Result<Option<AppExitRequest>, ErrorInput> {
        let mut status = self.lock_status()?;
        if !status.owns_owner_round(request_id, round) {
            return Ok(None);
        }
        let request = status.request.as_mut().expect("current exit request");
        if let Some(previous) = request
            .steps
            .iter_mut()
            .find(|previous| previous.key == step.key)
        {
            *previous = step;
        } else {
            request.steps.push(step);
        }
        request.revision += 1;
        Ok(status.current_request())
    }

    pub(crate) fn set_owner_phase(
        &self,
        request_id: &str,
        round: u64,
        phase: AppExitPhase,
    ) -> Result<Option<AppExitRequest>, ErrorInput> {
        let mut status = self.lock_status()?;
        if !status.owns_owner_round(request_id, round)
            || status.state == ExitState::AwaitingDecision
        {
            return Ok(None);
        }
        status.transition(ExitState::Stopping(phase));
        Ok(status.current_request())
    }

    #[cfg(test)]
    pub(crate) fn set_phase(
        &self,
        request_id: &str,
        phase: AppExitPhase,
    ) -> Result<(), ErrorInput> {
        if !matches!(
            phase,
            AppExitPhase::StoppingWork
                | AppExitPhase::DisconnectingAgents
                | AppExitPhase::Finishing
                | AppExitPhase::Forcing
        ) {
            return Err("invalid app exit cleanup phase".into());
        }
        let mut status = self.lock_status()?;
        if !status.matches_request(request_id) || !matches!(status.state, ExitState::Stopping(_)) {
            return Err("app exit cleanup is not in progress".into());
        }
        status.transition(ExitState::Stopping(phase));
        Ok(())
    }

    pub(crate) fn begin_preparation_wait(&self) -> Result<bool, ErrorInput> {
        let mut status = self.lock_status()?;
        if status.state == ExitState::Idle {
            status.owner = Some(CloseOwner::Exit);
            status.transition(ExitState::Stopping(AppExitPhase::WaitingForPreparation));
            return Ok(true);
        }
        if status.owner == Some(CloseOwner::Exit)
            && status.state == ExitState::Stopping(AppExitPhase::StoppingWork)
            && status.request.is_some()
        {
            status.transition(ExitState::Stopping(AppExitPhase::WaitingForPreparation));
            return Ok(true);
        }
        Ok(false)
    }

    pub(crate) fn resume_after_preparation(&self, request_id: &str) -> Result<bool, ErrorInput> {
        let mut status = self.lock_status()?;
        if !status.matches_request(request_id) {
            return Ok(false);
        }
        if status.state == ExitState::AwaitingDecision {
            status.transition(ExitState::Stopping(AppExitPhase::WaitingForPreparation));
            if let Some(request) = status.request.as_mut() {
                request.notices.clear();
            }
            return Ok(true);
        }
        Ok(status.state == ExitState::Stopping(AppExitPhase::WaitingForPreparation))
    }
}

#[cfg(test)]
#[path = "exit_coordinator/tests.rs"]
mod tests;
