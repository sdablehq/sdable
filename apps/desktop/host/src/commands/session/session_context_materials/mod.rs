use super::*;
use sdable_core::{error::ErrorInput, openspec::OpenSpecCatalog, session_context::TurnContextPolicy};

mod scene;
pub(super) mod specs;

#[derive(Clone, Copy)]
enum ContextRead<'a> {
    Prompt {
        policy: TurnContextPolicy,
        include_peers: bool,
        include_guide_directory: bool,
    },
    Exact { prepared_specs: Option<&'a [sdable_core::session_context::ContextDocument]> },
}

impl<'a> ContextRead<'a> {
    fn is_prompt(self) -> bool {
        matches!(self, Self::Prompt { .. })
    }

    fn include_peers(self) -> bool {
        match self {
            Self::Prompt { include_peers, .. } => include_peers,
            Self::Exact { .. } => false,
        }
    }

    fn turn_policy(self) -> Option<TurnContextPolicy> {
        match self {
            Self::Prompt { policy, .. } => Some(policy),
            Self::Exact { .. } => None,
        }
    }

    fn prepared_specs(self) -> Option<&'a [sdable_core::session_context::ContextDocument]> {
        match self {
            Self::Prompt { .. } => None,
            Self::Exact { prepared_specs } => prepared_specs,
        }
    }
}

#[cfg(feature = "definition-command-test-support")]
pub(super) fn agent_runtime_context(
    state: &RegistryState,
    session: &sdable_core::session::AgentSession,
    output_locale: sdable_core::session_context::OutputLocale,
) -> Result<
    (
        PathBuf,
        sdable_core::session_context::SessionContextEnvelope,
    ),
    ErrorInput,
> {
    agent_runtime_context_with_specs(state, session, output_locale, None)
}

pub(super) fn agent_turn_context(
    state: &RegistryState,
    session: &sdable_core::session::AgentSession,
    output_locale: sdable_core::session_context::OutputLocale,
    policy: TurnContextPolicy,
    include_peers: bool,
    include_guide_directory: bool,
    include_rework: bool,
) -> Result<
    (
        PathBuf,
        sdable_core::session_context::SessionContextEnvelope,
        Vec<sdable_core::authority::decisions::HumanDecisionRecord>,
        Option<String>,
    ),
    ErrorInput,
> {
    let mut runtime = session
        .change_id()
        .map(|change_id| {
            let runtime = if policy.includes_execution() {
                state.change.agent_context_runtime(
                    crate::commands::work_round::CoordinatorRead::new(state),
                    &session.project_id,
                    change_id,
                )?
            } else {
                state.change.current_runtime_for_context(&session.project_id, change_id)?
            };
            if let Some(attempt) = &runtime.attempt {
                let basis = super::workspace_preparation::basis_for_change(&runtime.change, attempt)?;
                state.runtime.require_workspace_preparation(&session.project_id, &attempt.id, &basis)?;
            }
            Ok::<_, ErrorInput>(runtime)
        })
        .transpose()?;
    let rework_basis = runtime
        .as_ref()
        .filter(|_| policy.includes_execution())
        .and_then(|runtime| {
            let review = &runtime.rework_context.as_ref()?.submitted_review;
            Some(
                serde_json::json!([
                    review.revision,
                    review.candidate_basis,
                    runtime
                        .change
                        .frozen_definition
                        .as_ref()
                        .map(|definition| definition.revision),
                    runtime.attempt.as_ref().map(|attempt| &attempt.id),
                ])
                .to_string(),
            )
        });
    if !(include_rework && policy.includes_execution())
        && let Some(runtime) = runtime.as_mut()
    {
        runtime.rework_context = None;
    }
    let decisions = runtime
        .as_mut()
        .map(|runtime| std::mem::take(&mut runtime.human_decisions))
        .unwrap_or_default();
    let (cwd, facts) = collect_agent_runtime_context(
        state,
        session,
        output_locale,
        ContextRead::Prompt { policy, include_peers, include_guide_directory },
        runtime,
    )?;
    Ok((cwd, facts, decisions, rework_basis))
}

