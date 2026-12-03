use crate::RegistryState;
use sdable_core::error::ErrorInput;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AppExitRequest {
    pub request_id: String,
    pub revision: u64,
    pub steps: Vec<sdable_core::action::ActionStep>,
    pub agent_turn_count: usize,
    pub process_count: usize,
    pub preview_count: usize,
    pub project_count: usize,
    pub blockers: Vec<AppExitBlocker>,
    pub phase: AppExitPhase,
    pub close_stage: AppCloseStage,
    pub close_intent: AppCloseIntent,
    pub failures: Vec<String>,
    pub notices: Vec<String>,
    pub diagnostics: Vec<crate::response::AppResponse>,
    #[serde(skip_serializing)]
    pub scope_identity: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum AppCloseStage {
    #[default]
    Running,
    Quiescing,
    Closing,
    Terminated,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum AppCloseIntent {
    #[default]
    Exit,
    Update,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum AppExitPhase {
    AwaitingConfirmation,
    WaitingForPreparation,
    AwaitingDecision,
    StoppingWork,
    DisconnectingAgents,
    Finishing,
    Forcing,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AppExitBlocker {
    pub kind: &'static str,
    pub title: String,
    pub context: Option<String>,
}

impl AppExitRequest {
    pub(crate) fn empty(phase: AppExitPhase) -> Self {
        Self {
            request_id: String::new(),
            revision: 0,
            steps: Vec::new(),
            agent_turn_count: 0,
            process_count: 0,
            preview_count: 0,
            project_count: 0,
            blockers: Vec::new(),
            phase,
            close_stage: AppCloseStage::Running,
            close_intent: AppCloseIntent::Exit,
            failures: Vec::new(),
            notices: Vec::new(),
            diagnostics: Vec::new(),
            scope_identity: String::new(),
        }
    }

    pub(crate) fn is_active(&self) -> bool {
        self.agent_turn_count > 0 || self.process_count > 0 || self.preview_count > 0
    }
}

#[path = "exit_coordinator.rs"]
mod coordinator;
pub(crate) use coordinator::{ExitCoordinator, ExitDecision};

pub(crate) fn pending_session_turns(
    store: &sdable_core::session::SessionStore,
    project: &sdable_core::ProjectId,
) -> Vec<sdable_core::session::AgentTurn> {
    let mut turns = std::collections::BTreeMap::new();
    for session in store.sessions_for_project(project) {
        if let Some(turn) = store.active_turn_for_session(&session.id) {
            turns.insert(turn.id.clone(), turn);
        }
    }
    turns.into_values().collect()
}

fn action_interrupts_exit(
    kind: sdable_core::action::ActionKey,
    status: sdable_core::action::ActionStatus,
) -> bool {
    status == sdable_core::action::ActionStatus::Active
        && !matches!(
            kind,
            sdable_core::action::ActionKey::AgentTurn
                | sdable_core::action::ActionKey::DefineChange
        )
}

pub(crate) fn snapshot(state: &RegistryState) -> Result<AppExitRequest, ErrorInput> {
    work_snapshot(state, false)
}

pub(crate) fn exit_activity(state: &RegistryState) -> Result<AppExitRequest, ErrorInput> {
    work_snapshot(state, true)
}

fn work_snapshot(
    state: &RegistryState,
    include_queued: bool,
) -> Result<AppExitRequest, ErrorInput> {
    use sdable_core::session::{SessionReadScope, SessionStore};
    let registered_projects = state
        .registry
        .lock()
        .map_err(|_| "project registry lock poisoned")?
        .projects()
        .to_vec();
    let projects = state.change.authority.projects()?;
    let trace =
        cfg!(debug_assertions) && std::env::var("SDABLE_TRACE_EXIT_SNAPSHOT").as_deref() == Ok("1");
    let mut active_turns = state.sessions.active_turn_sessions()?;
    let mut turn_ids = state.sessions.active_turn_identity_keys()?;
    let mut queued_sessions = Vec::new();
    for project in &projects {
        if !include_queued {
            for turn in pending_session_turns(&state.sessions.snapshot(project)?, project) {
                turn_ids.push(format!(
                    "{}:{}:{}",
                    project.as_str(),
                    turn.session_id.as_str(),
                    turn.id.as_str()
                ));
                active_turns.push((project.clone(), turn.session_id));
            }
            continue;
        }
        if !state.sessions.project_store_registered(project) {
            continue;
        }
        let path = state.sessions.store_path(project)?;
        for session in SessionStore::project_stop_candidate_ids_owned(&path, project)? {
            let recent = state
                .sessions
                .read_scope(project, &SessionReadScope::LatestTurn(session.clone()))?;
            if let Some(turn) = recent.active_turn_for_session(&session) {
                turn_ids.push(format!(
                    "{}:{}:{}",
                    project.as_str(),
                    session.as_str(),
                    turn.id.as_str()
                ));
                active_turns.push((project.clone(), session));
            } else {
                queued_sessions.push((project.clone(), session));
            }
        }
    }
    active_turns.sort();
    active_turns.dedup();
    turn_ids.sort();
    turn_ids.dedup();
    let agent_turn_count = active_turns.len();
    #[cfg(debug_assertions)]
    let (_, trace_turns, turns_error) = if trace {
        trace_turn_sample(state.sessions.active_turn_diagnostics())
    } else {
        (agent_turn_count, None, None)
    };
    let mut trace_actions = Vec::new();
    let mut active_actions = Vec::new();
    let mut trace_runtimes = Vec::new();
    let action_counts = {
        projects
            .iter()
            .map(|project_id| {
                let actions = state.change.authority.read_owned(project_id, |authority| {
                    authority.with_read_snapshot(|authority| {
                        let actions = authority.active_project_actions(project_id)?;
                        super::change::project_accept_actions(authority, project_id, actions)
                    })
                })?;
                Ok(actions
                    .executions_for_project(project_id)
                    .into_iter()
                    .filter(|execution| action_interrupts_exit(execution.kind, execution.status))
                    .inspect(|execution| {
                        active_actions.push(execution.clone());
                        if trace {
                            trace_actions.push(serde_json::json!({
                                "id": execution.id, "sessionId": execution.session_id,
                                "kind": execution.kind, "status": execution.status
                            }));
                        }
                    })
                    .count())
            })
            .collect::<Result<Vec<_>, ErrorInput>>()?
    };
    let preview_bindings = pending_project_previews(state)?;
    if trace {
        for binding in &preview_bindings {
            trace_runtimes.push(serde_json::json!({"projectId": binding.project_id, "changeId": binding.change_id, "attemptId": binding.attempt_id, "serviceId": binding.service_id, "state": binding.state}));
        }
    }
    let (starting_counts, starting_projects, stopping_projects) = {
        let registry = state
            .execution_registry
            .lock()
            .map_err(|_| "execution registry lock poisoned")?;
        (
            registry.starting_projects.values().copied().sum::<u32>() as usize,
            registry
                .starting_projects
                .keys()
                .cloned()
                .collect::<std::collections::BTreeSet<_>>(),
            registry.stopping_projects.clone(),
        )
    };
    let _agent_connection_count = state.sessions.connection_work_count()?;
    let executor_process_count = crate::control_plane::process::active_process_count();
    let action_count = action_counts.iter().sum::<usize>();
    let runtime_count = preview_bindings.len();
    let finite_work_count = (action_count + queued_sessions.len())
        .max(starting_counts)
        .max(stopping_projects.len())
        .max(executor_process_count);
    let mut active_projects = projects
        .iter()
        .enumerate()
        .filter(|(index, project_id)| {
            action_counts[*index] > 0
                || preview_bindings
                    .iter()
                    .any(|binding| &binding.project_id == *project_id)
                || state.sessions.has_project_turns(project_id)
                || stopping_projects.contains(project_id)
                || starting_projects.contains(project_id)
        })
        .map(|(_, project)| project.clone())
        .collect::<std::collections::BTreeSet<_>>();
    active_projects.extend(
        preview_bindings
            .iter()
            .map(|binding| binding.project_id.clone()),
    );
    active_projects.extend(active_turns.iter().map(|(project, _)| project.clone()));
    active_projects.extend(queued_sessions.iter().map(|(project, _)| project.clone()));
    let project_count = active_projects.len();
    let mut action_ids = active_actions
        .iter()
        .map(|execution| {
            format!(
                "{}:{}",
                execution.project_id.as_str(),
                execution.id.as_str()
            )
        })
        .collect::<Vec<_>>();
    action_ids.extend(
        queued_sessions
            .iter()
            .map(|(project, session)| format!("queued:{}:{}", project.as_str(), session.as_str())),
    );
    let mut preview_ids = preview_bindings
        .iter()
        .map(|binding| {
            format!(
                "{}:{}:{}:{}",
                binding.project_id.as_str(),
                binding.change_id.as_str(),
                binding.attempt_id.as_str(),
                binding.service_id.as_str()
            )
        })
        .collect::<Vec<_>>();
    let mut process_ids = crate::control_plane::process::active_process_ids()?;
    turn_ids.sort();
    action_ids.sort();
    preview_ids.sort();
    process_ids.sort();
    let scope_identity = serde_json::to_string(&(
        &turn_ids,
        &action_ids,
        &preview_ids,
        &starting_projects,
        &stopping_projects,
        &process_ids,
    ))
    .map_err(ErrorInput::from)?;
    let mut sessions = std::collections::BTreeMap::new();
    for (project, id) in &active_turns {
        let session = state
            .sessions
            .read_scope(project, &SessionReadScope::Index)?
            .session(id)
            .ok_or("Active Session has no Project-owned record")?;
        sessions.insert((project.clone(), id.clone()), session);
    }
    let change_ids = active_actions
        .iter()
        .filter_map(|execution| {
            execution
                .change_id
                .clone()
                .map(|id| (execution.project_id.clone(), id))
        })
        .chain(
            preview_bindings
                .iter()
                .map(|binding| (binding.project_id.clone(), binding.change_id.clone())),
        )
        .chain(sessions.iter().filter_map(|((project, _), session)| {
            session.change_id().cloned().map(|id| (project.clone(), id))
        }))
        .collect::<std::collections::BTreeSet<_>>();
    let mut change_titles = std::collections::BTreeMap::new();
    for (project, id) in change_ids {
        if let Some(title) = state.change.authority.read_owned(&project, |authority| {
            authority
                .change_title(&project, &id)
                .map_err(ErrorInput::from)
        })? {
            change_titles.insert((project, id), title);
        }
    }
    let project_name = |id: &sdable_core::ProjectId| {
        registered_projects
            .iter()
            .find(|project| &project.id == id)
            .map(|project| project.name.clone())
            .unwrap_or_else(|| id.as_str().to_string())
    };
    let change_name = |project: &sdable_core::ProjectId, id: &sdable_core::authority::ChangeId| {
        change_titles
            .get(&(project.clone(), id.clone()))
            .cloned()
            .unwrap_or_else(|| id.as_str().to_string())
    };
    let mut blockers = Vec::new();
    let mut represented_projects = std::collections::BTreeSet::new();
    for (project, session) in queued_sessions {
        represented_projects.insert(project.clone());
        blockers.push(AppExitBlocker {
            kind: "execution",
            title: session.as_str().to_owned(),
            context: Some(project_name(&project)),
        });
    }
    for (project_id, session_id) in active_turns {
        represented_projects.insert(project_id.clone());
        let session = sessions
            .get(&(project_id.clone(), session_id.clone()))
            .cloned();
        let context = session
            .as_ref()
            .and_then(|session| session.change_id())
            .map(|id| {
                format!(
                    "{} · {}",
                    project_name(&project_id),
                    change_name(&project_id, id)
                )
            })
            .unwrap_or_else(|| project_name(&project_id));
        blockers.push(AppExitBlocker {
            kind: "session",
            title: session
                .and_then(|session| session.title)
                .filter(|title| !title.trim().is_empty())
                .unwrap_or_else(|| session_id.as_str().to_string()),
            context: Some(context),
        });
    }
    for execution in active_actions {
        represented_projects.insert(execution.project_id.clone());
        blockers.push(AppExitBlocker {
            kind: "execution",
            title: execution.title,
            context: Some(
                execution
                    .change_id
                    .as_ref()
                    .map(|id| {
                        format!(
                            "{} · {}",
                            project_name(&execution.project_id),
                            change_name(&execution.project_id, id)
                        )
                    })
                    .unwrap_or_else(|| project_name(&execution.project_id)),
            ),
        });
    }
    for binding in &preview_bindings {
        represented_projects.insert(binding.project_id.clone());
        blockers.push(AppExitBlocker {
            kind: "preview",
            title: binding.service_id.as_str().to_string(),
            context: Some(format!(
                "{} · {}",
                project_name(&binding.project_id),
                change_name(&binding.project_id, &binding.change_id)
            )),
        });
    }
    if executor_process_count > action_count {
        for pid in crate::control_plane::process::active_process_ids()? {
            blockers.push(AppExitBlocker {
                kind: "process",
                title: format!("PID {pid}"),
                context: None,
            });
        }
    }
    for project_id in starting_projects.union(&stopping_projects) {
        if !represented_projects.contains(project_id) {
            blockers.push(AppExitBlocker {
                kind: "execution",
                title: project_name(project_id),
                context: None,
            });
        }
    }
    #[cfg(debug_assertions)]
    if trace {
        eprintln!(
            "SDABLE_EXIT_SNAPSHOT {}",
            serde_json::json!({
                "timestampMs": super::now_ms().ok(),
                "agentTurnCount": agent_turn_count, "turns": trace_turns, "turnsError": turns_error,
                "actions": trace_actions, "actionCounts": action_counts,
                "runtimeBindings": trace_runtimes, "previewCount": runtime_count,
                "startingCount": starting_counts, "startingProjects": starting_projects,
                "stoppingProjects": stopping_projects, "executorProcessCount": executor_process_count,
                "supplementalExecutorPids": crate::control_plane::process::active_process_ids()
                    .map_err(|error| crate::response::diagnostic("resolve_app_exit", error)),
                "agentConnectionCount": _agent_connection_count,
                "processCount": finite_work_count, "projectCount": project_count
            })
        );
    }
    Ok(AppExitRequest {
        request_id: String::new(),
        revision: 0,
        steps: Vec::new(),
        agent_turn_count,
        process_count: finite_work_count,
        preview_count: runtime_count,
        project_count,
        blockers,
        phase: AppExitPhase::StoppingWork,
        close_stage: AppCloseStage::Running,
        close_intent: AppCloseIntent::Exit,
        failures: Vec::new(),
        notices: Vec::new(),
        diagnostics: Vec::new(),
        scope_identity,
    })
}

pub(crate) fn pending_project_previews(
    state: &RegistryState,
) -> Result<Vec<sdable_core::runtime::AttemptServiceBinding>, ErrorInput> {
    let mut pending = Vec::new();
    for runtime in state.runtime.all_snapshots()? {
        let bindings = runtime.bindings();
        let Some(binding) = bindings.first() else {
            continue;
        };
        pending.extend(pending_preview_bindings(
            &runtime,
            &state
                .project_preview_runtime(&binding.project_id)
                .map_err(sdable_core::error::ErrorInput::message)?,
        ));
    }
    for (project, instance) in state.runtime.native_release_instances()? {
        if !pending.iter().any(|binding| {
            binding.project_id == project
                && binding.attempt_id == instance.attempt_id
                && binding.service_id == instance.service_id
        }) {
            let binding = state
                .runtime
                .snapshot(&project)?
                .binding(&instance.attempt_id, &instance.service_id)
                .ok_or("Native Preview cleanup has no original Service binding")?;
            pending.push(binding);
        }
    }
    Ok(pending)
}

pub(crate) fn pending_preview_bindings(
    runtime: &sdable_core::runtime::RuntimeStore,
    root: &std::path::Path,
) -> Vec<sdable_core::runtime::AttemptServiceBinding> {
    runtime
        .bindings()
        .into_iter()
        .filter(|binding| {
            !matches!(
                binding.state,
                sdable_core::runtime::ServiceRuntimeState::Stopped
            ) || crate::workspace_tilt::has_recorded_owner(binding, root)
        })
        .collect()
}

#[cfg(debug_assertions)]
fn trace_turn_sample(
    sample: Result<Vec<serde_json::Value>, ErrorInput>,
) -> (usize, Option<Vec<serde_json::Value>>, Option<String>) {
    match sample {
        Ok(turns) => (turns.len(), Some(turns), None),
        Err(error) => (usize::MAX, None, Some(error.as_error().to_string())),
    }
}

#[cfg(test)]
mod preview_tests;
