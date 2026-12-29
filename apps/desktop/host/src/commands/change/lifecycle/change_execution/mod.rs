use super::*;
use sdable_core::error::ErrorInput;
use sdable_core::openspec::OpenSpecCatalog;
use std::{ops::ControlFlow, path::Path};

mod openspec_check;

struct PreparedRunningBasis {
    workspace: crate::git::VerifiedWorkspace,
    workspace_id: sdable_core::authority::WorkspaceId,
    destination_ref: String,
    destination_head: String,
    semantic_fingerprint: String,
    effective_principle_keys: Vec<String>,
}

fn cleanup_unbound_draft_workspace(
    state: &RegistryState,
    project_id: &ProjectId,
    change_id: &str,
    expected_workspace_id: &sdable_core::authority::WorkspaceId,
    expected_commit: &str,
    command_id: &str,
) -> Result<(), ErrorInput> {
    let change_id = sdable_core::authority::ChangeId::from(change_id.to_string());
    let change = load_change_runtime(state, project_id, &change_id)?.change;
    state.git.execute_sync(|git| {
        cleanup_current_unbound_workspace(
            &git.with_receipt_owner(crate::git::ReceiptOwner {
                project_id: project_id.clone(),
                command_id: command_id.to_owned(),
            }),
            &change,
            expected_workspace_id,
            expected_commit,
            || registered_project_source(state, &change.project_id),
        )
    })
}

fn cleanup_current_unbound_workspace(
    git: &crate::git::GitSession,
    change: &ChangeRecord,
    expected_workspace_id: &sdable_core::authority::WorkspaceId,
    expected_commit: &str,
    source: impl FnOnce() -> Result<PathBuf, ErrorInput>,
) -> Result<(), ErrorInput> {
    if change.stage != sdable_core::authority::Stage::Draft
        || change.attempt_id.is_some()
        || change.workspace.id.as_ref() != Some(expected_workspace_id)
    {
        return Ok(());
    }
    let source = source()?;
    git.with_business_scope(change.project_id.clone(), Some(change.id.clone()))
        .remove_temporary_workspace(&source, expected_workspace_id.as_str(), expected_commit)
        .map_err(ErrorInput::source)
}

fn discard_legacy_draft_preparation(
    state: &RegistryState,
    change: ChangeRecord,
    command_id: &str,
) -> Result<ChangeRecord, ErrorInput> {
    if change.frozen_definition.is_none() && change.attempt_id.is_none() {
        return Ok(change);
    }
    let source_path = registered_project_source(state, &change.project_id)?;
    state.git.execute_sync(|git| {
        cleanup_legacy_draft_workspace(
            &git.with_receipt_owner(crate::git::ReceiptOwner {
                project_id: change.project_id.clone(),
                command_id: command_id.to_owned(),
            }),
            &source_path,
            &change,
        )
    })?;
    if let Some(attempt) = change.attempt_id.as_ref() {
        super::terminal_capture::release(state, &change.project_id, attempt)?;
    }
    state
        .change
        .update_authority(&change.project_id, &change.id, &[], &[], |authority| {
            authority
                .discard_draft_preparation(&change.project_id, &change.id)
                .map_err(ErrorInput::from)
        })
}

fn cleanup_legacy_draft_workspace(
    git: &crate::git::GitSession,
    source: &std::path::Path,
    change: &ChangeRecord,
) -> Result<(), ErrorInput> {
    let workspace_id = change.workspace.id.as_ref().ok_or_else(|| {
        ErrorInput::message("Legacy Draft cleanup requires its original Workspace identity")
    })?;
    let expected_commit = change.workspace.base_head.as_deref().ok_or_else(|| {
        ErrorInput::message(
            "Legacy Draft cleanup has no original execution commit; retaining material",
        )
    })?;
    git.with_business_scope(change.project_id.clone(), Some(change.id.clone()))
        .remove_temporary_workspace(source, workspace_id.as_str(), expected_commit)
        .map_err(ErrorInput::source)
}

fn prepare_running_basis(
    state: &RegistryState,
    change: &ChangeRecord,
    execution_commit: &str,
    command_id: &str,
    initiative: Option<&sdable_core::initiative_plan::InitiativeStartBasis>,
    record: &mut dyn FnMut(
        sdable_core::checks::CheckItem,
    ) -> Result<(), sdable_core::error::ScopedError>,
) -> Result<
    ControlFlow<sdable_core::checks::CheckItem, PreparedRunningBasis>,
    startup_execution::StartupFailure,