pub(super) fn agent_runtime_context_with_specs(
    state: &RegistryState,
    session: &sdable_core::session::AgentSession,
    output_locale: sdable_core::session_context::OutputLocale,
    prepared_specs: Option<&[sdable_core::session_context::ContextDocument]>,
) -> Result<
    (
        PathBuf,
        sdable_core::session_context::SessionContextEnvelope,
    ),
    ErrorInput,
> {
    collect_agent_runtime_context(
        state, session, output_locale, ContextRead::Exact { prepared_specs }, None,
    )
}

struct ContextOwners<'a> {
    sessions: &'a crate::agent_runtime::SessionController,
    change: &'a ChangeController,
    runtime: &'a PreviewController,
    guide: &'a GuideController,
    git: Arc<crate::git::Git>,
}

trait ContextOwner {
    fn owners(&self) -> ContextOwners<'_>;
    fn source_path(&self, project: &ProjectId) -> Result<PathBuf, ErrorInput>;
    fn change_runtime(
        &self,
        project: &ProjectId,
        change: &sdable_core::authority::ChangeId,
    ) -> Result<sdable_core::change_runtime::ChangeRuntime, ErrorInput>;
    fn draft_services(
        &self,
        session: &sdable_core::session::AgentSession,
        change: &sdable_core::authority::ChangeId,
    ) -> Result<Vec<sdable_core::session_context::ContextServiceSummary>, ErrorInput>;
    fn rework_observation(
        &self,
        change: &ChangeRecord,
        cwd: &std::path::Path,
    ) -> Result<sdable_core::session_context::WorkspaceContextObservation, ErrorInput>;
    fn preview_context(
        &self,
        change: &ChangeRecord,
    ) -> sdable_core::evidence::review::ReviewPreviewContext;
}

impl ContextOwner for RegistryState {
    fn owners(&self) -> ContextOwners<'_> {
        ContextOwners {
            sessions: &self.sessions,
            change: &self.change,
            runtime: &self.runtime,
            guide: &self.guide,
            git: Arc::clone(&self.git),
        }
    }
    fn source_path(&self, project: &ProjectId) -> Result<PathBuf, ErrorInput> {
        workspace_resolution::registered_project_source(self, project)
    }
    fn change_runtime(
        &self,
        project: &ProjectId,
        change: &sdable_core::authority::ChangeId,
    ) -> Result<sdable_core::change_runtime::ChangeRuntime, ErrorInput> {
        let mut runtime = self.change.agent_context_runtime(
            crate::commands::work_round::CoordinatorRead::new(self),
            project,
            change,
        )?;
        super::command_support::attach_accept_execution(self, &mut runtime)?;
        Ok(runtime)
    }
    fn draft_services(
        &self,
        session: &sdable_core::session::AgentSession,
        change: &sdable_core::authority::ChangeId,
    ) -> Result<Vec<sdable_core::session_context::ContextServiceSummary>, ErrorInput> {
        if !self.application_configuration.preview_enabled() {
            return Ok(Vec::new());
        }
        let runtime = self.runtime.snapshot(&session.project_id)?;
        let node = super::agent_preparation::prepared_node_basis(self, &session.adapter)?;
        draft_service_summaries(&runtime, &session.project_id, change, node.as_ref())
    }
    fn rework_observation(
        &self,
        change: &ChangeRecord,
        cwd: &std::path::Path,
    ) -> Result<sdable_core::session_context::WorkspaceContextObservation, ErrorInput> {
        scene::observe(self, change, cwd)
    }
    fn preview_context(
        &self,
        change: &ChangeRecord,
    ) -> sdable_core::evidence::review::ReviewPreviewContext {
        control_plane::preview::environment::for_attempt(
            self,
            &change.project_id,
            &change.id,
            change.attempt_id.as_ref(),
        )
    }
}

fn session_turn_directory(
    prompt: bool,
    session: &sdable_core::session::AgentSession,
    current: impl FnOnce() -> Result<PathBuf, ErrorInput>,
) -> Result<PathBuf, ErrorInput> {
    if prompt
        && let Some((_, workspace)) = session.provider_binding()
    {
        return Ok(PathBuf::from(workspace));
    }
    current()
}

