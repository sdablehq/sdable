use super::*;
use sdable_core::initiative_plan::{
    InitiativeAbandonment, InitiativeConfirmation, InitiativeConfirmationMember,
    InitiativeDraftCreation, InitiativeMemberRef, InitiativeMemberRequest, InitiativePlanCreate,
    InitiativePlanDraft, InitiativePlanMember, InitiativePlanRepository, InitiativePlanTarget,
    InitiativePlanUpdate, InitiativeUpdate, can_cleanup_member,
};
use sdable_core::session::DefinitionPlanRepository;
use sdable_core::{authority::ChangeId, error::ErrorInput};
use std::path::Path;

#[path = "initiative_plan/checks.rs"]
mod checks;

#[path = "initiative_plan/delivery.rs"]
mod delivery;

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

fn individual_confirmation_conflict(plan: &str, existing: Option<&str>) -> ErrorInput {
    agents::tool_rejection_data(
        format!("This Plan member was already admitted for individual confirmation: {plan}"),
        serde_json::json!({
            "reason": "initiative-member-conflict",
            "member": plan,
            "existingChangeId": existing,
            "issues": [{
                "path": "members",
                "message": "The Plan has an individual confirmation command outside this initiative",
            }],
        }),
    )
}

fn member_conflict(member: &str, existing: Option<&str>) -> ErrorInput {
    agents::tool_rejection_data(
        format!(
            "Initiative confirmation cannot include {member}: {}",
            existing.map_or("the member is unavailable".to_owned(), |existing| {
                format!("it already belongs to {existing}")
            })
        ),
        serde_json::json!({
            "reason": "initiative-member-conflict",
            "member": member,
            "existingInitiativeId": existing,
            "issues": [{"path": "members", "message": "Member conflict"}],
        }),
    )
}

