use super::*;
use tauri::Manager;

pub(super) struct Finish {
    pub session: sdable_core::session::AgentSession,
    pub turn_id: sdable_core::session::TurnId,
    pub surface_session_id: String,
    pub active_turn_guard: agent_runtime::SessionTurnGuard,
    pub evidence_review: bool,
    pub review_report: Option<super::super::evidence_review_submission::ReportError>,
    pub output_locale: sdable_core::session_context::OutputLocale,
}

impl Finish {
    pub(super) async fn settle(
        self,
        state: &RegistryState,
        receipt: &mut control_plane::managed_execution::ManagedExecution<'_>,
        result: Result<AgentTurnResult, ErrorInput>,
    ) -> Result<AgentTurnResult, ErrorInput> {
        let Finish {
            session,
            turn_id,
            surface_session_id,
            mut active_turn_guard,
            evidence_review,
            review_report,
            output_locale,
        } = self;
        let mut result = match result {
            Ok(value) => Ok(value),
            Err(error) => {
                let mut error =
                    sdable_core::error::ErrorScope::named("agentTurnFailed").capture(error);
                active_turn_guard.retain_interruption(error.technical_detail.clone());
                error = receipt.diagnostic_batch(error).await;
                let handling = crate::response::unwind::sync(
                    "agentTurnInterruption",
                    std::panic::AssertUnwindSafe(|| -> Result<(), ErrorInput> {
                        active_turn_guard.observe_interruption(&mut error)?;
                        Ok(())
                    }),
                );
                match handling {
                    Ok(Ok(())) => {}
                    Ok(Err(handling)) => error.handling_failed(
                        sdable_core::error::ErrorScope::named("errorHandlingFailed")
                            .capture(handling),
                    ),
                    Err(handling) => error.handling_failed(handling),
                }
                Err(error.into())
            }
        };
        agent_runtime::clear_turn_surface(&surface_session_id);
        if evidence_review {
            let rejection = review_report
                .as_ref()
                .and_then(|report| report.unresolved_rejection());
            let failure = result.as_ref().err().cloned()
            .or_else(|| rejection.clone())
            .unwrap_or_else(|| ErrorScope::named("evidenceReviewResultMissing")
                .rejection("Reviewer ended without submitting a formal result through sdable_submit_evidence_review; chat text is not a review result").into());
            let settle_app = state.app_handle.clone();
            let settle_session = session.clone();
            let settle_turn = turn_id.clone();
            let handled =
                control_plane::blocking::run("Agent Turn review failure settlement", move || {
                    super::super::evidence_review::settle_turn_failure(
                        &settle_app.state::<RegistryState>(),
                        &settle_session,
                        &settle_turn,
                        failure,
                        rejection,
                    )
                })
                .await;
            if let Err(handling) = handled {
                result = Err(match result {
                    Err(primary) => {
                        let mut primary = ErrorScope::named("agentTurnFailed").capture(primary);
                        primary.handling_failed(
                            ErrorScope::named("errorHandlingFailed").capture(handling),
                        );
                        primary.into()
                    }
                    Ok(_) => handling,
                });
            }
        }
        let finish_app = state.app_handle.clone();
        let finish_action = receipt.id().as_str().to_owned();
        if let Err(error) =
            control_plane::blocking::run("Agent Turn receipt settlement", move || {
                let state = finish_app.state::<RegistryState>();
                super::super::turn_action_receipts::finish_turn(
                    &state,
                    &active_turn_guard,
                    &finish_action,
                );
                drop(active_turn_guard);
                Ok(())
            })
            .await
        {
            control_plane::task_supervisor::report(
                &state.app_handle,
                ErrorScope::named("agentTurnFailed").capture(error),
            );
        }
        if session.captures_ideas() {
            super::super::ideas::schedule(&state.app_handle, &session.project_id, &session.id);
        }
        let continuation_app = state.app_handle.clone();
        let continuation_session = session.id.clone();
        if let Err(error) =
            control_plane::blocking::run("Subagent parent continuation recheck", move || {
                super::super::subagents::resume_pending_parent_deliveries(
                    &continuation_app,
                    &continuation_session,
                    output_locale,
                )
            })
            .await
        {
            control_plane::task_supervisor::report(
                &state.app_handle,
                ErrorScope::named("errorHandlingFailed").capture(error),
            );
        }
        result
    }
}
