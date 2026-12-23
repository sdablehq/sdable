use super::*;

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Projection {
    snapshot: OrchestrationProjection,
    failure: Option<serde_json::Value>,
    paused: bool,
    titles: BTreeMap<String, TaskTitle>,
}
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct TaskTitle {
    pub(super) title: Option<String>,
    pub(super) error: Option<serde_json::Value>,
    pub(super) stage: Option<sdable_core::authority::Stage>,
    pub(super) can_retry_acceptance: bool,
    pub(super) human_start_paused: bool,
}

pub(super) fn task_titles(
    repo: &sdable_core::authority_storage::AuthorityRepository,
    project: &ProjectId,
    snapshot: &OrchestrationProjection,
) -> Result<BTreeMap<String, TaskTitle>, ErrorInput> {
    let ids = snapshot
        .tasks
        .iter()
        .map(|task| task.change_id.clone())
        .collect::<Vec<_>>();
    let mut changes = BTreeMap::new();
    for batch in ids.chunks(100) {
        changes.extend(repo.change_titles_and_stages(project, batch)?);
    }
    let titles = snapshot
        .tasks
        .iter()
        .map(|task| {
            let change = changes.get(&task.change_id);
            let human_start_paused = task.human_start.is_some()
                && repo
                    .read_workflow_control(project, &task.change_id)?
                    .is_some_and(|control| !control.playing);
            let view = match change {
                Some((title, stage)) => TaskTitle {
                    title: Some(title.clone()),
                    human_start_paused,
                    error: None,
                    stage: Some(*stage),
                    can_retry_acceptance: *stage == sdable_core::authority::Stage::Ready
                        && !task.handed_over
                        && task.operation.is_none(),
                },
                None => TaskTitle {
                    title: None,
                    human_start_paused,
                    stage: None,
                    can_retry_acceptance: false,
                    error: Some(error_value(
                        ErrorScope::named("projectOrchestration")
                            .message("Change title is unavailable"),
                    )?),
                },
            };
            Ok((task.change_id.as_str().to_owned(), view))
        })
        .collect::<Result<BTreeMap<_, _>, ErrorInput>>()?;
    Ok(titles)
}

#[derive(serde::Serialize)]
#[serde(untagged)]
pub enum OrchestrationRead {
    Summary {
        snapshot: OrchestrationSummary,
        failure: Option<serde_json::Value>,
        paused: bool,
    },
    Detail(Projection),
}

#[tauri::command(async, root = "crate")]
pub async fn get_orchestration(
    app: tauri::AppHandle,
    project_id: String,
    summary_only: Option<bool>,
) -> Result<OrchestrationRead, crate::response::CommandError> {
    crate::command_error_scope!("get_orchestration", async {
        crate::control_plane::blocking::run("get_orchestration", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            ensure_registered_project(&state, &project)?;
            if summary_only.unwrap_or_default() {
                let snapshot = state.change.authority.read_owned(&project, |repo| {
                    repo.orchestration_read()
                        .orchestration_summary(&project)
                        .map_err(ErrorInput::from)
                })?;
                let (paused, failure) = instance_status(&state, &project)?;
                Ok(OrchestrationRead::Summary {
                    snapshot,
                    failure,
                    paused,
                })
            } else {
                Ok(OrchestrationRead::Detail(read_orchestration(
                    &state, &project,
                )?))
            }
        })
        .await
    })
}

fn read_orchestration(
    state: &RegistryState,
    project: &ProjectId,
) -> Result<Projection, ErrorInput> {
    let (snapshot, titles) = state.change.authority.read_owned(project, |repo| {
        repo.with_read_snapshot(|repo| {
            let snapshot = current_projection::read(state, repo, project)?.projection();
            let titles = task_titles(repo, project, &snapshot)?;
            Ok((snapshot, titles))
        })
    })?;
    let (paused, failure) = instance_status(state, project)?;
    Ok(Projection {
        snapshot,
        failure,
        paused,
        titles,
    })
}

fn instance_status(
    state: &RegistryState,
    project: &ProjectId,
) -> Result<(bool, Option<serde_json::Value>), ErrorInput> {
    let (paused, failure) = {
        let slots = state
            .orchestration_drivers
            .lock()
            .map_err(|_| "Orchestration driver lock poisoned")?;
        slots
            .get(project)
            .map_or((true, None), |slot| (slot.paused, slot.failure.clone()))
    };
    Ok((paused, failure.map(error_value).transpose()?))
}
