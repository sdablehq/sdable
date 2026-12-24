use super::*;
use sdable_core::error::{ErrorInput, ErrorScope};
use std::future::Future;
pub(super) mod definition_input;
mod execution_admission;
pub(super) use execution_admission::{
    ProjectExecutionStartGuard, begin_project_execution_start, begin_queued_session_start,
    begin_recovery_execution_start, begin_scoped_execution_start, wait_for_change_execution_starts,
    wait_for_project_execution_starts,
};
pub(super) const READ_CONTEXT_TOOL: agents::SdableTool = agents::SdableTool::ReadContext;
pub(super) const PREPARE_DEFINITION_TOOL: agents::SdableTool =
    agents::SdableTool::GetOpenspecDefinitionInstructions;
pub(super) const CREATE_CHANGE_TOOL: agents::SdableTool = agents::SdableTool::CreateChange;
pub(super) const CREATE_PRINCIPLE_TOOL: agents::SdableTool = agents::SdableTool::CreatePrinciple;
pub(super) const LIST_PROJECT_SERVICES_TOOL: agents::SdableTool =
    agents::SdableTool::ListProjectServices;
pub(super) const CREATE_PROJECT_SERVICE_TOOL: agents::SdableTool =
    agents::SdableTool::CreateProjectService;
pub(super) const UPDATE_PROJECT_SERVICE_TOOL: agents::SdableTool =
    agents::SdableTool::UpdateProjectService;
pub(super) const DELETE_PROJECT_SERVICE_TOOL: agents::SdableTool =
    agents::SdableTool::DeleteProjectService;
pub(super) const READ_AGENT_SETTINGS_TOOL: agents::SdableTool =
    agents::SdableTool::ReadAgentSettings;
pub(super) const UPDATE_AGENT_INTENTS_TOOL: agents::SdableTool =
    agents::SdableTool::UpdateAgentIntents;
pub(super) const READ_PRINCIPLES_TOOL: agents::SdableTool = agents::SdableTool::ReadPrinciples;
pub(super) const UPDATE_PRINCIPLE_TOOL: agents::SdableTool = agents::SdableTool::UpdatePrinciple;
pub(super) const DELETE_PRINCIPLE_TOOL: agents::SdableTool = agents::SdableTool::DeletePrinciple;
pub(super) const READ_GUIDES_TOOL: agents::SdableTool = agents::SdableTool::ReadGuides;
pub(super) const CREATE_GUIDE_TOOL: agents::SdableTool = agents::SdableTool::CreateGuide;
pub(super) const UPDATE_GUIDE_TOOL: agents::SdableTool = agents::SdableTool::UpdateGuide;
pub(super) const DELETE_GUIDE_TOOL: agents::SdableTool = agents::SdableTool::DeleteGuide;
pub(super) const RECORD_GUIDE_TOOL: agents::SdableTool = agents::SdableTool::RecordGuide;
pub(super) const COMPUTER_PREVIEW_TOOL: agents::SdableTool = agents::SdableTool::PreviewComputer;
pub(super) const CAPTURE_PREVIEW_TOOL: agents::SdableTool = agents::SdableTool::PreviewCapture;
pub(super) const PREPARE_TERMINAL_CAPTURE_TOOL: agents::SdableTool =
    agents::SdableTool::PrepareTerminalCapture;
pub(super) const SUBMIT_EVIDENCE_TOOL: agents::SdableTool = agents::SdableTool::SubmitEvidence;
pub(super) const BIND_EVIDENCE_TOOL: agents::SdableTool = agents::SdableTool::BindEvidence;
pub(super) const VERIFY_CANDIDATE_TOOL: agents::SdableTool = agents::SdableTool::VerifyCandidate;
pub(super) const READ_READY_RECEIPT_TOOL: agents::SdableTool = agents::SdableTool::ReadReadyReceipt;
pub(super) const SUBMIT_READY_REQUEST_TOOL: agents::SdableTool =
    agents::SdableTool::SubmitReadyRequest;
pub(super) const REPORT_BLOCKER_TOOL: agents::SdableTool = agents::SdableTool::ReportBlocker;

