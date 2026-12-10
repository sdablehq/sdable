use super::*;
use crate::commands::project_plan_confirmation;
use sdable_core::initiative_plan::{
    InitiativeConfirmation, InitiativeConfirmationMember, InitiativeMemberRef,
    InitiativePlanMember, InitiativePlanTarget, InitiativePlanVersion, resolve_ancestors,
};
use sdable_core::session::{DefinitionPlanRepository, ProjectPlanConfirmation};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Bounded workers for new member Plans. Each member is one complete creation operation, so the
/// Project's existing save owners and storage writes still serialize the expensive boundaries.
const MEMBER_CREATION_LIMIT: usize = 4;

/// Test-support synchronization point for observing that two member creations start before either
/// finishes. It is compiled only into the Definition command probe.
#[cfg(feature = "definition-command-test-support")]
pub(crate) mod member_creation_sync {
    use std::sync::{Arc, Mutex, OnceLock};

    type Hook = Arc<dyn Fn(&str) + Send + Sync>;

    fn slot() -> &'static Mutex<Option<Hook>> {
        static SLOT: OnceLock<Mutex<Option<Hook>>> = OnceLock::new();
        SLOT.get_or_init(|| Mutex::new(None))
    }

    pub(crate) fn install(hook: Option<Hook>) {
        if let Ok(mut slot) = slot().lock() {
            *slot = hook;
        }
    }

    pub(super) fn observe(plan: &str) {
        let hook = slot().lock().ok().and_then(|slot| slot.clone());
        if let Some(hook) = hook {
            hook(plan);
        }
    }
}

pub(super) fn member_workers(jobs: usize) -> usize {
    let parallel = std::thread::available_parallelism().map_or(2, |value| value.get());
    jobs.min(parallel.clamp(2, MEMBER_CREATION_LIMIT))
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

/// Resolves one confirmed candidate version into new member Plans and existing Change
/// identities. An abandoned pending Plan leaves the effective graph instead of blocking it.
pub(super) fn resolve_confirmation_members(
    repository: &InitiativePlanRepository,
    plans: &DefinitionPlanRepository,
    group_command: &str,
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
                let member_command =
                    ProjectPlanConfirmation::member_command(group_command, plan_id);
                let owned_by_group = plans
                    .project_plan_confirmation(&member_command)
                    .map_err(ErrorInput::source)?
                    .is_some();
                if !owned_by_group
                    && let Some(existing) = repository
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

pub(super) struct MemberJob {
    pub(super) plan_id: String,
    pub(super) version_id: String,
    pub(super) fingerprint: String,
    pub(super) predecessors: Option<sdable_core::initiative_plan::InitiativePlanAncestors>,
}

pub(super) fn member_jobs(
    repository: &InitiativePlanRepository,
    plans: &DefinitionPlanRepository,
    version: &InitiativePlanVersion,
    pending: &[String],
    skipped: &[String],
) -> Result<Vec<MemberJob>, ErrorInput> {
    let draft = repository
        .read_draft(&version.initiative_id, Some(&version.version_id))
        .map_err(ErrorInput::source)?;
    // Compose baselines from the same effective graph as the whole-graph check and the final
    // initiative: an abandoned pending Plan leaves the graph together with all of its edges.
    let mut effective = version.clone();
    effective.members = checks::effective_members(
        &version.members,
        &skipped
            .iter()
            .cloned()
            .collect::<std::collections::BTreeSet<_>>(),
    )?;
    let version = &effective;
    let mut jobs = Vec::with_capacity(pending.len());
    for plan_id in pending {
        let member = version
            .members
            .iter()
            .find(|member| member.member.key() == plan_id)
            .ok_or_else(|| member_conflict(plan_id, None))?;
        let InitiativeMemberRef::Plan { version_id, .. } = &member.member else {
            return Err(member_conflict(plan_id, None));
        };
        let plan = plans
            .project_plan_version(version_id)
            .map_err(ErrorInput::source)?
            .filter(|plan| &plan.plan_id == plan_id)
            .ok_or_else(|| member_conflict(plan_id, None))?;
        let predecessors = if member.depends_on.is_empty() {
            None
        } else {
            Some(
                resolve_ancestors(
                    &version.initiative_id,
                    version,
                    &draft.destination_ref,
                    &draft.base_commit,
                    &member.depends_on,
                )
                .map_err(ErrorInput::source)?,
            )
        };
        jobs.push(MemberJob {
            plan_id: plan_id.clone(),
            version_id: plan.version_id.clone(),
            fingerprint: plan.fingerprint.clone(),
            predecessors,
        });
    }
    Ok(jobs)
}

/// Runs every new member Plan as one complete creation operation over a bounded worker set. A
/// member failure keeps its own diagnostic and does not stop the other members from settling.
#[expect(
    clippy::disallowed_methods,
    reason = "This bounded member worker owner spawns scoped threads and joins every settled member outcome before returning"
)]
pub(super) fn run_members<E>(
    jobs: &[MemberJob],
    execute: E,
) -> Result<Vec<InitiativeConfirmationMember>, ErrorInput>
where
    E: Fn(&MemberJob) -> Result<InitiativeConfirmationMember, ErrorInput> + Sync,
{
    if jobs.is_empty() {
        return Ok(Vec::new());
    }
    let outcomes = Mutex::new(vec![None; jobs.len()]);
    let next = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..member_workers(jobs.len()) {
            scope.spawn(|| {
                loop {
                    let index = next.fetch_add(1, Ordering::SeqCst);
                    let Some(job) = jobs.get(index) else {
                        return;
                    };
                    let outcome = execute(job);
                    if let Ok(mut outcomes) = outcomes.lock() {
                        outcomes[index] = Some(outcome);
                    }
                }
            });
        }
    });
    let outcomes = outcomes
        .into_inner()
        .map_err(|_| "Initiative member results lock poisoned")?;
    let mut members = Vec::with_capacity(outcomes.len());
    let mut failure = None;
    for outcome in outcomes.into_iter().flatten() {
        match outcome {
            Ok(member) => members.push(member),
            Err(error) => {
                failure.get_or_insert(error);
            }
        }
    }
    match failure {
        Some(error) => Err(error),
        None => Ok(members),
    }
}

