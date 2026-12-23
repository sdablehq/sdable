use super::evidence_review_projection::DesktopSessionProjection;
use super::*;
use sdable_core::{
    authority::ChangeId,
    error::ErrorInput,
    runtime::{AttemptServiceBinding, RegisteredPreviewCapture},
    session::{AgentSession, SessionId, SessionSpace, SessionStore},
};

#[derive(Debug, Clone, Copy, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ProjectRelatedDomain {
    Session,
    Preview,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectRelatedProjection {
    revision: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    sessions: Option<Vec<DesktopSessionProjection>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    attempt_services: Option<Vec<AttemptServiceBinding>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    preview_captures: Option<Vec<RegisteredPreviewCapture>>,
}

#[tauri::command(root = "crate")]
pub async fn get_project_related_projection(
    app: tauri::AppHandle,
    project_id: String,
    domain: ProjectRelatedDomain,
    session_id: Option<String>,
    attempt_id: Option<String>,
    session_space: Option<SessionSpace>,
    capture_change_id: Option<String>,
    session_change_id: Option<String>,
) -> Result<ProjectRelatedProjection, crate::response::CommandError> {
    crate::command_error_scope!("get_project_projection", async {
        crate::control_plane::blocking::run("Project related projection read", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            ensure_registered_project(&state, &project)?;
            read_related(
                domain,
                vec![],
                |_| {
                    let selected = session_id.map(SessionId::from);
                    if selected.is_none() && session_space.is_none() && session_change_id.is_none()
                    {
                        return Err(ErrorInput::message(
                            "A Session navigation identity is required",
                        ));
                    }
                    state.change.authority.read_owned_ordered(
                        &project,
                        &state.projection_revision,
                        |repository, revision| {
                            if let Some(id) = selected {
                                let sessions = crate::agent_runtime::SessionController::read_in(
                                    repository,
                                    &project,
                                    &sdable_core::session::SessionReadScope::Family(id.clone()),
                                )?;
                                let family = family_for_project(&project, &sessions, &id)?;
                                return read_family_sessions(
                                    &project, &sessions, repository, family,
                                )
                                .map(|rows| (rows, revision));
                            }
                            if let Some(space) = session_space {
                                let sessions = crate::agent_runtime::SessionController::read_in(
                                    repository,
                                    &project,
                                    &sdable_core::session::SessionReadScope::SpaceNavigation(space),
                                )?;
                                return super::evidence_review_projection::build_navigation(
                                    &project,
                                    &sessions,
                                    sessions.sessions_for_project(&project),
                                    Vec::new(),
                                )
                                .map(|rows| (rows, revision));
                            }
                            if let Some(change) = session_change_id {
                                let change = ChangeId::from(change);
                                if repository
                                    .existing_change_ids(&project, std::slice::from_ref(&change))?
                                    .is_empty()
                                {
                                    return Ok((Vec::new(), revision));
                                }
                                let sessions = crate::agent_runtime::SessionController::read_in(
                                    repository,
                                    &project,
                                    &sdable_core::session::SessionReadScope::ChangeSummaries(vec![
                                        change.clone(),
                                    ]),
                                )?;
                                let family = sessions.sessions_for_project(&project);
                                let ids = family
                                    .iter()
                                    .map(|session| session.id.clone())
                                    .collect::<Vec<_>>();
                                let reviews = repository
                                    .review_session_summaries_for_sessions(&project, &ids)?;
                                return super::evidence_review_projection::build_navigation(
                                    &project, &sessions, family, reviews,
                                )
                                .map(|rows| (rows, revision));
                            }
                            Err(ErrorInput::message(
                                "A Session navigation identity is required",
                            ))
                        },
                    )
                },
                || {
                    let revision = state.next_projection_revision();
                    if let Some(change) = capture_change_id {
                        let runtime = state.runtime.snapshot(&project)?;
                        return Ok((
                            (
                                Vec::new(),
                                runtime.captures_for_change(&project, &ChangeId::from(change)),
                            ),
                            revision,
                        ));
                    }
                    let attempt = attempt_id
                        .map(sdable_core::authority::AttemptId::from)
                        .ok_or_else(|| {
                            ErrorInput::message("A Preview Attempt or Change is required")
                        })?;
                    let runtime = state.runtime.snapshot(&project)?;
                    let bindings = runtime.bindings_for_attempt(&attempt);
                    let captures = runtime.captures_for_attempt(&project, &attempt);
                    Ok((
                        (
                            preview_runtime::project_preview_bindings(&runtime, bindings),
                            captures,
                        ),
                        revision,
                    ))
                },
            )
        })
        .await
    })
}

