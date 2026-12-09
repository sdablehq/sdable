use super::driver;
use super::*;
use sdable_core::orchestration::{
    AdvanceObservation, ProjectQueueObject, QueueAnchor, QueueMoveTarget, QueueObjectKind,
};

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueReceipt {
    queue: Vec<ProjectQueueObject>,
    admitted: bool,
    anchor_missing: bool,
}

fn read_queue(
    state: &RegistryState,
    project: &ProjectId,
) -> Result<Vec<ProjectQueueObject>, ErrorInput> {
    state.change.authority.read_owned(project, |repository| {
        Ok(repository.orchestration_read().project_queue(project)?)
    })
}

/// Applies one drag or keyboard move and returns the authoritative queue.
#[tauri::command(async, root = "crate")]
pub async fn move_orchestration_queue_object(
    app: tauri::AppHandle,
    project_id: String,
    command_id: String,
    kind: QueueObjectKind,
    id: String,
    target: QueueMoveTarget,
    anchor: Option<QueueAnchor>,
) -> Result<QueueReceipt, crate::response::CommandError> {
    crate::command_error_scope!("move_orchestration_queue_object", async {
        if target == QueueMoveTarget::Work {
            return advance_object(app, project_id, command_id, kind, id).await;
        }
        let state = app.state::<RegistryState>();
        let project = ProjectId::from(project_id);
        ensure_registered_project(&state, &project)?;
        let write_project = project.clone();
        let write_id = id.clone();
        let applied = driver::command_owner(&app, "Orchestration queue move", move |state| {
            state
                .change
                .authority
                .write_owned(&write_project, |repository| {
                    repository
                        .orchestration()
                        .move_prepared_queue_object(&write_project, kind, &write_id, target, anchor)
                        .map_err(ErrorInput::from)
                })
        })
        .await?;
        publish(&state, &project);
        wake(&state, &project);
        Ok(QueueReceipt {
            queue: read_queue(&state, &project)?,
            admitted: applied,
            anchor_missing: !applied,
        })
    })
}

/// Requests one explicit advance for a top-level Change or Initiative.
#[tauri::command(async, root = "crate")]
pub async fn advance_orchestration_object(
    app: tauri::AppHandle,
    project_id: String,
    command_id: String,
    kind: QueueObjectKind,
    id: String,
) -> Result<QueueReceipt, crate::response::CommandError> {
    crate::command_error_scope!("advance_orchestration_object", async {
        advance_object(app, project_id, command_id, kind, id).await
    })
}

async fn advance_object(
    app: tauri::AppHandle,
    project_id: String,
    command_id: String,
    kind: QueueObjectKind,
    id: String,
) -> Result<QueueReceipt, ErrorInput> {
    let state = app.state::<RegistryState>();
    let project = ProjectId::from(project_id);
    ensure_registered_project(&state, &project)?;
    let read_project = project.clone();
    let read_id = id.clone();
    let observed = driver::observe(&app, "Orchestration advance observation", move |state| {
        Ok(state
            .change
            .authority
            .read_owned(&read_project, |repository| {
                Ok(repository.orchestration_read().observe_advance(
                    &read_project,
                    kind,
                    &read_id,
                )?)
            })?)
    })
    .await?;
    let basis = match &observed {
        AdvanceObservation::Start(candidate) => {
            driver::admission::resolve_candidate_basis(&app, project.clone(), candidate).await?
        }
        _ => serde_json::json!({}),
    };
    let expected = match &observed {
        AdvanceObservation::Start(candidate) => Some(candidate.clone()),
        _ => None,
    };
    let write_project = project.clone();
    let write_id = id.clone();
    let write_command = command_id.clone();
    let started_at_ms = now()?;
    let receipt = driver::command_owner(&app, "Orchestration advance admission", move |state| {
        state
            .change
            .authority
            .write_owned(&write_project, |repository| {
                repository
                    .orchestration()
                    .commit_advance(
                        &write_project,
                        &write_command,
                        kind,
                        &write_id,
                        expected.as_ref(),
                        basis,
                        started_at_ms,
                    )
                    .map_err(ErrorInput::from)
            })
    })
    .await?;
    if let Some(operation) = receipt.operation.clone() {
        let id = operation.link().id;
        let worker_app = app.clone();
        let worker_project = project.clone();
        let activation = instance_activation(&state, &project)?;
        driver::start_manual_worker(
            &app,
            &project,
            activation,
            WorkerKey::Start(id.clone()),
            async move {
                driver::approve_prepared_draft(
                    worker_app,
                    worker_project,
                    activation,
                    id,
                    operation,
                    true,
                )
                .await
            },
        )?;
    }
    publish(&state, &project);
    wake(&state, &project);
    Ok(QueueReceipt {
        queue: read_queue(&state, &project)?,
        admitted: receipt.admitted,
        anchor_missing: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use sdable_core::error::ErrorScope;

    #[test]
    fn queue_command_failures_use_declared_scopes() {
        for (scope, code) in [
            ("move_orchestration_queue_object", 40609),
            ("advance_orchestration_object", 40610),
        ] {
            let error = crate::response::CommandError::capture(
                ErrorScope::named(scope),
                ErrorInput::message("queue command failed"),
            );
            let value = serde_json::to_value(error).unwrap();
            assert_eq!(value["code"], code, "{scope}");
        }
    }
}
