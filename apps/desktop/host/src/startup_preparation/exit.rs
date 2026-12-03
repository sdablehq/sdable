use super::*;
use crate::control_plane::task_supervisor::TaskOutcome;
use crate::control_plane::task_supervisor::{TaskLifetime, report, supervisor};

impl StartupPreparation {
    pub(crate) fn close_report(&self) -> crate::control_plane::shutdown::CloseReport {
        if self.is_preparing() {
            crate::control_plane::shutdown::CloseReport::waiting(
                "Storage preparation is still reaching a durable boundary",
            )
        } else {
            crate::control_plane::shutdown::CloseReport::default()
        }
    }

    pub(crate) fn request_stop(app: &tauri::AppHandle) -> bool {
        let Some(owner) = app.try_state::<StartupPreparation>() else {
            return false;
        };
        if !owner.is_preparing() {
            return false;
        }
        let coordinator = app.state::<Arc<crate::control_plane::exit::ExitCoordinator>>();
        let start = match coordinator.begin_preparation_wait() {
            Ok(start) => start,
            Err(error) => {
                let _ = crate::commands::app_exit::report_exit_failure(app, &[error]);
                return true;
            }
        };
        let _ = crate::commands::app_exit::publish_exit_request(app);
        if !start {
            return true;
        }
        let request_id = match coordinator.request_id() {
            Ok(Some(request_id)) => request_id,
            Ok(None) => {
                let _ = crate::commands::app_exit::report_exit_failure(
                    app,
                    &[ErrorInput::from(
                        "preparation exit request identity is missing",
                    )],
                );
                return true;
            }
            Err(error) => {
                let _ = crate::commands::app_exit::report_exit_failure(app, &[error]);
                return true;
            }
        };
        owner.exit_requested.store(true, Ordering::Release);
        let start_worker = match owner.exit_wait_request.lock() {
            Ok(waiting) if waiting.as_deref() == Some(request_id.as_str()) => false,
            Ok(mut waiting) => {
                *waiting = Some(request_id.clone());
                true
            }
            Err(_) => {
                let _ = crate::commands::app_exit::report_exit_failure(
                    app,
                    &[ErrorInput::from("preparation exit wait lock poisoned")],
                );
                return true;
            }
        };
        if start_worker {
            let receiver = match supervisor(app) {
                Ok(receiver) => receiver,
                Err(error) => {
                    owner.finish_exit_wait(&request_id);
                    report(app, error);
                    return true;
                }
            };
            let work_app = app.clone();
            let settlement_app = app.clone();
            let settlement_request = request_id.clone();
            let work_request = request_id.clone();
            let submitted = receiver.submit(
                "preparationExitWait",
                TaskLifetime::Shutdown,
                async move {
                    let result = async move {
                        let app = work_app;
                        let request_id = work_request;
                        let owner = app.state::<StartupPreparation>();
                        let coordinator =
                            app.state::<Arc<crate::control_plane::exit::ExitCoordinator>>();
                        let mut until =
                            std::time::Instant::now() + std::time::Duration::from_secs(30);
                        let mut pending_reported = false;
                        while owner.is_preparing()
                            && owner.exit_requested.load(Ordering::Acquire)
                            && matches!(
                        coordinator.phase_for_request(&request_id).ok().flatten(),
                        Some(
                            crate::control_plane::exit::AppExitPhase::WaitingForPreparation
                                | crate::control_plane::exit::AppExitPhase::AwaitingDecision
                        )
                    ) {
                            if !pending_reported && std::time::Instant::now() >= until {
                        let close_report = owner.close_report();
                        let pending = coordinator.await_decision(
                            &request_id,
                            crate::control_plane::exit::AppExitRequest::empty(
                                crate::control_plane::exit::AppExitPhase::AwaitingDecision,
                            ),
                            close_report.pending,
                        );
                        if let Err(error) = pending {
                            let _ = crate::commands::app_exit::report_exit_failure_for_request(
                                &app,
                                &request_id,
                                &[error],
                            );
                            owner.finish_exit_wait(&request_id);
                            return Ok(());
                        }
                        let _ = crate::commands::app_exit::publish_exit_request(&app);
                        pending_reported = true;
                    } else if pending_reported
                        && coordinator.phase_for_request(&request_id).ok().flatten()
                            == Some(crate::control_plane::exit::AppExitPhase::WaitingForPreparation)
                    {
                        until = std::time::Instant::now() + std::time::Duration::from_secs(30);
                        pending_reported = false;
                    }
                            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
                        }
                        owner.finish_exit_wait(&request_id);
                        if !owner.is_preparing()
                            && owner.exit_requested.load(Ordering::Acquire)
                            && matches!(
                        coordinator.phase_for_request(&request_id).ok().flatten(),
                        Some(
                            crate::control_plane::exit::AppExitPhase::WaitingForPreparation
                                | crate::control_plane::exit::AppExitPhase::AwaitingDecision
                        )
                    ) {
                            crate::commands::app_exit::resume_preparation_exit(&app, &request_id)
                                .await;
                        }
                        Ok(())
                    }
                    .await;
                    TaskOutcome::from_scoped_result(result)
                },
                move |outcome| async move {
                    settlement_app
                        .state::<StartupPreparation>()
                        .finish_exit_wait(&settlement_request);
                    let result = outcome.and_then(|result| result);
                    if let Err(error) = result.as_ref() {
                        let _ = crate::commands::app_exit::report_exit_failure_for_request(
                            &settlement_app,
                            &settlement_request,
                            &[error.clone()],
                        );
                    }
                    result
                },
            );
            if let Err(error) = submitted {
                owner.finish_exit_wait(&request_id);
                report(app, error);
            }
        }
        true
    }
}
