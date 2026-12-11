use super::*;
use sdable_core::initiative_plan::{
    InitiativeAbandonment, InitiativeMemberRequest, InitiativePlanCreate, InitiativePlanDraft,
    InitiativePlanRepository, InitiativePlanTarget, InitiativePlanUpdate, InitiativeUpdate,
    can_cleanup_member,
};
use sdable_core::{authority::ChangeId, error::ErrorInput};
use std::path::Path;

#[path = "initiative_plan/checks.rs"]
mod checks;

#[path = "initiative_plan/confirmation.rs"]
pub(crate) mod confirmation;

#[path = "initiative_plan/canvas.rs"]
pub(crate) mod canvas;

pub(crate) fn evaluate_version(
    state: &RegistryState,
    project: &ProjectId,
    initiative_id: &str,
    version_id: &str,
) -> Result<sdable_core::initiative_plan::InitiativeCheckResult, ErrorInput> {
    checks::evaluate_for_confirmation(state, project, initiative_id, version_id, &[])
}

pub(crate) fn repository(
    state: &RegistryState,
    project: &ProjectId,
) -> Result<InitiativePlanRepository, ErrorInput> {
    let database = super::definition_instructions::project_database_path(state, project)?;
    InitiativePlanRepository::open(&database, project).map_err(ErrorInput::source)
}

pub(crate) fn publish_review(state: &RegistryState, project: &ProjectId, draft: &str) {
    let sessions = repository(state, project).and_then(|repository| {
        repository
            .review_sessions(draft)
            .map_err(ErrorInput::source)
    });
    match sessions {
        Ok(sessions) => {
            for session in sessions {
                crate::control_plane::session_realtime::publish_project_plan_view(
                    state,
                    project,
                    &sdable_core::session::SessionId::from(session),
                    draft,
                    None,
                );
            }
        }
        Err(error) => {
            let mut failure =
                sdable_core::error::ErrorScope::named("read_project_plan_entry").capture(error);
            crate::runtime_log::host_diagnostics::record_component(
                &mut failure,
                "initiative_review",
            );
        }
    }
}

pub(crate) fn resolve_base(
    git: &crate::git::GitSession,
    source: &Path,
    destination_ref: Option<String>,
) -> Result<(String, String), ErrorInput> {
    super::change_draft::resolve_change_ref(git, source, destination_ref)
}

pub(super) fn create_draft(
    database: &Path,
    project: &ProjectId,
    request_id: &str,
    title: &str,
    description: &str,
    target: &InitiativePlanTarget,
    destination_ref: &str,
    base_commit: &str,
    members: &[InitiativeMemberRequest],
    source_session: Option<&str>,
    source_turn: Option<&str>,
) -> Result<InitiativePlanDraft, ErrorInput> {
    let repository =
        InitiativePlanRepository::open(database, project).map_err(ErrorInput::source)?;
    repository
        .create_draft_with_source(
            InitiativePlanCreate {
                request_id,
                title,
                description,
                target,
                destination_ref,
                base_commit,
                members,
                source_session,
            },
            source_turn,
        )
        .map_err(ErrorInput::source)
}

pub(super) fn update_draft(
    database: &Path,
    project: &ProjectId,
    request_id: &str,
    initiative_id: &str,
    title: &str,
    description: &str,
    members: &[InitiativeMemberRequest],
) -> Result<serde_json::Value, ErrorInput> {
    let repository =
        InitiativePlanRepository::open(database, project).map_err(ErrorInput::source)?;
    let version = repository
        .update_draft(InitiativePlanUpdate {
            request_id,
            initiative_id,
            title,
            description,
            members,
        })
        .map_err(ErrorInput::source)?;
    serde_json::to_value(version).map_err(ErrorInput::from)
}

#[tauri::command(async, root = "crate")]
#[allow(clippy::too_many_arguments)]
pub async fn create_initiative_plan_draft(
    state: State<'_, RegistryState>,
    project_id: String,
    session_id: Option<String>,
    request_id: String,
    title: String,
    description: String,
    target: InitiativePlanTarget,
    destination_ref: Option<String>,
    members: Option<Vec<InitiativeMemberRequest>>,
) -> Result<serde_json::Value, crate::response::CommandError> {
    let app = state.app_handle.clone();
    crate::command_error_scope!("create_initiative_plan_draft", async {
        crate::control_plane::blocking::run("create_initiative_plan_draft", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            ensure_registered_project(&state, &project)?;
            let database = super::definition_instructions::project_database_path(&state, &project)?;
            let source = registered_project_source(&state, &project)?;
            let (destination, base) = state
                .git
                .execute_sync(|git| resolve_base(git, &source, destination_ref))?;
            create_draft(
                &database,
                &project,
                &request_id,
                &title,
                &description,
                &target,
                &destination,
                &base,
                &members.unwrap_or_default(),
                session_id.as_deref(),
                None,
            )
            .and_then(|draft| {
                publish_review(&state, &project, &draft.initiative_id);
                serde_json::to_value(draft).map_err(ErrorInput::from)
            })
        })
        .await
    })
}