fn read_related(
    domain: ProjectRelatedDomain,
    change_ids: Vec<String>,
    sessions: impl FnOnce(&[ChangeId]) -> Result<(Vec<DesktopSessionProjection>, u64), ErrorInput>,
    preview: impl FnOnce() -> Result<
        (
            (Vec<AttemptServiceBinding>, Vec<RegisteredPreviewCapture>),
            u64,
        ),
        ErrorInput,
    >,
) -> Result<ProjectRelatedProjection, ErrorInput> {
    let mut result = ProjectRelatedProjection {
        revision: 0,
        sessions: None,
        attempt_services: None,
        preview_captures: None,
    };
    let revision = match domain {
        ProjectRelatedDomain::Session => {
            if change_ids.len() > 100 {
                return Err(ErrorInput::from(
                    "Session related Change batch exceeds limit",
                ));
            }
            let ids: Vec<_> = change_ids.into_iter().map(ChangeId::from).collect();
            let (rows, revision) = sessions(&ids)?;
            result.sessions = Some(rows);
            revision
        }
        ProjectRelatedDomain::Preview => {
            let ((services, captures), revision) = preview()?;
            result.attempt_services = Some(services);
            result.preview_captures = Some(captures);
            revision
        }
    };
    result.revision = revision;
    Ok(result)
}

#[cfg(test)]
fn read_sessions(
    project: &ProjectId,
    sessions: &sdable_core::session::SessionStore,
    authority: &sdable_core::authority_storage::AuthorityRepository,
    ids: &[ChangeId],
) -> Result<Vec<DesktopSessionProjection>, ErrorInput> {
    let present = authority.existing_change_ids(project, ids)?;
    super::evidence_review_projection::build_navigation(
        project,
        sessions,
        sessions.navigation_sessions(project, &present, 50),
        authority.review_session_summaries(project)?,
    )
}

fn family_for_project(
    project: &ProjectId,
    sessions: &SessionStore,
    id: &SessionId,
) -> Result<Vec<AgentSession>, ErrorInput> {
    let target = sessions
        .session(id)
        .filter(|s| &s.project_id == project)
        .ok_or_else(|| ErrorInput::from("Session not found in Project"))?;
    Ok(sessions.family_sessions(&target.id))
}

fn read_family_sessions(
    project: &ProjectId,
    sessions: &SessionStore,
    authority: &sdable_core::authority_storage::AuthorityRepository,
    family: Vec<AgentSession>,
) -> Result<Vec<DesktopSessionProjection>, ErrorInput> {
    project_family(project, sessions, authority, family, None)
}

pub(super) fn project_family(
    project: &ProjectId,
    sessions: &SessionStore,
    authority: &sdable_core::authority_storage::AuthorityRepository,
    family: Vec<AgentSession>,
    requested: Option<&SessionId>,
) -> Result<Vec<DesktopSessionProjection>, ErrorInput> {
    let ids: std::collections::BTreeSet<_> = family
        .iter()
        .filter_map(|s| s.change_id().cloned())
        .collect();
    let ids: Vec<_> = ids.into_iter().collect();
    let present = authority.existing_change_ids(project, &ids)?;
    for id in &ids {
        if !present.contains(id) {
            return Err(sdable_core::authority::AuthorityError::ChangeNotFound(id.clone()).into());
        }
    }
    let selected: std::collections::BTreeSet<_> =
        family.iter().map(|session| session.id.clone()).collect();
    let reviews = authority.review_session_summaries_for_sessions(
        project,
        &selected.iter().cloned().collect::<Vec<_>>(),
    )?;
    let review_scope = reviews
        .iter()
        .any(|review| selected.contains(&review.session_id));
    let summaries = if review_scope {
        Some(crate::agent_runtime::SessionController::read_in(
            authority,
            project,
            &sdable_core::session::SessionReadScope::ChangeSummaries(ids),
        )?)
    } else {
        None
    };
    let source = summaries.as_ref().unwrap_or(sessions);
    let visible = if review_scope {
        source.sessions_for_project(project)
    } else {
        family
    };
    super::evidence_review_projection::build_session_projections(
        project, source, visible, reviews, requested,
    )
    .map(|rows| {
        rows.into_iter()
            .filter(|row| selected.contains(row.session_id()))
            .collect()
    })
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod bounded_tests;