> {
    let source_path =
        registered_project_source(state, &change.project_id).map_err(openspec_check::failed)?;
    let observation = state
        .git
        .execute_sync(|git| git.observe(&source_path).map_err(ErrorInput::source))
        .map_err(openspec_check::failed)?;
    let destination_ref = change
        .destination_ref
        .clone()
        .or(observation.branch)
        .unwrap_or_else(|| "HEAD".to_string());
    if let Some(initiative) = initiative {
        let target = state.git.execute_sync(|git| {
            super::change_draft::resolve_change_ref(git, &source_path, Some(destination_ref.clone()))
        })?.1;
        if target != execution_commit {
            return Ok(ControlFlow::Break(openspec_check::initiative_basis_changed()));
        }
        let includes_predecessors = state.git.execute_sync(|git| {
            for (_, integrated) in &initiative.predecessors {
                if !git.is_ancestor(&source_path, integrated, execution_commit).map_err(ErrorInput::source)? {
                    return Ok(false);
                }
            }
            Ok(true)
        })?;
        if !includes_predecessors {
            return Ok(ControlFlow::Break(openspec_check::initiative_target_missing_predecessor()));
        }
    }
    state
        .git
        .execute_sync(|git| {
            git.verify_exact_commit(&source_path, execution_commit)
                .map_err(ErrorInput::source)
        })
        .map_err(openspec_check::failed)?;
    if let Some(plan) = change.observation.as_ref().and_then(|o| o.restoration.as_ref()) {
        state.git.execute_sync(|git| git.check_restoration(&source_path, execution_commit, plan)
            .map_err(ErrorInput::source)).map_err(openspec_check::failed)?;
    }
    let missing = state.git.execute_sync(|git| {
        git.missing_checkout_files(
            &source_path,
            execution_commit,
            change.workspace.id.as_ref().map(|id| id.as_str()),
        ).map_err(ErrorInput::source)
    }).map_err(openspec_check::failed)?;
    if !missing.is_empty() {
        return Ok(ControlFlow::Break(openspec_check::missing_files(missing)));
    }
    let check = openspec_check::inspect(
        state,
        change,
        &source_path,
        &destination_ref,
        execution_commit,
        command_id,
        initiative.is_some(),
    )?;
    let blocked = matches!(
        check.state,
        sdable_core::checks::CheckState::Settled {
            conclusion: sdable_core::checks::CheckConclusion::Blocked { .. },
        }
    );
    if blocked {
        return Ok(ControlFlow::Break(check));
    }
    record(check)?;
    let destination_head = execution_commit.to_string();
    let workspace_id = change
        .workspace
        .id
        .clone()
        .ok_or_else(|| "Change has no Workspace identity")?;
    let workspace = state.git.execute_sync(|git| {
        ensure_workspace_at_commit(
            &git.with_business_scope(change.project_id.clone(), Some(change.id.clone()))
                .with_receipt_owner(crate::git::ReceiptOwner {
                    project_id: change.project_id.clone(),
                    command_id: command_id.to_owned(),
                }),
            &source_path,
            workspace_id.as_str(),
            execution_commit,
            Some(&destination_ref),
        )
    })?;
    let initial = state
        .git
        .execute_sync(|git| git.observe(&workspace.path).map_err(ErrorInput::source))?;
    if initial.dirty() {
        return Err("Attempt preparation requires clean isolated material".into());
    }
    if let Some(documents) = change
        .definition_documents
        .as_ref()
        .filter(|_| change.definition_fingerprint.is_some())
    {
        let node = selected_node_command(state)?;
        write_definition_documents(
            crate::control_plane::process::command_executor().as_ref(),
            &workspace.path,
            &state.resource_dir,
            node.as_deref(),
            change,
            documents,
            state
                .git
                .execute_sync(|git| {
                    crate::commands::context_governance::creation_pin(
                        git,
                        &source_path,
                        &state.change,
                        &change.project_id,
                        Some(&change.id),
                    )
                })?
                .as_deref(),
        )?;
    }
    if let Some(plan) = change.observation.as_ref().and_then(|o| o.restoration.as_ref()) {
        state.git.execute_sync(|git| git.restore_workspace_file(&workspace.path, execution_commit, plan)
            .map_err(ErrorInput::source))?;
    }
    openspec_check::validate_workspace_context(change, &workspace.path)?;
    let projected_requirement_keys = change
        .requirements
        .iter()
        .map(|requirement| requirement.id.as_str().to_string())
        .collect::<Vec<_>>();
    if projected_requirement_keys != change.requirement_keys {
        return Err(
            "the Change Requirement projection does not match its recorded identities".into(),
        );
    }
    if change
        .requirements
        .iter()
        .any(|requirement| requirement.change_id != change.id)
    {
        return Err("a projected Requirement belongs to another Change".into());
    }
    let selected_principles = state
        .change
        .behavior
        .snapshot(&change.project_id)?
        .effective_for_project(&change.project_id, &change.principle_keys)
        .map_err(sdable_core::error::ErrorInput::message)?;
    let effective_principle_keys = selected_principles
        .iter()
        .map(|principle| principle.key.clone())
        .collect::<Vec<_>>();
    let catalog = inspect_change_catalog(state, &workspace.path)?;
    let semantic_fingerprint = sdable_core::principle::basis_fingerprint(
        &catalog.semantic_fingerprint(),
        &selected_principles,
    );
    Ok(ControlFlow::Continue(PreparedRunningBasis {
        workspace,
        workspace_id,
        destination_ref,
        destination_head,
        semantic_fingerprint,
        effective_principle_keys,
    }))
}