fn collect_agent_runtime_context(
    owner: &impl ContextOwner,
    session: &sdable_core::session::AgentSession,
    output_locale: sdable_core::session_context::OutputLocale,
    read: ContextRead<'_>,
    runtime: Option<sdable_core::change_runtime::ChangeRuntime>,
) -> Result<
    (
        PathBuf,
        sdable_core::session_context::SessionContextEnvelope,
    ),
    ErrorInput,
> {
    use sdable_core::session::{SessionSpace, SessionSubject};
    let prepared_specs = read.prepared_specs();
    let owners = owner.owners();
    let session_space = session
        .session_space
        .ok_or_else(|| "Legacy Sessions cannot start a new Turn")?;
    let change_id = session.change_id().cloned();
    use sdable_core::session_context::GuideDiscovery;
    let guide_discovery = if matches!(read, ContextRead::Prompt { include_guide_directory: true, .. }) {
        Some(GuideDiscovery::Directory(owners.guide.accepted_directory(&session.project_id)?))
    } else {
        None
    };
    let peer_context = if read.include_peers() {
        owners.sessions.peer_context(session)?
    } else {
        Default::default()
    };
    let source_path = owner.source_path(&session.project_id)?;
    let (context_change_set, related_materials) = if session.context_change_ids.is_empty() {
        Default::default()
    } else {
        owners
        .change
        .authority
        .read_owned(&session.project_id, |authority| {
            let changes = session
                .context_change_ids
                .iter()
                .map(|id| authority.change_by_id(id))
                .collect::<Result<Vec<_>, _>>()
                .map_err(ErrorInput::from)?
                .into_iter()
                .flatten()
                .filter(|change| change.project_id == session.project_id)
                .collect::<Vec<_>>();
            let summaries = sdable_core::session_context::context_change_summaries(
                &session.context_change_ids, &changes,
            );
            let materials = if !read.is_prompt() {
                changes.iter().map(|change| {
                    let content = serde_json::to_string(&serde_json::json!({
                        "title": change.title, "description": change.description, "stage": change.stage,
                        "requirements": change.requirements.iter().map(|r| serde_json::json!({
                            "key": r.id, "spec": r.spec, "content": r.content, "scenarios": r.scenarios,
                        })).collect::<Vec<_>>(),
                    })).map_err(ErrorInput::source)?;
                    Ok(sdable_core::session_context::ContextDocument {
                        kind: "relatedChange".into(), key: change.id.as_str().to_owned(), path: String::new(), content,
                    })
                }).collect::<Result<Vec<_>, ErrorInput>>()?
            } else {
                Vec::new()
            };
            Ok((summaries, materials))
        })?
    };
    let Some(change_id) = change_id.as_ref() else {
        let cwd = session_turn_directory(read.is_prompt(), session, || Ok(source_path.clone()))?;
        let mut semantic_documents = related_materials;
        let current_task = match session_space {
                SessionSpace::Principles => {
                    let principles = owners
                        .change.behavior.snapshot(&session.project_id)?
                        .applicable_to(&session.project_id);
                    for principle in principles.iter().filter(|principle| {
                        session.subject.as_ref().is_none_or(|subject| {
                            matches!(subject, SessionSubject::Principle { key } if key == &principle.key)
                        })
                    }) {
                        semantic_documents.push(sdable_core::session_context::ContextDocument {
                            kind: "principle".into(),
                            key: principle.key.clone(),
                            path: principle.key.clone(),
                            content: principle.content.clone(),
                        });
                    }
                    if session.subject.is_some() && semantic_documents.is_empty() {
                        return Err("bound Principle is unavailable".into());
                    }
                    "Discuss project Principles and edit files within the Workspace as requested. Persist Principle facts through governed Sdable tools after exact Human confirmation. A Principle-bound Session cannot modify another Principle record; no Change is implied.".into()
                }
                SessionSpace::Specs => {
                    if read.is_prompt() {
                        "Discuss current OpenSpec behavior in the Project Workspace. Read relevant materials as needed; propose governed changes through the published tools.".into()
                    } else {
                        semantic_documents.extend(specs::read_materials(&source_path, session.subject.as_ref())?);
                        "Discuss current OpenSpec behavior facts and edit files within the Workspace as requested. File edits do not confirm lifecycle facts. New or changed governed behavior may be proposed through a Change.".into()
                    }
                }
                SessionSpace::Guide => "Inspect and manage project Guide through governed tools. Agent-authored records remain Draft until Human Accept; never claim Draft experience as accepted authority.".into(),
                SessionSpace::Settings => "Inspect and manage Project Settings through the available governed Sdable tools. Discover current configuration before proposing changes. Never install software, authenticate an account, expose secrets, or bypass qualification without explicit Human action.".into(),
                SessionSpace::Changes => {
                    if let Some(specs) = prepared_specs {
                        semantic_documents.extend_from_slice(specs);
                    }
                    let relation = if session.context_change_ids.is_empty() {
                        "No Change or related Changes were linked to this Session. An empty Sdable material index is normal for this scope, not a context error. It does not establish whether project Specs or potentially related Changes exist."
                    } else {
                        "The Human selected related Changes for this Session. Use their supplied summaries without treating this Session as bound to one of them."
                    };
                    format!("Discuss Changes at the Space level. {relation} Follow the supplied project work instructions for Spec-impact routing. Use the supplied Project Workspace for authorized native work; proposal generation and creation retain their distinct confirmation boundaries. This Session remains in the Changes overall Chat Space and does not become that Change's conversation.")
                }
            };
        let accepted_guide = if read.is_prompt() {
            Vec::new()
        } else {
            owners.guide.snapshot(&session.project_id)?.accepted_for_project(&session.project_id)
        };
        let guide_discovery = if read.is_prompt() && guide_discovery.is_none()
            && session_space != SessionSpace::Specs && context_change_set.changes.is_empty()
            && !owners.guide.accepted_directory(&session.project_id)?.is_empty()
        {
            Some(GuideDiscovery::Available)
        } else {
            guide_discovery
        };
        let context = sdable_core::session_context::SessionContextEnvelope {
            schema_version: sdable_core::session_context::SESSION_CONTEXT_SCHEMA_VERSION,
            output_locale,
            lifecycle: if read.is_prompt() { Vec::new() } else { sdable_core::session_context::lifecycle_definitions() },
            current_stage: None,
            current_task,
            implementation_execution: None,
            session_space,
            subject: session.subject.clone(),
            project_id: session.project_id.clone(),
            workspace: cwd.to_string_lossy().into_owned(),
            change_git: None,
            rework_context: None,
            workspace_observation: None,
            workspace_material_change: None,
            preview_context: None,
            peer_sessions: peer_context.sessions,
            peer_sessions_omitted: peer_context.omitted_count,
            context_changes: context_change_set.changes,
            context_changes_omitted: context_change_set.omitted_count,
            change: None,
            attempt: None,
            change_integrity: None,
            change_state: None,
            available_services: Vec::new(),
            semantic_documents,
            evidence: Vec::new(),
            evidence_bindings: Vec::new(),
            candidates: Vec::new(),
            guide_discovery,
            accepted_guide,
            guide_impacts: Vec::new(),
        };
        return Ok((cwd, context));
    };
    if read.is_prompt() {
        owners
            .change
            .authority
            .read_owned(&session.project_id, |authority| {
                authority.require_registered_workspace_recovery(&session.project_id, change_id)
            })?;
    }
    let runtime = match runtime {
        Some(runtime) => runtime,
        None => owner.change_runtime(&session.project_id, change_id)?,
    };
    let change = &runtime.change;
    let attempt = runtime.attempt.clone();
    let cwd = session_turn_directory(read.is_prompt(), session, || {
        owners.git.execute_sync(|git| {
            workspace_resolution::change_execution_directory(git, &source_path, change)
        })
    })?;
    let exact_materials = !read.is_prompt() || runtime.rework_context.is_some();
    let mut change_git = None;
    if change.stage == sdable_core::authority::Stage::Draft {
        let display = owners
            .git
            .execute_sync(|git| git.observe_display(&cwd).map_err(ErrorInput::source))?;
        change_git = Some(sdable_core::session_context::ChangeGitContext {
            ref_name: display
                .observation
                .branch
                .clone()
                .unwrap_or_else(|| "HEAD".into()),
            workspace_head: display.observation.head.clone().unwrap_or_default(),
            dirty: display.observation.dirty(),
            snapshot: display.source == crate::git::DisplaySource::ReusedSnapshot,
            observed_at_ms: display.observed_at_ms,
            basis: display.basis.to_owned(),
        });
    }
    let principle_store = owners.change.behavior.snapshot(&session.project_id)?;
    let principles = if let Some(frozen) = change.frozen_definition.as_ref() {
        let applicable = principle_store.applicable_to(&session.project_id);
        frozen
            .principle_keys
            .iter()
            .map(|key| {
                applicable
                    .iter()
                    .find(|principle| &principle.key == key)
                    .cloned()
                    .ok_or_else(|| format!("frozen Principle is unavailable: {key}"))
            })
            .collect::<Result<Vec<_>, _>>()
            .map_err(sdable_core::error::ErrorInput::message)?
    } else {
        principle_store
            .effective_for_project(&session.project_id, &change.principle_keys)
            .map_err(sdable_core::error::ErrorInput::message)?
    };
    let mut semantic_documents = related_materials;
    if exact_materials && let Some(attempt) = &attempt {
        semantic_documents.extend(super::capture_evidence::context_documents(
            &owners.runtime.snapshot(&session.project_id)?,
            &session.project_id,
            &change.id,
            &attempt.id,
        )?);
    }
    for execution in runtime.action_executions.iter().filter(|_| exact_materials) {
        if runtime.rework_context.is_none()
            && execution.kind != sdable_core::action::ActionKey::ImplementChange
        {
            continue;
        }
        semantic_documents.push(sdable_core::session_context::ContextDocument {
            kind: "executionResult".into(),
            key: execution.id.as_str().to_string(),
            path: String::new(),
            content: serde_json::to_string(&serde_json::json!({
                "executionId": execution.id,
                "kind": execution.kind,
                "status": execution.status,
                "objective": execution.objective,
                "trigger": execution.trigger,
                "resultReason": execution.result_reason,
                "resultSummary": execution.result_summary,
                "resultSourceTurnId": execution.result_source_turn_id,
                "materialBasis": execution.material_basis,
                "startedAtMs": execution.started_at_ms,
                "updatedAtMs": execution.updated_at_ms,
                "steps": execution.steps,
                "outputs": execution.outputs,
                "errorCode": execution.error_code,
                "blocker": execution.blocker,
                "attemptId": execution.attempt_id,
                "supersedesExecutionId": execution.supersedes_execution_id,
                "recoveryInstruction": "Inspect current workspace and evidence before continuing. Verify uncertain operation results; do not replay them or rely on a historical conversation."
            })).map_err(ErrorInput::source)?,
        });
    }
    if exact_materials {
        let managed_cli = crate::managed_tools::openspec_cli(&cwd);
        if managed_cli.is_file() {
            semantic_documents.push(sdable_core::session_context::ContextDocument {
            kind: "runtime".into(),
            key: "managed-openspec".into(),
            path: managed_cli.to_string_lossy().into_owned(),
            content: "Sdable prepared OpenSpec for this Workspace. Invoke this CLI entry using the selected Node runtime; do not install another OpenSpec or modify its generated .runtime/sdable-tools/openspec snapshot. Project openspec/ documents remain the behavior authority.".into(),
        });
        }
    }
    if let Some(specs) = prepared_specs {
        semantic_documents.extend_from_slice(specs);
    } else if exact_materials {
        let catalog = OpenSpecCatalog::inventory(&cwd).map_err(ErrorInput::source)?;
        for document in &catalog.specs {
            let selected = change.spec_keys.contains(&document.key)
                || change
                    .requirements
                    .iter()
                    .any(|requirement| requirement.spec == document.capability_id());
            if selected {
                semantic_documents.push(sdable_core::session_context::ContextDocument {
                    kind: "spec".into(),
                    key: document.key.clone(),
                    path: document.path.to_string_lossy().into_owned(),
                    content: document.raw_source.clone(),
                });
            }
        }
    }
    for principle in &principles {
        semantic_documents.push(sdable_core::session_context::ContextDocument {
            kind: "principle".into(),
            key: principle.key.clone(),
            path: principle.key.clone(),
            content: principle.content.clone(),
        });
    }
    if exact_materials && let Some(change_name) = change.open_spec_change_name.as_deref() {
        let proposal_root = cwd.join("openspec").join("changes").join(change_name);
        collect_context_markdown(
            &proposal_root,
            &proposal_root,
            "proposedChange",
            &mut semantic_documents,
        )?;
    }
    let (accepted_guide, guide_impacts) = if exact_materials {
        let guide = owners.guide.snapshot(&session.project_id)?;
        (
            guide.accepted_for_project(&session.project_id),
            guide.impacts_for_change(change_id),
        )
    } else {
        (Vec::new(), Vec::new())
    };
    let turn_policy = read.turn_policy();
    let mut current_task = turn_policy
        .and_then(|policy| policy.discussion_guidance(Some(change.stage)))
        .map(str::to_owned)
        .unwrap_or_else(|| sdable_core::session_context::current_stage_task(change.stage).to_owned());
    if let Some(git) = &change_git {
        current_task.push_str(&format!(
            " Work inside the supplied Workspace, currently on {} at commit {}; the Change destination is separate metadata.",
            git.ref_name, git.workspace_head
        ));
        if git.dirty {
            current_task.push_str(
                " The Workspace contains uncommitted material; inspect and preserve existing work.",
            );
        }
    }
    let available_services = if change.stage == sdable_core::authority::Stage::Draft {
        owner.draft_services(session, change_id)?
    } else {
        Vec::new()
    };
    let (workspace_observation, workspace_material_change) = match runtime
        .rework_context
        .as_ref()
        .map(|_| owner.rework_observation(change, &cwd))
        .transpose()
    {
        Ok(observation) => (observation, None),
        Err(error) => {
            let Some(detail) = crate::git::GitMaterialError::material_change(&error) else {
                return Err(error);
            };
            (None, Some(detail.to_owned()))
        }
    };
    let preview_context = (change.stage == sdable_core::authority::Stage::Running
        && read.turn_policy().is_none_or(TurnContextPolicy::includes_execution))
        .then(|| owner.preview_context(change));
    let implementation_execution = turn_policy
        .is_none_or(TurnContextPolicy::includes_execution)
        .then(|| implementation_for_session(session, &runtime))
        .flatten();
    let context = sdable_core::session_context::SessionContextEnvelope {
        schema_version: sdable_core::session_context::SESSION_CONTEXT_SCHEMA_VERSION,
        output_locale,
        lifecycle: if read.is_prompt() { Vec::new() } else { sdable_core::session_context::lifecycle_definitions() },
        current_stage: Some(change.stage),
        current_task,
        implementation_execution,
        session_space,
        subject: session.subject.clone(),
        project_id: session.project_id.clone(),
        workspace: cwd.to_string_lossy().into_owned(),

        change_git,
        rework_context: runtime.rework_context,
        workspace_observation,
        workspace_material_change,
        preview_context,
        peer_sessions: peer_context.sessions,
        peer_sessions_omitted: peer_context.omitted_count,
        context_changes: context_change_set.changes,
        context_changes_omitted: context_change_set.omitted_count,
        change: Some(runtime.change),
        attempt,
        change_integrity: Some(runtime.integrity),
        change_state: Some(runtime.state),
        available_services,
        semantic_documents,
        evidence: runtime.evidence,
        evidence_bindings: runtime.evidence_bindings,
        candidates: runtime.candidates,
        guide_discovery,
        accepted_guide,
        guide_impacts,
    };
    Ok((cwd, context))
}