#[tauri::command(async, root = "crate")]
#[allow(clippy::too_many_arguments)]
pub async fn update_initiative_plan_draft(
    state: State<'_, RegistryState>,
    project_id: String,
    request_id: String,
    initiative_id: String,
    title: String,
    description: String,
    members: Vec<InitiativeMemberRequest>,
) -> Result<serde_json::Value, crate::response::CommandError> {
    let app = state.app_handle.clone();
    crate::command_error_scope!("update_initiative_plan_draft", async {
        crate::control_plane::blocking::run("update_initiative_plan_draft", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            ensure_registered_project(&state, &project)?;
            let database = super::definition_instructions::project_database_path(&state, &project)?;
            let version = update_draft(
                &database,
                &project,
                &request_id,
                &initiative_id,
                &title,
                &description,
                &members,
            )?;
            publish_review(&state, &project, &initiative_id);
            Ok(version)
        })
        .await
    })
}

#[tauri::command(async, root = "crate")]
pub async fn read_initiative_plan_draft(
    state: State<'_, RegistryState>,
    project_id: String,
    initiative_id: String,
    version_id: Option<String>,
) -> Result<serde_json::Value, crate::response::CommandError> {
    let app = state.app_handle.clone();
    crate::command_error_scope!("read_initiative_plan_draft", async {
        crate::control_plane::blocking::run("read_initiative_plan_draft", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            ensure_registered_project(&state, &project)?;
            let draft = repository(&state, &project)?
                .read_draft(&initiative_id, version_id.as_deref())
                .map_err(ErrorInput::source)?;
            serde_json::to_value(draft).map_err(ErrorInput::from)
        })
        .await
    })
}

#[tauri::command(async, root = "crate")]
pub async fn list_initiative_plan_drafts(
    state: State<'_, RegistryState>,
    project_id: String,
) -> Result<serde_json::Value, crate::response::CommandError> {
    let app = state.app_handle.clone();
    crate::command_error_scope!("list_initiative_plan_drafts", async {
        crate::control_plane::blocking::run("list_initiative_plan_drafts", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            ensure_registered_project(&state, &project)?;
            let drafts = repository(&state, &project)?
                .list_drafts()
                .map_err(ErrorInput::source)?;
            serde_json::to_value(drafts).map_err(ErrorInput::from)
        })
        .await
    })
}

#[tauri::command(async, root = "crate")]
pub async fn read_initiative_plan_predecessors(
    state: State<'_, RegistryState>,
    project_id: String,
    initiative_id: String,
    direct_predecessors: Vec<String>,
) -> Result<serde_json::Value, crate::response::CommandError> {
    let app = state.app_handle.clone();
    crate::command_error_scope!("read_initiative_plan_predecessors", async {
        crate::control_plane::blocking::run("read_initiative_plan_predecessors", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            ensure_registered_project(&state, &project)?;
            let ancestors = repository(&state, &project)?
                .read_predecessors(&initiative_id, &direct_predecessors)
                .map_err(ErrorInput::source)?;
            serde_json::to_value(ancestors).map_err(ErrorInput::from)
        })
        .await
    })
}

#[tauri::command(async, root = "crate")]
pub async fn read_initiative_plan_baseline(
    state: State<'_, RegistryState>,
    project_id: String,
    initiative_id: String,
    direct_predecessors: Vec<String>,
) -> Result<serde_json::Value, crate::response::CommandError> {
    let app = state.app_handle.clone();
    crate::command_error_scope!("read_initiative_plan_baseline", async {
        crate::control_plane::blocking::run("read_initiative_plan_baseline", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            ensure_registered_project(&state, &project)?;
            let database = super::definition_instructions::project_database_path(&state, &project)?;
            let source = super::workspace_resolution::registered_project_source(&state, &project)?;
            let node = super::workspace_resolution::selected_node_command(&state)?;
            let resources = state.resource_dir.clone();
            state.git.execute_sync(|git| {
                super::predecessor_sync::read_baseline(
                    &super::predecessor_sync::BaselineInputs {
                        git,
                        source: &source,
                        database: &database,
                        project: &project,
                        resources: &resources,
                        node: node.as_deref(),
                    },
                    &initiative_id,
                    &direct_predecessors,
                )
            })
        })
        .await
    })
}