fn inspect_change_catalog(
    state: &RegistryState,
    workspace: &Path,
) -> Result<OpenSpecCatalog, ErrorInput> {
    let baseline = OpenSpecCatalog::read_baseline(workspace).map_err(ErrorInput::source)?;
    if baseline.specs.is_empty() {
        return Ok(baseline);
    }
    let node = selected_node_command(state)?;
    baseline
        .project(
            crate::control_plane::process::command_executor().as_ref(),
            workspace,
            &state.resource_dir,
            node.as_deref(),
        )
        .map_err(ErrorInput::source)
}

pub(super) async fn approve_and_run_change_result(
    app: tauri::AppHandle,
    project_id: String,
    change_id: String,
    expected_revision: u64,
    expected_commit: String,
    output_locale: sdable_core::session_context::OutputLocale,
    command_id: String,
) -> Result<startup_execution::StartupOutcome<ApproveAndRunResult>, startup_execution::StartupFailure>
{
    approve_and_run_change_from(
        app,
        project_id,
        change_id,
        expected_revision,
        expected_commit,
        output_locale,
        command_id,
        None,
    )
    .await
}

pub(super) async fn approve_and_run_change_from(
    app: tauri::AppHandle,
    project_id: String,
    change_id: String,
    expected_revision: u64,
    expected_commit: String,
    output_locale: sdable_core::session_context::OutputLocale,
    command_id: String,
    delegated: Option<sdable_core::orchestration::AdmittedOperation>,
) -> Result<startup_execution::StartupOutcome<ApproveAndRunResult>, startup_execution::StartupFailure>
{
    let state = app.state::<RegistryState>();
    let project_key = ProjectId::from(project_id.clone());
    let change_key = sdable_core::authority::ChangeId::from(change_id.clone());
    let initiative = delegated.as_ref()
        .and_then(|operation| operation.link().basis.get("initiative").cloned())
        .map(serde_json::from_value::<sdable_core::initiative_plan::InitiativeStartBasis>)
        .transpose()
        .map_err(ErrorInput::source)?;
    if let Some(admitted) = delegated.as_ref() {
        let admitted = admitted.clone();
        let validate_app = app.clone();
        let validate_project = project_key.clone();
        let validate_change = change_key.clone();
        let validate_command = command_id.clone();
        let validate_commit = expected_commit.clone();
        let mut validate_basis = serde_json::json!({"revision":expected_revision,"commit":validate_commit});
        if let Some(initiative) = &initiative {
            validate_basis["initiative"] = serde_json::to_value(initiative).map_err(ErrorInput::source)?;
            validate_basis["preparedMarkerId"] = admitted.link().basis["preparedMarkerId"].clone();
            validate_basis["initiativeStartKey"] = admitted.link().basis["initiativeStartKey"].clone();
        }
        control_plane::blocking::run("Delegated Start validation", move || {
            super::orchestration::validate_admitted(
                &validate_app.state::<RegistryState>(),
                &admitted,
                &validate_project,
                &validate_change,
                &validate_command,
                &validate_basis,
                sdable_core::orchestration::OperationKind::Start,
            )
        })
        .await?;
    }
    let request = serde_json::json!({"expectedRevision": expected_revision, "expectedCommit": expected_commit, "outputLocale": output_locale, "delegation":delegated.as_ref().map(|a|a.link())});
    if let Some(result) = startup_execution::completed_off_worker(
        app.clone(),
        project_key.clone(),
        change_id.clone(),
        sdable_core::action::ActionKey::ApproveAndRun,
        command_id.clone(),
        request.clone(),
    )
    .await?
    {
        return Ok(result);
    }
    let _execution_start =
        begin_scoped_execution_start(&state, &project_key, Some(&change_key)).await?;
    let runtime = load_change_runtime(&state, &project_key, &change_key)?;
    require_change_capability("Approve & Run", runtime.capabilities.approve_and_run)?;
    let component_use = startup_execution::preview_component_guard(&state).await?;
    let startup = match startup_execution::capture(&state, &project_key, &change_id).await? {
        startup_execution::StartupOutcome::Started(input) => input,
        startup_execution::StartupOutcome::Unready { unready } => {
            return Ok(startup_execution::StartupOutcome::Unready { unready });
        }
    };
    if let Some((_, wait)) = crate::commands::work_round::executor_wait::observe_startup(&state) {
        return Ok(startup_execution::StartupOutcome::Unready {
            unready: crate::commands::work_round::executor_wait::startup_unready(wait),
        });
    }
    let source = registered_project_source(&state, &project_key)?;
    let before = load_change_runtime(&state, &project_key, &change_key)?.change;
    let workspace_id = before
        .workspace
        .id
        .as_ref()
        .ok_or("Change has no Workspace identity")?;
    let workspace_preexisted = crate::git::workspace_path(&source, workspace_id.as_str())
        .map_err(ErrorInput::source)?
        .exists();
    let execution = startup_execution::begin(
        &state,
        &project_key,
        &change_id,
        sdable_core::action::ActionKey::ApproveAndRun,
        &startup,
        &command_id,
        request,
    )
    .await?;
    let confirmed_commit = expected_commit.clone();
    let delegated_request = delegated.is_some();
    let cleanup_commit = expected_commit.trim().to_owned();
    let cleanup_command = command_id.clone();
    let workspace_id = workspace_id.clone();
    let execution_app = app.clone();
    let clear_project = project_key.clone();
    let outcome = execution.execute_async(move |execution| Box::pin(async move {
        let mut result = crate::response::unwind::future("approveAndRunChange",
            std::panic::AssertUnwindSafe(approve_and_run_change_impl(
                execution_app.clone(), project_id, change_id.clone(), expected_revision,
                expected_commit, output_locale, command_id, initiative, Arc::clone(&_execution_start), component_use.clone(), execution, &startup,
            ))).await.and_then(|result| result.map_err(|error| error.0));
        let superseded_initiative = matches!(&result, Ok(ControlFlow::Break(check))
            if openspec_check::is_initiative_basis_changed(check));
        if !workspace_preexisted && (result.is_err() || superseded_initiative) {
            let cleanup_guard = Arc::clone(&_execution_start);
            let cleanup_components = component_use.clone();
            let cleanup = control_plane::blocking::run("Unbound Workspace cleanup", move || {
                let _execution_start = cleanup_guard;
                let _components = cleanup_components;
                crate::response::unwind::sync(
                    "unboundWorkspaceCleanup", std::panic::AssertUnwindSafe(|| {
                        cleanup_unbound_draft_workspace(&execution_app.state::<RegistryState>(), &project_key, &change_id, &workspace_id, &cleanup_commit, &cleanup_command)
                    }),
                ).map_err(ErrorInput::from).and_then(|result| result)
            }).await;
            if let Err(handling) = cleanup {
                let handling = sdable_core::error::ErrorScope::named("errorHandlingFailed").capture(handling);
                if let Err(error) = &mut result {
                    error.handling_failed(handling);
                } else if let Ok(ControlFlow::Break(check)) = &result {
                    let mut error = sdable_core::error::ErrorScope::named("approveAndRunChange")
                        .capture(ErrorInput::message("Initiative start basis changed before commit"));
                    error.context = serde_json::json!({"startupChecks":[check]});
                    error.handling_failed(handling);
                    result = Err(error);
                }
            }
        }
        match result? {
            ControlFlow::Continue(value) => Ok(startup_execution::StartupOutcome::Started(value)),
            ControlFlow::Break(check) => {
                Ok(startup_execution::StartupOutcome::Unready {
                    unready: startup_execution::ComponentsUnready::single_check(check),
                })
            }
        }
    }), move |outcome| {
        let startup_execution::StartupOutcome::Started(value) = outcome else { return (None, None) };
        (
        Some(serde_json::json!({
            "changeId": value.change.id.as_str(), "revision": value.change.revision,
            "attemptId": value.change.attempt_id.as_ref().map(|id| id.as_str()),
            "sessionId": value.session_id.as_str(), "executionCommit": confirmed_commit,
            "outputLocale": output_locale,
            "humanCommand": (!delegated_request).then(||crate::i18n::change_command_summary(crate::i18n::advance_change_command(output_locale), &value.change.title)),
            "executionSource": if delegated_request { "delegated" } else { "human" },
        })), Some(value.change.revision),
        )
    })
    .await
    .map_err(startup_execution::StartupFailure::from)?;
    if matches!(outcome, startup_execution::StartupOutcome::Started(_)) {
        crate::commands::work_round::executor_wait::clear_after_dispatch(
            &app,
            &clear_project,
            &change_key,
        );
        crate::commands::work_round::executor_wait::complete_startup_resume(
            &state,
            &clear_project,
            &change_key,
        );
    }
    Ok(outcome)
}
#[tauri::command(root = "crate")]
pub async fn approve_and_run_change(
    app: tauri::AppHandle,
    project_id: String,
    change_id: String,
    expected_revision: u64,
    expected_commit: String,
    output_locale: sdable_core::session_context::OutputLocale,
    command_id: String,
) -> crate::response::AppResponse {
    let result = approve_and_run_change_result(
        app,
        project_id,
        change_id,
        expected_revision,
        expected_commit,
        output_locale,
        command_id,
    )
    .await;
    crate::response::AppResponse::from_scoped_result(
        sdable_core::error::ErrorScope::named("approve_and_run_change"),
        output_locale,
        result,
    )
}
pub(super) async fn approve_and_run_change_impl(
    app: tauri::AppHandle,
    project_id: String,
    change_id: String,
    expected_revision: u64,
    expected_commit: String,
    output_locale: sdable_core::session_context::OutputLocale,
    command_id: String,
    initiative: Option<sdable_core::initiative_plan::InitiativeStartBasis>,
    execution_start: Arc<super::command_support::ProjectExecutionStartGuard>,
    component_use: Option<Arc<crate::preview_bundle::ServiceUseGuard>>,
    execution: &mut control_plane::managed_execution::ManagedExecution<'_>,
    startup: &startup_execution::StartupInput,
) -> Result<
    ControlFlow<sdable_core::checks::CheckItem, ApproveAndRunResult>,
    startup_execution::StartupFailure,