pub(super) fn require_bound_tool_turn(
    state: &RegistryState,
    session: &sdable_core::session::AgentSession,
    turn: &sdable_core::session::TurnId,
    operation: &str,
) -> Result<(), ErrorInput> {
    require_bound_tool_turn_in_sessions(&state.sessions, session, turn, operation)
}

pub(super) fn require_bound_tool_turn_in_sessions(
    sessions: &agent_runtime::SessionController,
    session: &sdable_core::session::AgentSession,
    turn: &sdable_core::session::TurnId,
    operation: &str,
) -> Result<(), ErrorInput> {
    let rejected = |message| ErrorScope::named("changeAuthorityRejected").rejection(message);
    let invocation = agents::current_tool_invocation().ok_or_else(|| {
        rejected(format!(
            "{operation} requires an authenticated MCP invocation"
        ))
    })?;
    if invocation.session_id != session.id.as_str() {
        return Err(rejected(format!("{operation} invocation belongs to another Session")).into());
    }
    let sessions = sessions
        .read_optional_session(&session.id)?
        .ok_or_else(|| rejected(format!("{operation} Session is unavailable")))?;
    let current = sessions
        .session(&session.id)
        .ok_or_else(|| rejected(format!("{operation} Session is unavailable")))?;
    if current.status == sdable_core::session::SessionStatus::Archived
        || !sessions
            .active_turn_for_session(&session.id)
            .is_some_and(|active| {
                active.id == *turn
                    && active.session_id == session.id
                    && active.status == sdable_core::session::AgentTurnStatus::Running
            })
    {
        return Err(rejected(format!("{operation} Turn is no longer active")).into());
    }
    Ok(())
}

pub(super) const QUIESCENCE_WAIT: Duration = Duration::from_secs(5);

fn sessions_are_quiet(
    sessions: &agent_runtime::SessionController,
    session_ids: &[sdable_core::session::SessionId],
) -> bool {
    session_ids.is_empty()
        || sessions
            .wait_for_sessions_inactive(session_ids, QUIESCENCE_WAIT)
            .unwrap_or(false)
}

#[expect(
    clippy::disallowed_methods,
    reason = "The admitted Host caller retains this bounded blocking step and receives its typed completion before owner settlement."
)]
pub(super) async fn wait_for_session_quiescence_off_worker(
    sessions: Arc<agent_runtime::SessionController>,
    session_ids: Vec<sdable_core::session::SessionId>,
) -> Result<bool, ErrorInput> {
    tauri::async_runtime::spawn_blocking(move || sessions_are_quiet(&sessions, &session_ids))
        .await
        .map_err(|error| {
            ErrorInput::from(crate::response::unwind::tauri_join_failure(
                "wait_for_session_quiescence_off_worker",
                error,
            ))
        })
}

pub(super) fn wait_for_execution_admission(
    registry: &Arc<Mutex<ExecutionRegistry>>,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
) -> bool {
    let Ok(current) = registry.lock() else {
        return false;
    };
    let changed = Arc::clone(&current.start_changed);
    changed
        .wait_timeout_while(current, QUIESCENCE_WAIT, |current| {
            current.has_change_starts(project, change)
        })
        .is_ok_and(|(current, _)| !current.has_change_starts(project, change))
}

#[expect(
    clippy::disallowed_methods,
    reason = "The admitted Host caller retains this bounded blocking step and receives its typed completion before owner settlement."
)]
pub(super) async fn wait_for_execution_admission_off_worker(
    registry: Arc<Mutex<ExecutionRegistry>>,
    project: ProjectId,
    change: sdable_core::authority::ChangeId,
) -> Result<bool, ErrorInput> {
    tauri::async_runtime::spawn_blocking(move || {
        wait_for_execution_admission(&registry, &project, &change)
    })
    .await
    .map_err(|error| {
        ErrorInput::from(crate::response::unwind::tauri_join_failure(
            "wait_for_execution_admission_off_worker",
            error,
        ))
    })
}

pub(super) fn load_change_runtime(
    state: &RegistryState,
    project_id: &ProjectId,
    change_id: &sdable_core::authority::ChangeId,
) -> Result<sdable_core::change_runtime::ChangeRuntime, ErrorInput> {
    let mut runtime = state
        .change
        .operation_runtime(project_id, change_id, None)?;
    attach_accept_execution(state, &mut runtime)?;
    Ok(runtime)
}