fn create_members(
    state: &RegistryState,
    project: &ProjectId,
    plans: &DefinitionPlanRepository,
    repository: &InitiativePlanRepository,
    command_id: &str,
    version: &InitiativePlanVersion,
    pending: &[String],
    skipped: &[String],
) -> Result<Vec<InitiativeConfirmationMember>, ErrorInput> {
    let jobs = member_jobs(repository, plans, version, pending, skipped)?;
    run_members(&jobs, |job| {
        #[cfg(feature = "definition-command-test-support")]
        member_creation_sync::observe(&job.plan_id);
        project_plan_confirmation::create_initiative_member(
            state,
            project,
            plans,
            project_plan_confirmation::InitiativeMemberCreation {
                group_command: command_id,
                plan: &job.plan_id,
                version_id: &job.version_id,
                fingerprint: &job.fingerprint,
                predecessors: job.predecessors.clone(),
            },
        )
        .map(|change_id| InitiativeConfirmationMember {
            member_key: job.plan_id.clone(),
            change_id: change_id.as_str().to_owned(),
        })
    })
}

fn confirm(
    state: &RegistryState,
    project: &ProjectId,
    command_id: &str,
    initiative_plan_id: &str,
    version_id: &str,
    fingerprint: &str,
) -> Result<serde_json::Value, ErrorInput> {
    let database = crate::commands::definition_instructions::project_database_path(state, project)?;
    let repository =
        InitiativePlanRepository::open(&database, project).map_err(ErrorInput::source)?;
    let plans = DefinitionPlanRepository::open(&database, project).map_err(ErrorInput::source)?;
    if let Some(stored) = repository
        .confirmation_receipt(command_id, initiative_plan_id, version_id, fingerprint)
        .map_err(ErrorInput::source)?
    {
        return serde_json::to_value(stored).map_err(ErrorInput::from);
    }
    let group_key = format!("initiative-confirm:{command_id}");
    let _owner = loop {
        if let Some(owner) = crate::commands::definition_confirmation::SaveOwner::acquire_owned(
            &state.execution_registry,
            &state.sessions,
            project,
            &group_key,
        )? {
            break owner;
        }
        let admission = state
            .execution_registry
            .lock()
            .map_err(|_| "execution registry lock poisoned")?
            .definition_save_owners
            .get(&(project.clone(), group_key.clone()))
            .cloned();
        if let Some(admission) = admission {
            admission.wait();
        }
        if let Some(stored) = repository
            .confirmation_receipt(command_id, initiative_plan_id, version_id, fingerprint)
            .map_err(ErrorInput::source)?
        {
            return serde_json::to_value(stored).map_err(ErrorInput::from);
        }
    };
    if let Some(stored) = repository
        .confirmation_receipt(command_id, initiative_plan_id, version_id, fingerprint)
        .map_err(ErrorInput::source)?
    {
        return serde_json::to_value(stored).map_err(ErrorInput::from);
    }
    let (target, version) = repository
        .current_confirmation_candidate(initiative_plan_id, version_id, fingerprint)
        .map_err(ErrorInput::source)?;
    let (pending, skipped, mut resolved) = resolve_confirmation_members(
        &repository,
        &plans,
        command_id,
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
    let created = create_members(
        state,
        project,
        &plans,
        &repository,
        command_id,
        &version,
        &pending,
        &skipped,
    )?;
    resolved.extend(created);
    let previous_members = match &target {
        InitiativePlanTarget::Create => Vec::new(),
        InitiativePlanTarget::Revise { initiative_id } => {
            repository
                .read_initiative(initiative_id)
                .map_err(ErrorInput::source)?
                .members
        }
    };
    let initiative = repository
        .confirm_initiative(InitiativeConfirmation {
            command_id,
            initiative_plan_id,
            version_id,
            fingerprint,
            resolved: &resolved,
            skipped: &skipped,
        })
        .map_err(ErrorInput::source)?;
    let changed = previous_members
        .iter()
        .chain(&initiative.members)
        .map(|member| ChangeId::from(member.change_id.clone()))
        .collect::<Vec<_>>();
    emit_change_projection_invalidation(state, project);
    state.publish_change_summaries(project, &changed);
    publish_review(state, project, initiative_plan_id);
    serde_json::to_value(initiative).map_err(ErrorInput::from)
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

fn change_title(state: &RegistryState, project: &ProjectId, change: &str) -> Option<String> {
    state
        .change
        .authority
        .read_owned(project, |repository| {
            Ok(repository
                .change(project, &ChangeId::from(change.to_owned()))
                .ok()
                .map(|record| record.title))
        })
        .ok()
        .flatten()
}

fn member_title(
    plans: &DefinitionPlanRepository,
    state: &RegistryState,
    project: &ProjectId,
    member: &InitiativeMemberRef,
) -> Option<String> {
    match member {
        InitiativeMemberRef::Plan { version_id, .. } => plans
            .project_plan_version(version_id)
            .ok()
            .flatten()
            .and_then(|version| version.review.title),
        InitiativeMemberRef::Change { change_id, .. } => change_title(state, project, change_id),
    }
}

fn member_progress(
    state: &RegistryState,
    project: &ProjectId,
    plans: &DefinitionPlanRepository,
    command_id: &str,
    member: &InitiativePlanMember,
) -> Result<serde_json::Value, ErrorInput> {
    let key = member.member.key().to_owned();
    let title = member_title(plans, state, project, &member.member);
    let depends_on = serde_json::to_value(&member.depends_on).map_err(ErrorInput::from)?;
    let InitiativeMemberRef::Plan { plan_id, .. } = &member.member else {
        return Ok(serde_json::json!({
            "memberKey": key, "kind": "change", "title": title, "dependsOn": depends_on,
            "status": "existing", "commandId": null, "changeId": null, "action": null, "error": null,
        }));
    };
    let command = ProjectPlanConfirmation::member_command(command_id, plan_id);
    if let Some(saved) = plans
        .project_plan_confirmation(&command)
        .map_err(ErrorInput::source)?
    {
        let projection = project_plan_confirmation::projection(
            state,
            project,
            &saved,
            sdable_core::session_context::OutputLocale::EnUs,
        )?;
        let action = projection.get("action").cloned().unwrap_or_default();
        let error = projection.get("error").cloned().unwrap_or_default();
        let failed = saved.last_error.is_some()
            || action
                .get("status")
                .and_then(serde_json::Value::as_str)
                .is_some_and(|status| matches!(status, "failed" | "cancelled"));
        let completed = !failed
            && saved.change_id.is_some()
            && action
                .get("status")
                .and_then(serde_json::Value::as_str)
                .is_some_and(|status| status == "completed");
        let status = if failed {
            "failed"
        } else if completed {
            "completed"
        } else {
            "running"
        };
        return Ok(serde_json::json!({
            "memberKey": key, "kind": "plan", "title": title, "dependsOn": depends_on,
            "status": status, "commandId": command,
            "changeId": saved.change_id.as_ref().map(|id| id.as_str()),
            "action": action, "error": error,
        }));
    }
    let skipped = plans
        .project_plan_is_abandoned(plan_id)
        .map_err(ErrorInput::source)?;
    Ok(serde_json::json!({
        "memberKey": key, "kind": "plan", "title": title, "dependsOn": depends_on,
        "status": if skipped { "skipped" } else { "pending" },
        "commandId": null, "changeId": null, "action": null, "error": null,
    }))
}

/// The group command's current stage. A group made only of existing Changes enters association
/// directly; member work starts only after the whole-graph check admitted it.
pub(super) fn confirmation_stage(
    receipt: bool,
    total_plans: usize,
    completed_plans: usize,
    any_member_started: bool,
) -> &'static str {
    if receipt {
        "completed"
    } else if total_plans == 0 || completed_plans == total_plans {
        "associate"
    } else if any_member_started {
        "createMembers"
    } else {
        "prepareBaseline"
    }
}

fn progress(
    state: &RegistryState,
    project: &ProjectId,
    command_id: &str,
    initiative_plan_id: &str,
    version_id: &str,
) -> Result<serde_json::Value, ErrorInput> {
    let database = crate::commands::definition_instructions::project_database_path(state, project)?;
    let repository =
        InitiativePlanRepository::open(&database, project).map_err(ErrorInput::source)?;
    let plans = DefinitionPlanRepository::open(&database, project).map_err(ErrorInput::source)?;
    let stored = repository
        .replayed_initiative_command(command_id)
        .map_err(ErrorInput::source)?
        .filter(|initiative| {
            initiative.source.initiative_plan_id == initiative_plan_id
                && initiative.source.version_id == version_id
        });
    let current = match repository.read_draft(initiative_plan_id, Some(version_id)) {
        Ok(draft) => draft.current,
        Err(_) if stored.is_some() => None,
        Err(error) => return Err(ErrorInput::source(error)),
    };
    let Some(version) = current else {
        let initiative = stored.ok_or_else(|| {
            ErrorInput::message("The initiative candidate version is unavailable")
        })?;
        return Ok(serde_json::json!({
            "commandId": command_id, "initiativePlanId": initiative_plan_id,
            "versionId": version_id, "title": initiative.title,
            "stage": "completed", "completed": true, "failed": false,
            "completedNewPlans": 0, "totalNewPlans": 0,
            "initiative": initiative, "members": [],
        }));
    };
    let members = version
        .members
        .iter()
        .map(|member| member_progress(state, project, &plans, command_id, member))
        .collect::<Result<Vec<_>, _>>()?;
    let total = members
        .iter()
        .filter(|member| member["kind"] == "plan" && member["status"] != "skipped")
        .count();
    let completed = members
        .iter()
        .filter(|member| member["status"] == "completed")
        .count();
    let failed = members.iter().any(|member| member["status"] == "failed");
    let stage = confirmation_stage(
        stored.is_some(),
        total,
        completed,
        members.iter().any(|member| {
            member["kind"] == "plan"
                && member["status"] != "pending"
                && member["status"] != "skipped"
        }),
    );
    Ok(serde_json::json!({
        "commandId": command_id,
        "initiativePlanId": initiative_plan_id,
        "versionId": version_id,
        "title": version.title,
        "stage": stage,
        "completed": stored.is_some(),
        "failed": failed,
        "completedNewPlans": completed,
        "totalNewPlans": total,
        "initiative": stored,
        "members": members,
    }))
}

#[tauri::command(async, root = "crate")]
pub async fn read_initiative_confirmation_progress(
    state: State<'_, RegistryState>,
    project_id: String,
    command_id: String,
    initiative_plan_id: String,
    version_id: String,
) -> Result<serde_json::Value, crate::response::CommandError> {
    let app = state.app_handle.clone();
    crate::command_error_scope!("read_initiative_confirmation_progress", async {
        crate::control_plane::blocking::run("read_initiative_confirmation_progress", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            ensure_registered_project(&state, &project)?;
            progress(
                &state,
                &project,
                &command_id,
                &initiative_plan_id,
                &version_id,
            )
        })
        .await
    })
}