#[tauri::command(async, root = "crate")]
pub async fn abandon_initiative_plan_draft(
    state: State<'_, RegistryState>,
    project_id: String,
    initiative_id: String,
) -> Result<serde_json::Value, crate::response::CommandError> {
    let app = state.app_handle.clone();
    crate::command_error_scope!("abandon_initiative_plan_draft", async {
        crate::control_plane::blocking::run("abandon_initiative_plan_draft", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            ensure_registered_project(&state, &project)?;
            repository(&state, &project)?
                .abandon_draft(&initiative_id)
                .map_err(ErrorInput::source)?;
            publish_review(&state, &project, &initiative_id);
            Ok(serde_json::json!({"kind":"abandoned","initiativeId":initiative_id}))
        })
        .await
    })
}

#[tauri::command(async, root = "crate")]
pub async fn read_initiative(
    state: State<'_, RegistryState>,
    project_id: String,
    initiative_id: String,
) -> Result<serde_json::Value, crate::response::CommandError> {
    let app = state.app_handle.clone();
    crate::command_error_scope!("read_initiative", async {
        crate::control_plane::blocking::run("read_initiative", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            ensure_registered_project(&state, &project)?;
            let initiative = repository(&state, &project)?
                .read_initiative(&initiative_id)
                .map_err(ErrorInput::source)?;
            serde_json::to_value(initiative).map_err(ErrorInput::from)
        })
        .await
    })
}

#[tauri::command(async, root = "crate")]
pub async fn read_change_delete_impact(
    state: State<'_, RegistryState>,
    project_id: String,
    change_id: String,
) -> Result<
    Option<sdable_core::initiative_plan::InitiativeDeleteImpact>,
    crate::response::CommandError,