pub(super) fn load_owned_definition_runtime(
    state: &RegistryState,
    project_id: &ProjectId,
    change_id: &sdable_core::authority::ChangeId,
    permit: &control_plane::project_handle::ProjectContinuation,
) -> Result<sdable_core::change_runtime::ChangeRuntime, ErrorInput> {
    let mut runtime = state
        .change
        .operation_runtime(project_id, change_id, Some(permit))?;
    runtime.accept_execution = super::acceptance_execution::active(state, project_id, change_id)?;
    Ok(runtime)
}

pub(super) fn attach_accept_execution(
    state: &RegistryState,
    runtime: &mut sdable_core::change_runtime::ChangeRuntime,
) -> Result<(), ErrorInput> {
    runtime.accept_execution =
        super::acceptance_execution::active(state, &runtime.change.project_id, &runtime.change.id)?;
    for action in &mut runtime.action_executions {
        control_plane::project_domain_action(state, action)?;
    }
    Ok(())
}

pub(super) fn require_change_capability(
    operation: &str,
    decision: sdable_core::change_runtime::CapabilityDecision,
) -> Result<(), ErrorInput> {
    match decision {
        sdable_core::change_runtime::CapabilityDecision::Allowed
        | sdable_core::change_runtime::CapabilityDecision::Satisfied => Ok(()),
        sdable_core::change_runtime::CapabilityDecision::Busy { reason } => Err(
            agents::tool_rejection(format!("{operation} is busy: {reason:?}")),
        ),
        sdable_core::change_runtime::CapabilityDecision::Blocked { reason } => Err(
            agents::tool_rejection(format!("{operation} is blocked: {reason:?}")),
        ),
        sdable_core::change_runtime::CapabilityDecision::NotApplicable => {
            Err(agents::tool_rejection(format!(
                "{operation} is not applicable to the current Change runtime"
            )))
        }
    }
}

pub(super) fn load_bound_running_runtime(
    state: &RegistryState,
    project_id: &ProjectId,
    change_id: &sdable_core::authority::ChangeId,
) -> Result<sdable_core::change_runtime::ChangeRuntime, ErrorInput> {
    let runtime = load_change_runtime(state, project_id, change_id)?;
    if runtime.cleanup_progress.is_some()
        || !runtime.integrity.is_healthy()
        || runtime.change.stage != sdable_core::authority::Stage::Running
        || runtime.attempt.is_none()
    {
        return Err(agents::tool_rejection(
            "operation requires a healthy Running Change with a bound Attempt",
        ));
    }
    Ok(runtime)
}
pub(super) const REQUIREMENT_GRANULARITY: &str =
    include_str!("../../../resources/prompts/writing/open-spec/requirement-granularity.md");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DocumentsWorkflow {
    Official,
    Sdable,
    External,
}

impl DocumentsWorkflow {
    pub(super) fn from_contract(contract: &sdable_core::openspec::PlanMaterialContract) -> Self {
        use sdable_core::openspec::PlanMaterialContract;
        match contract {
            PlanMaterialContract::Official => Self::Official,
            PlanMaterialContract::Sdable => Self::Sdable,
            PlanMaterialContract::External(_) => Self::External,
        }
    }

    pub(super) fn from_schema(schema: &str) -> Self {
        if schema == sdable_core::openspec::SDABLE_SCHEMA_NAME {
            Self::Sdable
        } else if sdable_core::openspec::is_external_schema(schema) {
            Self::External
        } else {
            Self::Official
        }
    }

    pub(super) fn supports_contexts(self) -> bool {
        self == Self::Sdable
    }
}