pub(super) fn draft_service_summaries(
    runtime: &sdable_core::runtime::RuntimeStore,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
    node: Option<&sdable_core::node_runtime::NodeExecutionBasis>,
) -> Result<Vec<sdable_core::session_context::ContextServiceSummary>, ErrorInput> {
    let mut effective = runtime
        .effective_selection(project, change, node.map(|node| node.digest.as_str()))
        .map_err(ErrorInput::source)?;
    effective.selected_service_ids = runtime
        .resolve_selection(&effective)
        .map_err(ErrorInput::source)?
        .into_iter()
        .map(|service| service.id)
        .collect();
    Ok(sdable_core::session_context::context_service_summaries(
        &runtime.services(project),
        Some(&effective),
    ))
}

pub(super) fn implementation_for_session(
    session: &sdable_core::session::AgentSession,
    runtime: &sdable_core::change_runtime::ChangeRuntime,
) -> Option<sdable_core::session_context::ImplementationObjective> {
    if runtime.change.stage != sdable_core::authority::Stage::Running
        || session.project_id != runtime.change.project_id
        || session.change_id() != Some(&runtime.change.id)
        || session.attempt_id != runtime.change.attempt_id
        || !super::session_capabilities::for_session(session)
            .allows(super::session_capabilities::RoleGrant::SubmitReady)
    {
        return None;
    }
    runtime
        .active_implementation()
        .filter(|execution| execution.attempt_id == runtime.change.attempt_id)
        .map(Into::into)
}