> {
    let app = state.app_handle.clone();
    crate::command_error_scope!("read_change_delete_impact", async {
        crate::control_plane::blocking::run("read_change_delete_impact", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            ensure_registered_project(&state, &project)?;
            repository(&state, &project)?
                .change_delete_impact(&change_id)
                .map_err(ErrorInput::source)
        })
        .await
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CleanupDisposition {
    Delete,
    Deleted,
    Retained(&'static str),
}

pub(super) fn cleanup_retryable(status: &str) -> bool {
    matches!(status, "pending" | "failed")
}

pub(super) fn cleanup_disposition(
    stage: sdable_core::authority::Stage,
    attempt_admitted: bool,
) -> CleanupDisposition {
    match stage {
        sdable_core::authority::Stage::Cancelled => CleanupDisposition::Deleted,
        _ if can_cleanup_member(stage, attempt_admitted) => CleanupDisposition::Delete,
        _ => CleanupDisposition::Retained("The Change is not eligible for deletion"),
    }
}

#[tauri::command(async, root = "crate")]
pub async fn evaluate_initiative_checks(
    state: State<'_, RegistryState>,
    project_id: String,
    initiative_id: String,
    version_id: Option<String>,
) -> Result<serde_json::Value, crate::response::CommandError> {
    let app = state.app_handle.clone();
    crate::command_error_scope!("evaluate_initiative_checks", async {
        crate::control_plane::blocking::run("evaluate_initiative_checks", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            ensure_registered_project(&state, &project)?;
            checks::evaluate(&state, &project, &initiative_id, version_id.as_deref())
        })
        .await
    })
}

#[tauri::command(async, root = "crate")]
pub async fn read_initiative_check(
    state: State<'_, RegistryState>,
    project_id: String,
    initiative_id: String,
    check_id: Option<String>,
) -> Result<serde_json::Value, crate::response::CommandError> {
    let app = state.app_handle.clone();
    crate::command_error_scope!("read_initiative_check", async {
        crate::control_plane::blocking::run("read_initiative_check", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            ensure_registered_project(&state, &project)?;
            checks::read(&state, &project, &initiative_id, check_id.as_deref())
        })
        .await
    })
}

async fn record_cleanup(
    app: &tauri::AppHandle,
    project: &ProjectId,
    command_id: &str,
    change_id: &str,
    status: &str,
    reason: Option<&str>,
) -> Result<(), ErrorInput> {
    let app = app.clone();
    let project = project.clone();
    let command_id = command_id.to_owned();
    let change_id = change_id.to_owned();
    let status = status.to_owned();
    let reason = reason.map(str::to_owned);
    crate::control_plane::blocking::run("record_initiative_cleanup", move || {
        let state = app.state::<RegistryState>();
        repository(&state, &project)?
            .record_cleanup_result(&command_id, &change_id, &status, reason.as_deref())
            .map(|_| ())
            .map_err(ErrorInput::source)
    })
    .await
}

#[tauri::command(async, root = "crate")]
pub async fn abandon_initiative(
    app: tauri::AppHandle,
    project_id: String,
    command_id: String,
    initiative_id: String,
    cleanup: Option<Vec<String>>,
) -> Result<serde_json::Value, crate::response::CommandError> {
    crate::command_error_scope!("abandon_initiative", async {
        let project = ProjectId::from(project_id);
        ensure_registered_project(&app.state::<RegistryState>(), &project)?;
        let abandonment = {
            let app = app.clone();
            let project = project.clone();
            let command_id = command_id.clone();
            let initiative_id = initiative_id.clone();
            let cleanup = cleanup.clone();
            crate::control_plane::blocking::run("abandon_initiative", move || {
                let state = app.state::<RegistryState>();
                let repository = repository(&state, &project)?;
                let original = repository
                    .read_initiative(&initiative_id)
                    .map_err(ErrorInput::source)?;
                let result = repository
                    .abandon_initiative(InitiativeAbandonment {
                        command_id: &command_id,
                        initiative_id: &initiative_id,
                        cleanup: cleanup.as_deref(),
                    })
                    .map_err(ErrorInput::source)?;
                let ids = original
                    .members
                    .iter()
                    .map(|member| ChangeId::from(member.change_id.clone()))
                    .collect::<Vec<_>>();
                state.publish_change_summaries(&project, &ids);
                publish_review(&state, &project, &initiative_id);
                crate::commands::orchestration::wake_candidates(&state, &project);
                Ok::<_, ErrorInput>(result)
            })
            .await?
        };
        for item in abandonment
            .cleanup
            .iter()
            .filter(|item| cleanup_retryable(&item.status))
        {
            let change_id = sdable_core::authority::ChangeId::from(item.change_id.clone());
            let record = {
                let state = app.state::<RegistryState>();
                match state.change.authority.read_owned(&project, |repo| {
                    repo.change(&project, &change_id).map_err(ErrorInput::from)
                }) {
                    Ok(record) => record,
                    Err(error) => {
                        record_cleanup(
                            &app,
                            &project,
                            &command_id,
                            &item.change_id,
                            "failed",
                            Some(&format!("{error:?}")),
                        )
                        .await?;
                        continue;
                    }
                }
            };
            match cleanup_disposition(record.stage, record.attempt_id.is_some()) {
                CleanupDisposition::Deleted => {
                    record_cleanup(
                        &app,
                        &project,
                        &command_id,
                        &item.change_id,
                        "deleted",
                        None,
                    )
                    .await?;
                    continue;
                }
                CleanupDisposition::Retained(reason) => {
                    record_cleanup(
                        &app,
                        &project,
                        &command_id,
                        &item.change_id,
                        "retained",
                        Some(reason),
                    )
                    .await?;
                    continue;
                }
                CleanupDisposition::Delete => {}
            }
            let outcome = crate::commands::change_draft::delete_change_result(
                app.clone(),
                project.as_str().to_owned(),
                item.change_id.clone(),
                record.revision,
                false,
            )
            .await;
            match outcome {
                Ok(_) => {
                    record_cleanup(
                        &app,
                        &project,
                        &command_id,
                        &item.change_id,
                        "deleted",
                        None,
                    )
                    .await?;
                }
                Err(error) => {
                    let disposition = app.state::<RegistryState>().change.authority.read_owned(
                        &project,
                        |repo| {
                            let current = repo
                                .change(&project, &change_id)
                                .map_err(ErrorInput::from)?;
                            Ok(cleanup_disposition(
                                current.stage,
                                current.attempt_id.is_some(),
                            ))
                        },
                    );
                    let (status, reason) = match disposition {
                        Ok(CleanupDisposition::Deleted) => ("deleted", None),
                        Ok(CleanupDisposition::Retained(reason)) => {
                            ("retained", Some(reason.to_owned()))
                        }
                        _ => ("failed", Some(format!("{error:?}"))),
                    };
                    record_cleanup(
                        &app,
                        &project,
                        &command_id,
                        &item.change_id,
                        status,
                        reason.as_deref(),
                    )
                    .await?;
                }
            }
        }
        let final_result = {
            let app = app.clone();
            let project = project.clone();
            crate::control_plane::blocking::run("read_initiative_abandonment", move || {
                let state = app.state::<RegistryState>();
                repository(&state, &project)?
                    .read_abandonment(&command_id)
                    .map_err(ErrorInput::source)?
                    .ok_or_else(|| "The initiative abandonment disappeared".into())
            })
            .await?
        };
        serde_json::to_value(final_result).map_err(ErrorInput::from)
    })
}

#[cfg(test)]
#[path = "initiative_plan/tests.rs"]
mod tests;
