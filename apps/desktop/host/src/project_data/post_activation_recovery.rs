use crate::RegistryState;
use crate::commands::work_round::WorkRoundActivationFailure;
use crate::control_plane::behavior::transfer::{
    PrincipleTransferRecoveryFailure, PrincipleTransferRecoveryScope,
};
use crate::response::CommandError;
use sdable_core::ProjectId;
use sdable_core::action::ActionExecutionId;
use sdable_core::authority::{ActionRecoveryFailure, ChangeId};
use serde::Serialize;
use serde_json::{Value, json};

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub(crate) enum PostActivationRecoveryOutcome {
    Complete,
    Failed {
        failures: Vec<PostActivationRecoveryFailure>,
    },
}

impl PostActivationRecoveryOutcome {
    pub(crate) fn is_complete(&self) -> bool {
        matches!(self, Self::Complete)
    }

    #[cfg(test)]
    pub(crate) fn from_action_failure(failure: ActionRecoveryFailure) -> Self {
        Self::Failed {
            failures: vec![PostActivationRecoveryFailure::from(failure)],
        }
    }

    pub(crate) fn diagnostic_data(&self) -> Value {
        serde_json::to_value(self).unwrap_or_else(|_| {
            json!({
                "status": "unavailable",
                "technicalDetail": "Post-activation recovery diagnostic could not be projected",
            })
        })
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PostActivationRecoveryFailure {
    owner: RecoveryOwner,
    reference: RecoveryReference,
    retry_key: String,
    error: CommandError,
}

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
enum RecoveryOwner {
    ChangeLifecycle,
    GovernanceContext,
}

#[derive(Clone, Debug, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
enum RecoveryReference {
    Change {
        project_id: ProjectId,
        change_id: Option<ChangeId>,
    },
    Action {
        project_id: ProjectId,
        change_id: Option<ChangeId>,
        action_execution_id: ActionExecutionId,
    },
    WorkRound {
        project_id: ProjectId,
        change_id: Option<ChangeId>,
        work_round_id: Option<String>,
    },
    PrincipleTransfer {
        project_id: ProjectId,
        scope: PrincipleTransferRecoveryScope,
    },
}

impl From<ActionRecoveryFailure> for PostActivationRecoveryFailure {
    fn from(failure: ActionRecoveryFailure) -> Self {
        let reference = match failure.action_execution_id {
            Some(action_execution_id) => RecoveryReference::Action {
                project_id: failure.project_id.clone(),
                change_id: failure.change_id,
                action_execution_id,
            },
            None => RecoveryReference::Change {
                project_id: failure.project_id.clone(),
                change_id: failure.change_id,
            },
        };
        Self {
            owner: RecoveryOwner::ChangeLifecycle,
            reference,
            retry_key: failure.retry_key,
            error: CommandError::Failure(failure.error),
        }
    }
}

impl From<WorkRoundActivationFailure> for PostActivationRecoveryFailure {
    fn from(failure: WorkRoundActivationFailure) -> Self {
        Self {
            owner: RecoveryOwner::ChangeLifecycle,
            reference: RecoveryReference::WorkRound {
                project_id: failure.project_id,
                change_id: failure.change_id,
                work_round_id: failure.work_round_id,
            },
            retry_key: failure.retry_key,
            error: CommandError::Failure(failure.error),
        }
    }
}

impl From<PrincipleTransferRecoveryFailure> for PostActivationRecoveryFailure {
    fn from(failure: PrincipleTransferRecoveryFailure) -> Self {
        Self {
            owner: RecoveryOwner::GovernanceContext,
            reference: RecoveryReference::PrincipleTransfer {
                project_id: failure.project_id,
                scope: failure.scope,
            },
            retry_key: failure.retry_key,
            error: CommandError::Failure(failure.error),
        }
    }
}

pub(crate) fn run(
    state: &RegistryState,
    project: &ProjectId,
    lifecycle: &std::sync::Arc<crate::control_plane::project_handle::ProjectLifecycle>,
) -> PostActivationRecoveryOutcome {
    let mut failures = Vec::new();

    match capture_stage("postActivationRecovery.principleTransfer", || {
        state
            .change
            .behavior
            .recover_transfers_for_activation_typed(project, lifecycle)
    }) {
        Ok(Ok(())) => {}
        Ok(Err(failure)) => failures.push(PostActivationRecoveryFailure::from(failure)),
        Err(error) => failures.push(PostActivationRecoveryFailure::from(
            PrincipleTransferRecoveryFailure::project_level(project, error.into()),
        )),
    }

    match capture_stage("postActivationRecovery.changeActions", || {
        match crate::control_plane::now_ms() {
            Ok(at) => match state.runtime.recovery_snapshot(project, lifecycle) {
                Ok(runtime) => state
                    .change
                    .reconcile_activation_actions_typed(project, at, &runtime, lifecycle),
                Err(error) => vec![ActionRecoveryFailure::project_level(project, error)],
            },
            Err(error) => vec![ActionRecoveryFailure::project_level(project, error)],
        }
    }) {
        Ok(stage_failures) => failures.extend(
            stage_failures
                .into_iter()
                .map(PostActivationRecoveryFailure::from),
        ),
        Err(error) => failures.push(PostActivationRecoveryFailure::from(
            ActionRecoveryFailure::project_level(project, error.into()),
        )),
    }

    match capture_stage("postActivationRecovery.executorWaitRebuild", || {
        crate::commands::work_round::executor_wait::rebuild_executor_waits(
            state,
            &state.change.authority,
            project,
            lifecycle,
        )
    }) {
        Ok(Ok(())) => {}
        Ok(Err(error)) => failures.push(PostActivationRecoveryFailure::from(
            WorkRoundActivationFailure::executor_wait(project, error),
        )),
        Err(error) => failures.push(PostActivationRecoveryFailure::from(
            WorkRoundActivationFailure::executor_wait(project, error.into()),
        )),
    }

    match capture_stage("postActivationRecovery.workRoundPause", || {
        crate::commands::work_round::pause_project_on_activation_typed(
            &state.change.authority,
            project,
            lifecycle,
        )
    }) {
        Ok(stage_failures) => {
            failures.extend(
                stage_failures
                    .into_iter()
                    .map(PostActivationRecoveryFailure::from),
            );
            match crate::commands::work_round::executor_wait::forget_paused_waits(
                state,
                &state.change.authority,
                project,
                lifecycle,
            ) {
                Ok(()) => {}
                Err(error) => failures.push(PostActivationRecoveryFailure::from(
                    WorkRoundActivationFailure::executor_wait(project, error),
                )),
            }
        }
        Err(error) => failures.push(PostActivationRecoveryFailure::from(
            WorkRoundActivationFailure::project_level(project, error.into()),
        )),
    }

    if failures.is_empty() {
        PostActivationRecoveryOutcome::Complete
    } else {
        PostActivationRecoveryOutcome::Failed { failures }
    }
}

fn capture_stage<T>(
    operation: &str,
    work: impl FnOnce() -> T,
) -> Result<T, crate::response::AppError> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(work))
        .map_err(|payload| crate::response::unwind::panic_failure(operation, payload))
}