pub(super) fn definition_documents_schema_for_contract(
    contract: &sdable_core::openspec::PlanMaterialContract,
) -> serde_json::Value {
    use sdable_core::openspec::PlanMaterialContract;
    let mut schema = definition_documents_schema(DocumentsWorkflow::from_contract(contract));
    if let PlanMaterialContract::External(artifacts) = contract {
        let rules = artifacts
            .iter()
            .map(|artifact| {
                let status = if artifact.required {
                    "required"
                } else {
                    "optional"
                };
                format!("{}: {:?} ({status})", artifact.id, artifact.generates)
            })
            .collect::<Vec<_>>()
            .join("; ");
        schema["properties"]["files"]["description"] = serde_json::Value::String(format!(
            "Supply the full source text by Change-relative path, with at least one matching file for each required artifact. Output patterns use OpenSpec matching. Declared artifacts: {rules}."
        ));
    }
    schema
}

fn references_schema() -> serde_json::Value {
    use serde_json::json;
    let text = json!({"type":"string","minLength":1});
    json!({"type":"array","maxItems":64,
    "description":"Optional final originals for this Definition. For each exact version and manifest, list the unique, verbatim requirement contents that must match it. Do not add generic outcomes. Preserve existing links on revision unless changing scope. Omit for ordinary changes.",
    "items":{"type":"object","additionalProperties":false,"required":["original","requirements"],"properties":{
        "original":{"type":"object","additionalProperties":false,"required":["version","manifest"],"properties":{"space":text,"version":text,"manifest":text}},
        "requirements":{"type":"array","minItems":1,"items":text}
    }}})
}