fn collect_context_markdown(
    root: &std::path::Path,
    directory: &std::path::Path,
    kind: &str,
    output: &mut Vec<sdable_core::session_context::ContextDocument>,
) -> Result<(), ErrorInput> {
    if !directory.is_dir() {
        return Ok(());
    }
    for entry in std::fs::read_dir(directory).map_err(ErrorInput::source)? {
        let entry = entry.map_err(ErrorInput::source)?;
        let file_type = entry.file_type().map_err(ErrorInput::source)?;
        let path = entry.path();
        if file_type.is_symlink() {
            continue;
        }
        if file_type.is_dir() {
            collect_context_markdown(root, &path, kind, output)?;
        } else if path.extension().and_then(|extension| extension.to_str()) == Some("md") {
            let relative = path
                .strip_prefix(root)
                .map_err(ErrorInput::source)?
                .to_string_lossy()
                .into_owned();
            output.push(sdable_core::session_context::ContextDocument {
                kind: kind.into(),
                key: relative,
                path: path.to_string_lossy().into_owned(),
                content: std::fs::read_to_string(&path).map_err(ErrorInput::source)?,
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use sdable_core::ProjectId;
    use sdable_core::authority::{ChangeId, Stage};
    use sdable_core::session::SessionStore;

    fn store_with_session(
        provider_session_id: Option<&str>,
        workspace: Option<&str>,
    ) -> (SessionStore, sdable_core::session::AgentSession) {
        let mut store = SessionStore::default();
        let session = store
            .open_change_session(
                &ProjectId::from("project:context-workspace".to_string()),
                ChangeId::from("change:context-workspace".to_string()),
                Vec::new(),
                Stage::Draft,
                None,
                "codex".to_string(),
                "open:context-workspace".to_string(),
            )
            .expect("open Change Session");
        let mut value = serde_json::to_value(&store).expect("serialize store");
        let session_value = &mut value["sessions"][session.id.as_str()];
        session_value["providerSessionId"] = serde_json::to_value(provider_session_id).unwrap();
        session_value["providerWorkspace"] = serde_json::to_value(workspace).unwrap();
        let store: SessionStore = serde_json::from_value(value).expect("restore store");
        let session = store.session(&session.id).expect("restored Session").clone();
        (store, session)
    }

    #[test]
    fn bound_session_uses_its_persisted_workspace_across_change_stage_and_dispatch() {
        let (store, session) = store_with_session(Some("provider:context"), Some("/project/source"));
        let cwd = session_turn_directory(true, &session, || {
            Ok(PathBuf::from("/project/.sdable/worktree/running"))
        })
        .expect("resolved turn directory");
        assert_eq!(cwd, PathBuf::from("/project/source"));
        let provider_id =
            crate::commands::agent_provider_route::provider_route(&store, &session.id)
                .expect("bound route")
                .dispatch_session_id(&cwd)
                .expect("dispatch into the same directory");
        assert_eq!(provider_id.as_deref(), Some("provider:context"));
    }

    #[test]
    fn fresh_session_uses_the_current_legal_directory() {
        let (_, session) = store_with_session(None, None);
        let cwd = session_turn_directory(true, &session, || {
            Ok(PathBuf::from("/project/.sdable/worktree/running"))
        })
        .expect("resolved turn directory");
        assert_eq!(cwd, PathBuf::from("/project/.sdable/worktree/running"));
    }

    #[test]
    fn partial_provider_binding_does_not_select_a_directory() {
        let (_, session) = store_with_session(None, Some("/project/source"));
        let cwd = session_turn_directory(true, &session, || Ok(PathBuf::from("/project/source")))
            .expect("resolved turn directory");
        assert_eq!(cwd, PathBuf::from("/project/source"));
    }
}
