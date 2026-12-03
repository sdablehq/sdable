use super::*;
use sdable_core::work_round::{
    RuntimeWorkRoundBlocker, WorkRoundBlocker, WorkRoundBlockerDecision,
};

pub(super) const BLOCKERS_DECIDED: &str = "blockersDecided";

#[tauri::command(root = "crate")]
pub async fn get_change_human_decisions(
    app: tauri::AppHandle, project_id: String, change_id: String,
) -> Result<sdable_core::authority::HumanDecisionProjection, crate::response::CommandError> {
    crate::command_error_scope!("get_change_human_decisions", async {
        control_plane::blocking::run("Change Human decisions", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            let change = sdable_core::authority::ChangeId::from(change_id);
            ensure_registered_project(&state, &project)?;
            state.change.authority.read_owned(&project, |repository| repository.human_decisions(&project, &change))
        }).await
    })
}

#[tauri::command(root = "crate")]
pub async fn get_work_round_blockers(
    app: tauri::AppHandle,
    project_id: String,
    change_id: String,
    round_id: Option<String>,
) -> Result<Vec<RuntimeWorkRoundBlocker>, crate::response::CommandError> {
    crate::command_error_scope!("get_work_round_blockers", async {
        control_plane::blocking::run("WorkRound blockers", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            let change = sdable_core::authority::ChangeId::from(change_id);
            ensure_registered_project(&state, &project)?;
            state.change.authority.read_owned(&project, |repository| {
                if let Some(round) = round_id {
                    return Ok(repository
                        .blockers_for_round(&project, &change, &round)?
                        .into_iter()
                        .map(|item| RuntimeWorkRoundBlocker {
                            actionable: item.decision.is_none(),
                            item,
                            turn_started_at_ms: None,
                        })
                        .collect());
                }
                repository.runtime_work_round_blockers(&project, &change)
            })
        })
        .await
    })
}

#[tauri::command(root = "crate")]
pub async fn decide_work_round_blocker(
    app: tauri::AppHandle,
    project_id: String,
    scope: WorkRoundBlockerScope,
    blocker_id: String,
    expected_revision: u64,
    command_id: String,
    decision: WorkRoundBlockerDecision,
) -> Result<WorkRoundBlocker, crate::response::CommandError> {
    crate::command_error_scope!("decide_work_round_blocker", async {
        control_plane::blocking::run("WorkRound blocker decision", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            ensure_registered_project(&state, &project)?;
            let (item, changed) = state.change.authority.write_owned(&project, |repository| {
                repository.decide_round_blocker(
                    &project,
                    &scope,
                    &blocker_id,
                    expected_revision,
                    &command_id,
                    decision,
                )
            })?;
            if changed {
                publish(&state, &project, &scope, true);
            }
            Ok(item)
        })
        .await
    })
}

pub(in crate::commands) fn publish(
    state: &RegistryState,
    project: &ProjectId,
    scope: &WorkRoundBlockerScope,
    decided: bool,
) {
    observation::wake_work_round_summary(state, project, &scope.change_id);
    if decided {
        observation::wake_blocker_decision(state, project, scope.clone());
    }
}

pub(super) fn all_decided(
    state: &RegistryState,
    project: &ProjectId,
    round: &WorkRound,
) -> Result<bool, ErrorInput> {
    state.change.authority.read_owned(project, |repository| {
        repository.round_blockers_are_decided(project, &round.into())
    })
}

pub(super) async fn reconcile_decisions(
    app: &tauri::AppHandle,
    project: &ProjectId,
    scope: &WorkRoundBlockerScope,
) -> Result<(), ErrorInput> {
    let _advance = lock_change(app, project, &scope.change_id).await?;
    let state = app.state::<RegistryState>();
    let Some(round) = state
        .change
        .authority
        .read_owned(project, |repository| {
            repository.current_work_round_with_blocker_decision(project, &scope.change_id)
        })?
        .filter(|round| round.round_id == scope.round_id && round.attempt_id == scope.attempt_id)
    else {
        return Ok(());
    };
    if !all_decided(&state, project, &round)? {
        return Ok(());
    }
    reconciliation::advance(app, project, &scope.change_id).await?;
    Ok(())
}