#[cfg(test)]
mod tests {
    use super::*;
    use sdable_core::error::ErrorScope;

    #[test]
    fn change_action_failure_retains_owner_identity_retry_key_and_error() {
        let project = ProjectId::from("project".to_owned());
        let change = ChangeId::from("change".to_owned());
        let failure = ActionRecoveryFailure {
            project_id: project.clone(),
            change_id: Some(change.clone()),
            action_execution_id: None,
            retry_key: "changeActionRecovery:project:change:change".into(),
            error: ErrorScope::named("changeStartupFailed").message("cleanup conflict"),
        };
        let outcome = PostActivationRecoveryOutcome::from_action_failure(failure);
        let value = outcome.diagnostic_data();
        assert_eq!(value["status"], "failed");
        assert_eq!(value["failures"][0]["owner"], "changeLifecycle");
        assert_eq!(value["failures"][0]["reference"]["kind"], "change");
        assert_eq!(value["failures"][0]["reference"]["projectId"], "project");
        assert_eq!(value["failures"][0]["reference"]["changeId"], "change");
        assert_eq!(
            value["failures"][0]["retryKey"],
            "changeActionRecovery:project:change:change"
        );
        assert_eq!(
            value["failures"][0]["error"]["data"]["scenario"],
            "changeStartupFailed"
        );
    }
}
