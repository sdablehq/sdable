use super::*;
use sdable_core::{authority::ChangeListQuery, error::ErrorInput};

fn project_read_result<T>(
    result: Result<T, ErrorInput>,
) -> Result<T, crate::response::CommandError> {
    crate::command_error_scope!("get_project_projection", { result })
}
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeNavigationSummary {
    project_id: ProjectId,
    id: sdable_core::authority::ChangeId,
    title: String,
    stage: sdable_core::authority::Stage,
    revision: u64,
}

#[tauri::command(root = "crate")]
pub async fn get_change_navigation_summary(
    app: tauri::AppHandle,
    project_id: String,
    change_id: String,
) -> Result<ChangeNavigationSummary, crate::response::CommandError> {
    project_read_result(
        crate::control_plane::blocking::run("Read Change navigation identity", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            let change = sdable_core::authority::ChangeId::from(change_id);
            ensure_registered_project(&state, &project)?;
            let (title, stage, revision) = state
                .change
                .authority
                .read_owned(&project, |repo| repo.change_navigation_summary(&change))?;
            Ok(ChangeNavigationSummary {
                project_id: project,
                id: change,
                title,
                stage,
                revision,
            })
        })
        .await,
    )
}

#[cfg(test)]
#[path = "project_surface_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "project_projection_error_tests.rs"]
mod error_contract;

#[tauri::command(root = "crate")]
pub async fn get_session_navigation_projection(
    app: tauri::AppHandle,
    project_id: String,
    session_id: String,
) -> Result<
    super::evidence_review_projection::DesktopSessionProjection,
    crate::response::CommandError,
> {
    project_read_result(
        async {
            crate::control_plane::blocking::run("Session navigation read", move || {
                read_session_navigation(
                    &app.state::<RegistryState>().change.authority,
                    &ProjectId::from(project_id),
                    &sdable_core::session::SessionId::from(session_id),
                )
            })
            .await
        }
        .await,
    )
}

fn read_session_navigation(
    authorities: &crate::control_plane::change::ProjectAuthorityRegistry,
    project: &ProjectId,
    id: &sdable_core::session::SessionId,
) -> Result<super::evidence_review_projection::DesktopSessionProjection, ErrorInput> {
    authorities.read_owned(project, |authority| {
        authority.with_read_snapshot(|repository| {
            let sessions = crate::agent_runtime::SessionController::read_in(
                repository,
                project,
                &sdable_core::session::SessionReadScope::Family(id.clone()),
            )?;
            let target = sessions
                .session(id)
                .filter(|s| &s.project_id == project)
                .ok_or_else(|| ErrorInput::from("Session not found in Project"))?;
            let projection = super::project_related_projection::project_family(
                project,
                &sessions,
                repository,
                sessions.family_sessions(&target.id),
                Some(id),
            )?
            .into_iter()
            .find(|row| row.session_id() == &target.id)
            .ok_or_else(|| ErrorInput::from("Session navigation projection unavailable"))?;
            let work_round = super::evidence_review_projection::work_round_membership(
                repository, project, &target,
            )?;
            Ok(projection.with_work_round(work_round))
        })
    })
}

#[tauri::command(root = "crate")]
pub async fn get_change_query_matches(
    app: tauri::AppHandle,
    project_id: String,
    change_ids: Vec<String>,
    queries: Vec<ChangeListQuery>,
) -> Result<Vec<Vec<sdable_core::authority::ChangeId>>, crate::response::CommandError> {
    project_read_result(
        crate::control_plane::blocking::run("Change query membership read", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            ensure_registered_project(&state, &project)?;
            let ids: Vec<_> = change_ids
                .into_iter()
                .map(sdable_core::authority::ChangeId::from)
                .collect();
            state.change.authority.read_owned(&project, |authority| {
                authority
                    .match_change_queries(&project, &queries, &ids)
                    .map_err(ErrorInput::from)
            })
        })
        .await,
    )
}

#[tauri::command(root = "crate")]
pub async fn get_project_session_page(
    app: tauri::AppHandle,
    project_id: String,
    cursor: Option<sdable_core::session::SessionNavigationCursor>,
) -> Result<sdable_core::session::ProjectSessionListPage, crate::response::CommandError> {
    project_read_result(
        crate::control_plane::blocking::run("Session navigation page", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            ensure_registered_project(&state, &project)?;
            state
                .sessions
                .project_session_list(&project, cursor.as_ref())
        })
        .await,
    )
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DesktopRailChangePage {
    #[serde(flatten)]
    page: sdable_core::authority::RailChangePage,
    sessions: Vec<RailSessionRow>,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct RailSessionRow {
    session: sdable_core::session::AgentSession,
    active_turn: bool,
    unread_count: usize,
    evidence_review: bool,
}

#[tauri::command(root = "crate")]
pub async fn get_session_rail_changes(
    app: tauri::AppHandle,
    project_id: String,
    cursor: Option<String>,
) -> Result<DesktopRailChangePage, crate::response::CommandError> {
    project_read_result(
        crate::control_plane::blocking::run("Session Rail Change page", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            ensure_registered_project(&state, &project)?;
            state.change.authority.read_owned(&project, |repository| {
                let (page, cards) = repository.with_read_snapshot(|repository| {
                    let page = read_rail_changes(repository, &project, cursor)?;
                    let ids: Vec<_> = page
                        .page
                        .items
                        .iter()
                        .map(|item| item.change.id.clone())
                        .collect();
                    let cards = if ids.is_empty() {
                        Vec::new()
                    } else {
                        repository.read_change_cards(&project, &ids)?.items
                    };
                    Ok((page, cards))
                })?;
                state.board_summaries.seed(&project, &cards);
                Ok(page)
            })
        })
        .await,
    )
}

fn read_rail_changes(
    repository: &sdable_core::authority_storage::AuthorityRepository,
    project: &ProjectId,
    cursor: Option<String>,
) -> Result<DesktopRailChangePage, ErrorInput> {
    let page = super::work_round::rail_change_page_in(repository, project, cursor)?;
    if page.items.is_empty() {
        return Ok(DesktopRailChangePage {
            page,
            sessions: vec![],
        });
    }
    let changes = page
        .items
        .iter()
        .map(|item| item.change.id.clone())
        .collect();
    let navigation = agent_runtime::SessionController::read_in(
        repository,
        project,
        &sdable_core::session::SessionReadScope::RailChangeFamilies(changes),
    )?;
    let rows = navigation.sessions_for_project(project);
    let ids: Vec<_> = rows.iter().map(|row| row.id.clone()).collect();
    let reviews = repository.review_session_summaries_for_sessions(project, &ids)?;
    let reviews: std::collections::BTreeMap<_, _> = reviews
        .into_iter()
        .map(|review| (review.session_id.clone(), review))
        .collect();
    let sessions = rows
        .into_iter()
        .filter_map(|session| {
            let facts = navigation.navigation_facts(&session);
            let evidence_review = session.trigger
                == Some(sdable_core::session::AgentTrigger::EvidenceReview)
                || reviews.get(&session.id).is_some_and(|review| {
                    session.change_id() == Some(&review.change_id)
                        && session.attempt_id.as_ref() == Some(&review.attempt_id)
                        && session.parent_session_id.is_none()
                });
            (facts.established || evidence_review).then_some(RailSessionRow {
                session,
                evidence_review,
                active_turn: facts.active_turn,
                unread_count: facts.unread_count,
            })
        })
        .collect();
    Ok(DesktopRailChangePage { page, sessions })
}

#[cfg(test)]
#[path = "project_surface_read_tests.rs"]
mod read_tests;
