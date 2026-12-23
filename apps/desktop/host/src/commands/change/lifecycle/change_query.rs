use super::*;
use sdable_core::{
    authority::{ChangeCard, ChangeCardBatch, ChangeId},
    error::ErrorInput,
};

pub(super) fn epoch() -> String {
    static START: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    let start =
        START.get_or_init(|| format!("{}:{:?}", std::process::id(), std::time::SystemTime::now()));
    start.clone()
}

#[tauri::command(root = "crate")]
#[expect(
    clippy::disallowed_methods,
    reason = "The admitted Host caller retains this bounded blocking step and receives its typed completion before owner settlement."
)]
pub async fn query_changes(
    app: tauri::AppHandle,
    project_id: String,
    query: sdable_core::authority::ChangeListQuery,
    defer_counts: Option<bool>,
) -> Result<sdable_core::authority::ChangeQueryPage<ChangeCard>, crate::response::CommandError> {
    crate::command_error_scope!("query_changes", async {
        tauri::async_runtime::spawn_blocking(move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            ensure_registered_project(&state, &project)?;
            let page = state.change.authority.read_owned(&project, |repository| {
                repository.with_read_snapshot(|repository| {
                    let mut page = repository.query_change_cards(
                        &project,
                        &query,
                        &epoch(),
                        defer_counts != Some(true),
                    )?;
                    if query.page.is_none() {
                        attach_card_statuses(&state, repository, &project, &mut page.items)?;
                    }
                    Ok(page)
                })
            })?;
            state.board_summaries.seed(&project, &page.items);
            Ok(page)
        })
        .await
        .map_err(|e| {
            ErrorInput::from(crate::response::unwind::tauri_join_failure(
                "query_changes",
                e,
            ))
            .context("Change query worker failed")
        })?
    })
}

#[tauri::command(root = "crate")]
pub async fn query_change_counts(
    app: tauri::AppHandle,
    project_id: String,
    queries: Vec<sdable_core::authority::ChangeListQuery>,
) -> Result<Vec<sdable_core::authority::ChangeCountProjection>, crate::response::CommandError> {
    count_read_result(
        async {
            crate::control_plane::blocking::run("Change query metadata", move || {
                let state = app.state::<RegistryState>();
                let project = ProjectId::from(project_id);
                ensure_registered_project(&state, &project)?;
                state.change.authority.read_owned(&project, |repository| {
                    repository.with_read_snapshot(|repository| {
                        repository.query_change_counts(&project, &queries, &epoch())
                    })
                })
            })
            .await
        }
        .await,
    )
}

pub(super) fn count_read_result<T>(
    result: Result<T, ErrorInput>,
) -> Result<T, crate::response::CommandError> {
    crate::command_error_scope!("query_changes", { result })
}

#[tauri::command(root = "crate")]
pub async fn read_change_summaries(
    app: tauri::AppHandle,
    project_id: String,
    change_ids: Vec<String>,
) -> Result<Vec<ChangeCard>, crate::response::CommandError> {
    crate::command_error_scope!("read_change_summaries", async {
        if change_ids.len() > 100 {
            return Err(ErrorInput::from("Change summary batch exceeds limit").into());
        }
        crate::control_plane::blocking::run("Change summary read", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            ensure_registered_project(&state, &project)?;
            let ids: Vec<_> = change_ids
                .into_iter()
                .map(sdable_core::authority::ChangeId::from)
                .collect();
            let items = read_cards(&state, &project, &ids)?.items;
            state.board_summaries.seed(&project, &items);
            Ok::<_, ErrorInput>(items)
        })
        .await
    })
}

#[tauri::command(root = "crate")]
pub async fn read_ready_requirement_summaries(
    app: tauri::AppHandle,
    project_id: String,
    change_ids: Vec<String>,
) -> Result<Vec<sdable_core::authority::ChangeRequirementSummary>, crate::response::CommandError> {
    crate::command_error_scope!("read_ready_requirement_summaries", async {
        if change_ids.len() > 100 {
            return Err(ErrorInput::from(
                "Change requirement summary batch exceeds limit",
            )
            .into());
        }
        crate::control_plane::blocking::run("Ready requirement summary read", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            ensure_registered_project(&state, &project)?;
            let ids: Vec<_> = change_ids
                .into_iter()
                .map(sdable_core::authority::ChangeId::from)
                .collect();
            state.change.authority.read_owned(&project, |repository| {
                repository.with_read_snapshot(|repository| {
                    repository.read_ready_requirement_summaries(&project, &ids)
                })
            })
        })
        .await
    })
}

fn attach_card_statuses(
    state: &RegistryState,
    repository: &sdable_core::authority_storage::AuthorityRepository,
    project: &ProjectId,
    cards: &mut [ChangeCard],
) -> Result<(), ErrorInput> {
    let running: Vec<_> = cards
        .iter()
        .filter(|card| card.change.stage == sdable_core::authority::Stage::Running)
        .map(|card| card.change.id.clone())
        .collect();
    let mut statuses = super::work_round::card_statuses(state, repository, project, &running)?;
    for card in cards {
        card.work_round = statuses.remove(&card.change.id);
    }
    Ok(())
}

pub(crate) fn read_cards(
    state: &RegistryState,
    project: &ProjectId,
    ids: &[ChangeId],
) -> Result<ChangeCardBatch, ErrorInput> {
    state.change.authority.read_owned(project, |repository| {
        repository.with_read_snapshot(|repository| read_cards_in(state, repository, project, ids))
    })
}

pub(crate) fn read_cards_in(
    state: &RegistryState,
    repository: &sdable_core::authority_storage::AuthorityRepository,
    project: &ProjectId,
    ids: &[ChangeId],
) -> Result<ChangeCardBatch, ErrorInput> {
    let mut batch = repository.read_change_cards(project, ids)?;
    attach_card_statuses(state, repository, project, &mut batch.items)?;
    Ok(batch)
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeSummarySync {
    project_id: String,
    revision: u64,
}

#[tauri::command(root = "crate")]
pub fn get_change_summary_sync_revisions(
    app: tauri::AppHandle,
    project_ids: Vec<String>,
) -> Vec<ChangeSummarySync> {
    let state = app.state::<RegistryState>();
    state
        .board_summaries
        .revisions(&project_ids)
        .into_iter()
        .map(|(project_id, revision)| ChangeSummarySync {
            project_id,
            revision,
        })
        .collect()
}