pub(super) fn definition_documents_schema(workflow: DocumentsWorkflow) -> serde_json::Value {
    use sdable_core::authority::DefinitionDocuments;

    if workflow == DocumentsWorkflow::External {
        return serde_json::json!({
            "type": "object",
            "additionalProperties": false,
            "required": DefinitionDocuments::EXTERNAL_REQUIRED_FIELDS,
            "properties": {
                "references": references_schema(),
                "files": {
                    "type": "array",
                    "minItems": 1,
                    "description": "Each declared artifact of this Project's external workflow, by its Change-relative path and complete source text. Read the current definition instructions for the workflow's declared paths, required items and writing guidance before submitting.",
                    "items": {
                        "type": "object",
                        "additionalProperties": false,
                        "required": ["path", "content"],
                        "properties": {
                            "path": { "type": "string", "minLength": 1, "description": "Change-relative POSIX path declared by the workflow, for example review.md or specs/capability/spec.md." },
                            "content": { "type": "string", "minLength": 1 }
                        }
                    }
                }
            }
        });
    }
    let include_contexts = workflow.supports_contexts();
    let mut properties = serde_json::json!({
        "references": references_schema(),
        "proposal": { "type": "string", "minLength": 1 },
        "specs": {
            "type": "array",
            "description": REQUIREMENT_GRANULARITY.trim_end(),
            "items": {
                "type": "object",
                "additionalProperties": false,
                "required": ["capability", "content"],
                "properties": {
                    "capability": { "type": "string", "pattern": "^[A-Za-z0-9_-]+(/[A-Za-z0-9_-]+)*$", "description": "Full OpenSpec capability key, for example collaboration/turn." },
                    "content": { "type": "string", "minLength": 1 }
                }
            }
        },
        "design": { "type": "string", "minLength": 1 },
        "tasks": { "type": "string", "minLength": 1 }
    });
    if include_contexts {
        properties["contexts"] = serde_json::json!({
            "type": "array",
            "description": "Complete local Context declarations. Supply the first-level Context id and its full context.yaml text; the Host derives openspec/specs/<context>/context.yaml and validates ownership and relationships in the isolated trial.",
            "items": {
                "type": "object",
                "additionalProperties": false,
                "required": ["context", "content"],
                "properties": {
                    "context": { "type": "string", "pattern": "^[a-z0-9]+(-[a-z0-9]+)*$", "description": "First-level Context id, for example project-governance." },
                    "content": { "type": "string", "minLength": 1 }
                }
            }
        });
    }
    serde_json::json!({
        "type": "object",
        "additionalProperties": false,
        "required": DefinitionDocuments::STRUCTURED_REQUIRED_FIELDS,
        "properties": properties
    })
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct PrepareTerminalCaptureArguments {
    pub(super) request_key: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct SubmitEvidenceToolArguments {
    #[serde(default)]
    pub(super) request_key: Option<String>,
    pub(super) evidence: super::capture_evidence::SubmissionInput,
    #[serde(default)]
    pub(super) bindings: Vec<sdable_core::evidence::EvidenceBindingInput>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct BindEvidenceToolArguments {
    pub(super) evidence_id: String,
    pub(super) bindings: Vec<sdable_core::evidence::EvidenceBindingInput>,
}
pub(crate) struct ProjectExecutionStopGuard {
    registry: Arc<Mutex<ExecutionRegistry>>,
    project_id: ProjectId,
}
impl ProjectExecutionStopGuard {
    pub(crate) fn acquire(
        registry: Arc<Mutex<ExecutionRegistry>>,
        project_id: &ProjectId,
    ) -> Result<Self, ErrorInput> {
        registry
            .lock()
            .map_err(|_| "execution registry lock poisoned")?
            .begin_stop(project_id)?;
        Ok(Self {
            registry,
            project_id: project_id.clone(),
        })
    }
}
impl Drop for ProjectExecutionStopGuard {
    fn drop(&mut self) {
        if let Ok(mut registry) = self.registry.lock() {
            registry.finish_stop(&self.project_id);
        }
    }
}

pub(crate) struct ChangeExecutionStopGuard {
    registry: Arc<Mutex<ExecutionRegistry>>,
    project_id: ProjectId,
    change_id: sdable_core::authority::ChangeId,
}

impl ChangeExecutionStopGuard {
    pub(crate) fn acquire(
        registry: Arc<Mutex<ExecutionRegistry>>,
        project_id: &ProjectId,
        change_id: &sdable_core::authority::ChangeId,
    ) -> Result<Self, ErrorInput> {
        Self::acquire_for(registry, project_id, change_id, false)
    }

    pub(crate) fn acquire_for_cleanup(
        registry: Arc<Mutex<ExecutionRegistry>>,
        project_id: &ProjectId,
        change_id: &sdable_core::authority::ChangeId,
    ) -> Result<Self, ErrorInput> {
        Self::acquire_for(registry, project_id, change_id, true)
    }

    fn acquire_for(
        registry: Arc<Mutex<ExecutionRegistry>>,
        project_id: &ProjectId,
        change_id: &sdable_core::authority::ChangeId,
        resume_cleanup: bool,
    ) -> Result<Self, ErrorInput> {
        {
            let mut execution = registry
                .lock()
                .map_err(|_| "execution registry lock poisoned")?;
            if resume_cleanup {
                execution.begin_change_cleanup_stop(project_id, change_id)?;
            } else {
                execution.begin_change_stop(project_id, change_id)?;
            }
        }
        Ok(Self {
            registry,
            project_id: project_id.clone(),
            change_id: change_id.clone(),
        })
    }
}

impl Drop for ChangeExecutionStopGuard {
    fn drop(&mut self) {
        if let Ok(mut registry) = self.registry.lock() {
            registry.finish_change_stop(&self.project_id, &self.change_id);
        }
    }
}

#[allow(clippy::disallowed_methods)]
pub(super) async fn run_change_execution_owned<T, F>(
    label: &'static str,
    guard: Arc<ChangeExecutionStopGuard>,
    operation: F,
) -> Result<T, ErrorInput>
where
    T: Send + 'static,
    F: Future<Output = Result<T, ErrorInput>> + Send + 'static,
{
    tauri::async_runtime::spawn(async move {
        let _guard = guard;
        operation.await
    })
    .await
    .map_err(|error| ErrorInput::from(crate::response::unwind::tauri_join_failure(label, error)))?
}

#[cfg(test)]
mod change_operation_ownership_tests {
    use super::*;

    #[test]
    fn dropping_waiter_keeps_change_fence_until_owned_operation_completes() {
        let registry = Arc::new(Mutex::new(ExecutionRegistry::default()));
        let project = ProjectId::from("project:owned-change-operation".to_owned());
        let change = sdable_core::authority::ChangeId::from("change:owned-operation".to_owned());
        let guard = Arc::new(
            ChangeExecutionStopGuard::acquire(registry.clone(), &project, &change).unwrap(),
        );
        let entered = Arc::new(tokio::sync::Notify::new());
        let release = Arc::new(tokio::sync::Notify::new());
        let completed = Arc::new(tokio::sync::Notify::new());
        let operation_entered = Arc::clone(&entered);
        let operation_release = Arc::clone(&release);
        let operation_completed = Arc::clone(&completed);

        let waiter = tauri::async_runtime::spawn(async move {
            let result = run_change_execution_owned("Change ownership test", guard, async move {
                operation_entered.notify_one();
                operation_release.notified().await;
                Ok::<(), ErrorInput>(())
            })
            .await;
            operation_completed.notify_one();
            result
        });
        tauri::async_runtime::block_on(entered.notified());
        drop(waiter);

        assert!(
            registry
                .lock()
                .unwrap()
                .begin_scoped_start(&project, Some(&change))
                .is_err()
        );

        release.notify_one();
        tauri::async_runtime::block_on(completed.notified());
        registry
            .lock()
            .unwrap()
            .begin_scoped_start(&project, Some(&change))
            .unwrap();
    }

    #[test]
    fn cleanup_owner_resumes_without_reopening_other_change_operations() {
        let registry = Arc::new(Mutex::new(ExecutionRegistry::default()));
        let project = ProjectId::from("project:cleanup-recovery".to_owned());
        let cleaning = sdable_core::authority::ChangeId::from("change:cleanup-recovery".to_owned());
        let other = sdable_core::authority::ChangeId::from("change:other".to_owned());
        registry
            .lock()
            .unwrap()
            .cleaning_changes
            .insert((project.clone(), cleaning.clone()));

        let first =
            ChangeExecutionStopGuard::acquire_for_cleanup(registry.clone(), &project, &cleaning)
                .unwrap();
        assert!(ChangeExecutionStopGuard::acquire(registry.clone(), &project, &cleaning).is_err());
        assert!(
            ChangeExecutionStopGuard::acquire_for_cleanup(registry.clone(), &project, &cleaning,)
                .is_err()
        );
        drop(first);

        let resumed =
            ChangeExecutionStopGuard::acquire_for_cleanup(registry.clone(), &project, &cleaning)
                .unwrap();
        assert!(
            registry
                .lock()
                .unwrap()
                .begin_scoped_start(&project, Some(&cleaning))
                .is_err()
        );
        registry
            .lock()
            .unwrap()
            .begin_scoped_start(&project, Some(&other))
            .unwrap();
        drop(resumed);
    }
}

#[cfg(test)]
mod bound_turn_tests {
    use super::*;
    use sdable_core::{
        authority::{AttemptId, ChangeId, Stage},
        session::{AgentTurnStatus, SessionId, SessionStore, TurnId},
    };

    fn assert_authority_rejected(failure: ErrorInput) {
        let source = failure
            .find_source::<sdable_core::error::ScopedError>()
            .expect("stable authority error identity");
        let identity = source.error_id().unwrap().to_owned();
        let projected = ErrorScope::named("agentToolFailed").capture(failure);
        assert_eq!(
            projected.code,
            ErrorScope::named("changeAuthorityRejected")
                .descriptor()
                .code
        );
        assert_eq!(projected.error_id(), Some(identity.as_str()));
    }

    #[test]
    fn authenticated_caller_must_own_the_current_running_turn() {
        let directory = tempfile::tempdir().unwrap();
        let project = ProjectId::from("bound-turn".to_string());
        let path = directory.path().join("sessions.sqlite3");
        let mut initial = SessionStore::default();
        let session = initial
            .open_change_session(
                &project,
                ChangeId::from("change".to_string()),
                vec![],
                Stage::Running,
                Some(AttemptId::from("attempt".to_string())),
                "codex".into(),
                "report".into(),
            )
            .unwrap();
        let turn = TurnId::from("current-turn".to_string());
        SessionStore::create_project_database(&path, &project, &initial).unwrap();
        let controller = agent_runtime::SessionController::new();
        controller.register(&project, path).unwrap();
        let mut sessions = controller.lock(&project).unwrap();
        let mut next = sessions.clone();
        next.begin_turn(
            turn.clone(),
            &session.id,
            "model".into(),
            None,
            None,
            None,
            "input".into(),
            "event".into(),
            1,
        )
        .unwrap();
        next.mark_turn_running(&turn).unwrap();
        sessions.persist(next).unwrap();
        drop(sessions);
        let invocation = agents::ToolInvocation {
            invocation_id: "call".into(),
            session_id: session.id.as_str().into(),
        };
        assert_authority_rejected(
            require_bound_tool_turn_in_sessions(&controller, &session, &turn, "Blocker report")
                .unwrap_err(),
        );
        agents::with_tool_invocation(Some(invocation.clone()), || {
            require_bound_tool_turn_in_sessions(&controller, &session, &turn, "Blocker report")
                .unwrap();
            assert_authority_rejected(
                require_bound_tool_turn_in_sessions(
                    &controller,
                    &session,
                    &TurnId::from("old-turn".to_string()),
                    "Blocker report",
                )
                .unwrap_err(),
            );
            let mut missing = session.clone();
            missing.id = SessionId::from("missing".to_string());
            agents::with_tool_invocation(
                Some(agents::ToolInvocation {
                    session_id: missing.id.as_str().into(),
                    ..invocation.clone()
                }),
                || {
                    assert_authority_rejected(
                        require_bound_tool_turn_in_sessions(
                            &controller,
                            &missing,
                            &turn,
                            "Blocker report",
                        )
                        .unwrap_err(),
                    );
                },
            );
        });
        agents::with_tool_invocation(
            Some(agents::ToolInvocation {
                session_id: "other".into(),
                ..invocation.clone()
            }),
            || {
                assert_authority_rejected(
                    require_bound_tool_turn_in_sessions(
                        &controller,
                        &session,
                        &turn,
                        "Blocker report",
                    )
                    .unwrap_err(),
                );
            },
        );
        {
            let mut sessions = controller.lock(&project).unwrap();
            let mut next = sessions.clone();
            next.finish_turn(&turn, AgentTurnStatus::Completed, None, None, 2)
                .unwrap();
            sessions.persist(next).unwrap();
        }
        agents::with_tool_invocation(Some(invocation.clone()), || {
            assert_authority_rejected(
                require_bound_tool_turn_in_sessions(&controller, &session, &turn, "Blocker report")
                    .unwrap_err(),
            );
        });
        let path = controller.store_path(&project).unwrap();
        std::fs::rename(&path, path.with_extension("backup")).unwrap();
        std::fs::create_dir(&path).unwrap();
        let failure = agents::with_tool_invocation(Some(invocation), || {
            require_bound_tool_turn_in_sessions(&controller, &session, &turn, "Blocker report")
                .unwrap_err()
        });
        assert!(
            failure
                .find_source::<sdable_core::session::SessionError>()
                .is_some()
        );
        assert!(
            failure
                .find_source::<sdable_core::project_storage::ProjectStorageError>()
                .is_some()
        );
    }
}

pub(crate) fn begin_project_execution_stop(
    state: &RegistryState,
    project_id: &ProjectId,
) -> Result<ProjectExecutionStopGuard, ErrorInput> {
    ProjectExecutionStopGuard::acquire(Arc::clone(&state.execution_registry), project_id)
}

pub(crate) fn begin_change_execution_stop(
    state: &RegistryState,
    project_id: &ProjectId,
    change_id: &sdable_core::authority::ChangeId,
) -> Result<ChangeExecutionStopGuard, ErrorInput> {
    ChangeExecutionStopGuard::acquire(Arc::clone(&state.execution_registry), project_id, change_id)
}

pub(crate) fn begin_change_cleanup_execution_stop(
    state: &RegistryState,
    project_id: &ProjectId,
    change_id: &sdable_core::authority::ChangeId,
) -> Result<ChangeExecutionStopGuard, ErrorInput> {
    ChangeExecutionStopGuard::acquire_for_cleanup(
        Arc::clone(&state.execution_registry),
        project_id,
        change_id,
    )
}
mod turn_registration;
#[cfg(test)]
pub(super) use turn_registration::AgentTurnRegistrationState;
#[cfg(test)]
use turn_registration::require_initial_review_request;
pub(super) use turn_registration::{
    ReviewAdmissionBasis, register_active_agent_turn, require_open_turn_scope,
};

#[cfg(test)]
mod review_request_tests;