/// Resolves one confirmed candidate version into newly created Drafts and existing Change
/// identities. An abandoned pending Plan leaves the effective graph instead of blocking it.
pub(super) fn resolve_confirmation_members(
    repository: &InitiativePlanRepository,
    plans: &DefinitionPlanRepository,
    initiative_plan_id: &str,
    draft_target: &InitiativePlanTarget,
    members: &[InitiativePlanMember],
) -> Result<(Vec<String>, Vec<String>, Vec<InitiativeConfirmationMember>), ErrorInput> {
    let target = match draft_target {
        InitiativePlanTarget::Create => initiative_plan_id,
        InitiativePlanTarget::Revise { initiative_id } => initiative_id.as_str(),
    };
    let mapped = match draft_target {
        InitiativePlanTarget::Revise { initiative_id } => repository
            .read_initiative(initiative_id)
            .map_err(ErrorInput::source)?
            .mappings
            .into_iter()
            .map(|mapping| (mapping.plan_id, mapping.change_id))
            .collect::<std::collections::BTreeMap<_, _>>(),
        InitiativePlanTarget::Create => std::collections::BTreeMap::new(),
    };
    let mut pending = Vec::new();
    let mut skipped = Vec::new();
    let mut resolved = Vec::new();
    for member in members {
        match &member.member {
            InitiativeMemberRef::Plan {
                plan_id,
                version_id,
            } => {
                if let Some(change_id) = mapped.get(plan_id) {
                    resolved.push(InitiativeConfirmationMember {
                        member_key: member.member.key().to_owned(),
                        change_id: change_id.clone(),
                    });
                    continue;
                }
                if let Some(existing) = repository
                    .individual_plan_admission(plan_id)
                    .map_err(ErrorInput::source)?
                {
                    return Err(individual_confirmation_conflict(
                        plan_id,
                        existing.as_deref(),
                    ));
                }
                plans
                    .project_plan_version(version_id)
                    .map_err(ErrorInput::source)?
                    .filter(|plan| &plan.plan_id == plan_id)
                    .ok_or_else(|| member_conflict(plan_id, None))?;
                if plans
                    .project_plan_is_abandoned(plan_id)
                    .map_err(ErrorInput::source)?
                {
                    skipped.push(member.member.key().to_owned());
                } else {
                    pending.push(plan_id.clone());
                }
            }
            InitiativeMemberRef::Change { change_id, .. } => {
                if let Some(owner) = repository
                    .initiative_for_change(change_id)
                    .map_err(ErrorInput::source)?
                    && owner != target
                {
                    return Err(member_conflict(change_id, Some(&owner)));
                }
                resolved.push(InitiativeConfirmationMember {
                    member_key: change_id.clone(),
                    change_id: change_id.clone(),
                });
            }
        }
    }
    Ok((pending, skipped, resolved))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CleanupDisposition {
    Delete,
    Deleted,
    Retained(&'static str),
}

/// A retry after the Delete committed but its result was not recorded must settle as `deleted`
/// from the Change's terminal `Cancelled` stage instead of downgrading it to `retained`.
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

fn confirm(
    state: &RegistryState,
    project: &ProjectId,
    command_id: &str,
    initiative_plan_id: &str,
    version_id: &str,
    fingerprint: &str,
) -> Result<serde_json::Value, ErrorInput> {
    let database = super::definition_instructions::project_database_path(state, project)?;
    let repository =
        InitiativePlanRepository::open(&database, project).map_err(ErrorInput::source)?;
    let plans = DefinitionPlanRepository::open(&database, project).map_err(ErrorInput::source)?;
    if let Some(stored) = repository
        .confirmation_receipt(command_id, initiative_plan_id, version_id, fingerprint)
        .map_err(ErrorInput::source)?
    {
        let delivery = delivery::deliver_members(
            state,
            project,
            &plans,
            &repository,
            command_id,
            initiative_plan_id,
            version_id,
            &stored,
        );
        publish_review(state, project, initiative_plan_id);
        delivery?;
        return serde_json::to_value(stored).map_err(ErrorInput::from);
    }
    let (target, version) = repository
        .current_confirmation_candidate(initiative_plan_id, version_id, fingerprint)
        .map_err(ErrorInput::source)?;

    let (pending, skipped, resolved) = resolve_confirmation_members(
        &repository,
        &plans,
        initiative_plan_id,
        &target,
        &version.members,
    )?;
    let check = checks::evaluate_for_confirmation(
        state,
        project,
        initiative_plan_id,
        version_id,
        &skipped,
    )?;
    checks::require_passed(&check)?;
    let draft_basis = if pending.is_empty() {
        None
    } else {
        let source = registered_project_source(state, project)?;
        let (observation, pin) = state.git.execute_sync(|git| {
            let observation = observe_member_draft(git, &source)?;
            let formal =
                super::change_draft::check_draft_workflow(git, &source, &observation.commit)?;
            let pin =
                super::change_draft::retain_formal_pin(git, &source, &state.resource_dir, formal)?;
            Ok::<_, ErrorInput>((observation, pin))
        })?;
        let principles = state
            .change
            .behavior
            .snapshot(project)?
            .selected_optional_keys(project, &[])
            .map_err(ErrorInput::message)?;
        Some((observation, principles, pin))
    };
    let previous_members = match &target {
        InitiativePlanTarget::Create => Vec::new(),
        InitiativePlanTarget::Revise { initiative_id } => {
            repository
                .read_initiative(initiative_id)
                .map_err(ErrorInput::source)?
                .members
        }
    };
    let initiative = commit_checked_initiative(
        &repository,
        InitiativeConfirmation {
            command_id,
            initiative_plan_id,
            version_id,
            fingerprint,
            resolved: &resolved,
            skipped: &skipped,
        },
        draft_basis.as_ref().map(
            |(observation, principle_keys, pin)| InitiativeDraftCreation {
                member_keys: &pending,
                observation,
                principle_keys,
                governance_pin: pin.as_deref(),
            },
        ),
    )?;
    let delivery = delivery::deliver_members(
        state,
        project,
        &plans,
        &repository,
        command_id,
        initiative_plan_id,
        version_id,
        &initiative,
    );
    let changed = previous_members
        .iter()
        .chain(&initiative.members)
        .map(|member| ChangeId::from(member.change_id.clone()))
        .collect::<Vec<_>>();
    emit_change_projection_invalidation(state, project);
    state.publish_change_summaries(project, &changed);
    publish_review(state, project, initiative_plan_id);
    delivery?;
    serde_json::to_value(initiative).map_err(ErrorInput::from)
}

pub(super) fn commit_checked_initiative(
    repository: &InitiativePlanRepository,
    input: InitiativeConfirmation<'_>,
    creation: Option<InitiativeDraftCreation<'_>>,
) -> Result<sdable_core::initiative_plan::Initiative, ErrorInput> {
    match creation {
        Some(creation) => repository.confirm_initiative_with_drafts(input, creation),
        None => repository.confirm_initiative(input),
    }
    .map_err(ErrorInput::source)
}

fn observe_member_draft(
    git: &crate::git::GitSession,
    source: &Path,
) -> Result<sdable_core::authority::DraftGitObservation, ErrorInput> {
    let (ref_name, commit) = super::change_draft::resolve_change_ref(git, source, None)?;
    Ok(sdable_core::authority::DraftGitObservation { ref_name, commit })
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

#[tauri::command(async, root = "crate")]
#[allow(clippy::too_many_arguments)]
pub async fn confirm_initiative(
    state: State<'_, RegistryState>,
    project_id: String,
    command_id: String,
    initiative_plan_id: String,
    version_id: String,
    fingerprint: String,
) -> Result<serde_json::Value, crate::response::CommandError> {
    let app = state.app_handle.clone();
    crate::command_error_scope!("confirm_initiative", async {
        crate::control_plane::blocking::run("confirm_initiative", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            ensure_registered_project(&state, &project)?;
            confirm(
                &state,
                &project,
                &command_id,
                &initiative_plan_id,
                &version_id,
                &fingerprint,
            )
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