> {
    let project_key = ProjectId::from(project_id.clone());
    let change_key = sdable_core::authority::ChangeId::from(change_id.clone());
    let work_app = app.clone();
    let work_startup = startup.clone();
    let work_guard = Arc::clone(&execution_start);
    let work_components = component_use.clone();
    let prepared = execution
        .draft_preflight_blocking(move |record| {
            let _execution_start = work_guard;
            let _components = work_components;
            let app = work_app;
            let startup = &work_startup;

            let result: Result<_, startup_execution::StartupFailure> = (|| {
                let mut context = load_run_change_context(
                    &app.state::<RegistryState>(),
                    project_key.clone(),
                    change_key.clone(),
                    expected_revision,
                    command_id.clone(),
                    sdable_core::change_context::RunMode::ApproveAndRun,
                )?;
                let runtime = context
                    .facts
                    .as_ref()
                    .map(|facts| &facts.runtime)
                    .ok_or_else(|| "Approve & Run context has no Change facts")?;
                let current = discard_legacy_draft_preparation(
                    &app.state::<RegistryState>(),
                    runtime.change.clone(),
                    &command_id,
                )?;
                if expected_commit.trim().is_empty() {
                    return Err(
                        "Approve & Run requires the exact confirmed execution commit".into(),
                    );
                }
                let prepared = match prepare_running_basis(
                    &app.state::<RegistryState>(),
                    &current,
                    expected_commit.trim(),
                    &command_id,
                    initiative.as_ref(),
                    record,
                )? {
                    ControlFlow::Continue(prepared) => prepared,
                    ControlFlow::Break(check) => return Ok(ControlFlow::Break(check)),
                };
                startup_execution::qualify(&app.state::<RegistryState>(), startup)?;
                let selected_principles = app
                    .state::<RegistryState>()
                    .change
                    .behavior
                    .snapshot(&project_key)?
                    .effective_for_project(&project_key, &current.principle_keys)
                    .map_err(sdable_core::error::ErrorInput::message)?;
                let state = app.state::<RegistryState>();
                let current_catalog = inspect_change_catalog(&state, &prepared.workspace.path)?;
                let current_fingerprint = sdable_core::principle::basis_fingerprint(
                    &current_catalog.semantic_fingerprint(),
                    &selected_principles,
                );
                if current_fingerprint != prepared.semantic_fingerprint {
                    return Err(
            "OpenSpec or Principle basis changed while Approve & Run was preparing materials"
                .into(),
        );
                }
                plan_run_session(&app.state::<RegistryState>(), &mut context, "approveAndRun")?;
                if initiative.is_some() {
                    let state = app.state::<RegistryState>();
                    let source = registered_project_source(&state, &project_key)?;
                    let (_, actual) = state.git.execute_sync(|git| {
                        super::change_draft::resolve_change_ref(
                            git, &source, Some(prepared.destination_ref.clone()),
                        )
                    })?;
                    if actual != prepared.destination_head {
                        return Ok(ControlFlow::Break(openspec_check::initiative_basis_changed()));
                    }
                }
                let attempt_id =
                    sdable_core::authority::AttemptId::from(format!("attempt:{command_id}"));
                let running = {
                    let state = app.state::<RegistryState>();
                    state
                        .change
                        .authority
                        .write_owned(&project_key, |authority| {
                            let start_command = sdable_core::authority::CommandId::from(format!(
                                "{command_id}:start"
                            ));
                            let mut transaction = authority.begin_change(
                                &project_key,
                                &change_key,
                                &[start_command.clone()],
                                &[],
                            )?;
                            if let Some(expected) = &initiative
                                && !transaction.matches_initiative_start(&change_key, expected)?
                            {
                                return Ok(None);
                            }
                            let running = transaction.begin_running_with_basis(
                                &project_key,
                                &change_key,
                                start_command,
                                current.revision,
                                attempt_id.clone(),
                                prepared.workspace_id.clone(),
                                prepared.destination_ref.clone(),
                                prepared.destination_head.clone(),
                                prepared.semantic_fingerprint.clone(),
                                prepared.effective_principle_keys.clone(),
                            )?;
                            transaction.commit()?;
                            Ok(Some(running))
                        })?
                };
                let Some(running) = running else {
                    return Ok(ControlFlow::Break(openspec_check::initiative_basis_changed()));
                };
                emit_change_projection_invalidation(&app.state::<RegistryState>(), &project_key);
                app.state::<RegistryState>()
                    .publish_change_summaries(&project_key, std::slice::from_ref(&change_key));
                app.state::<RegistryState>()
                    .change
                    .cancel_superseded_definition_action(&project_key, &change_key)?;
                refresh_run_context_facts(&app.state::<RegistryState>(), &mut context)?;
                context
                    .advance(sdable_core::change_context::ChangeContextPhase::Prepared)
                    .map_err(sdable_core::error::ErrorInput::message)?;
                Ok(ControlFlow::Continue((context, running)))
            })();
            result.map_err(|error| error.0)
        })
        .await?;
    let (mut context, running) = match prepared {
        ControlFlow::Continue(prepared) => prepared,
        ControlFlow::Break(check) => return Ok(ControlFlow::Break(check)),
    };
    let services = execute_run_context(
        &app,
        &mut context,
        &running,
        output_locale,
        "approveAndRun",
        execution,
        startup,
        &execution_start,
    )
    .await?;
    let session_id = context
        .action
        .session_id
        .clone()
        .ok_or_else(|| "Approve & Run completed without an execution Session")?;
    Ok(ControlFlow::Continue(ApproveAndRunResult {
        change: running,
        services,
        session_id,
    }))
}

#[cfg(test)]
mod tests;
