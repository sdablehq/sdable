use super::*;
use sdable_core::error::{ErrorInput, ErrorScope};
use sdable_core::session::{DefinitionPlanRepository, ProjectPlanConfirmation};

fn current_save(command: &ProjectPlanConfirmation) -> bool {
    command.action_execution_id.as_str() == format!("project-plan-save:{}", command.command_id)
}

fn owner_key(command_id: &str) -> String {
    format!("project-plan-confirm:{command_id}")
}

pub(super) fn repository(
    state: &RegistryState,
    project: &ProjectId,
) -> Result<DefinitionPlanRepository, ErrorInput> {
    let database = super::definition_instructions::project_database_path(state, project)?;
    DefinitionPlanRepository::open(&database, project).map_err(ErrorInput::source)
}

pub(crate) fn projection(
    state: &RegistryState,
    project: &ProjectId,
    command: &ProjectPlanConfirmation,
    locale: sdable_core::session_context::OutputLocale,
) -> Result<serde_json::Value, ErrorInput> {
    let action_id = command.action_id();
    let action = state
        .change
        .action_snapshot(project, &ActionReadScope::Execution(action_id.clone()))?
        .execution(&action_id)
        .cloned();
    let mut result = command
        .change_id
        .as_ref()
        .map(|change| {
            super::definition_materialization::definition_materialization_receipt(
                state,
                project,
                change,
                action_id.as_str(),
                locale,
            )
        })
        .transpose()?
        .flatten();
    let created_change = state.change.authority.read_owned(project, |authority| {
        authority
            .creation_command_receipt(project, &command.creation_command())
            .map_err(ErrorInput::source)
    })?;
    if command.version.review.is_legacy_standalone()
        && action.as_ref().is_some_and(|a| {
            a.status == sdable_core::action::ActionStatus::Completed
                && a.source_command_id.as_deref() == Some(command.command_id.as_str())
                && a.confirmation_basis.as_deref() == Some(command.version.version_id.as_str())
        })
        && let Some(receipt) = created_change.as_ref()
        && Some(&receipt.id) == command.change_id.as_ref()
        && receipt.legacy_scope == command.version.review.legacy_scope
    {
        result = Some(
            serde_json::json!({"status":"completed","actionExecutionId":action_id,
            "changeRevision":receipt.revision,"definitionFingerprint":receipt.definition_fingerprint,
            "requirements":receipt.requirements,"valid":true,"message":crate::i18n::definition_recorded(locale)}),
        );
    }
    let basis = command.basis().map_err(ErrorInput::source)?;
    let database = super::definition_instructions::project_database_path(state, project)?;
    let initiative =
        sdable_core::initiative_plan::InitiativePlanRepository::open(&database, project)
            .map_err(ErrorInput::source)?
            .membership_for_plan(&command.version.plan_id)
            .map_err(ErrorInput::source)?;
    Ok(serde_json::json!({
        "planId": command.version.plan_id,
        "initiative": initiative,
        "command": {
            "commandId":command.command_id, "eventId":command.version.version_id,
            "basis":basis, "changeId":command.change_id,
            "actionExecutionId":action_id, "lastError":command.last_error, "canResume":current_save(command),
            "proposal":{
                "eventId":command.version.version_id,"originTurnId":null,
                "sequence":command.version.sequence,"fingerprint":command.version.fingerprint,
                "review":command.version.review,"materialCommit":command.version.material_commit
            }
        },
        "action":action,"result":result,"createdChange":created_change,
        "error":command.last_error,
        "ownerActive":super::definition_confirmation::save_owner_active(state, project, &owner_key(&command.command_id)),
    }))
}

pub(super) fn confirm(
    app: &tauri::AppHandle,
    state: &RegistryState,
    project: &ProjectId,
    plan: &str,
    version: &str,
    fingerprint: &str,
    command_id: &str,
    locale: sdable_core::session_context::OutputLocale,
) -> Result<serde_json::Value, ErrorInput> {
    let repository = repository(state, project)?;
    let superseded = || {
        serde_json::json!({
            "kind":"stateChanged", "planId":plan, "proposalEventId":version, "reason":"superseded"
        })
    };
    use sdable_core::session::ProjectPlanConfirmationRoute;
    let redirect = |initiative| serde_json::json!({ "kind": "initiative", "planId": plan, "initiative": initiative });
    let key = owner_key(command_id);
    let owner = loop {
        if let Some(owner) = super::definition_confirmation::SaveOwner::acquire_owned(
            &state.execution_registry,
            &state.sessions,
            project,
            &key,
        )? {
            break owner;
        }
        let admission = state
            .execution_registry
            .lock()
            .map_err(|_| "execution registry lock poisoned")?
            .definition_save_owners
            .get(&(project.clone(), key.clone()))
            .cloned();
        if let Some(admission) = admission {
            admission.wait();
        }
        if let Some(command) = repository
            .replay_project_plan_confirmation(plan, version, fingerprint, command_id)
            .map_err(ErrorInput::source)?
        {
            return Ok(
                serde_json::json!({"kind":"accepted","save":projection(state, project, &command, locale)?}),
            );
        }
    };
    if let Some(command) = repository
        .replay_project_plan_confirmation(plan, version, fingerprint, command_id)
        .map_err(ErrorInput::source)?
    {
        if !current_save(&command) {
            return Ok(
                serde_json::json!({"kind":"accepted","save":projection(state, project, &command, locale)?}),
            );
        }
    } else {
        let exact = match repository
            .project_plan_confirmation_route(plan, version, fingerprint)
            .map_err(ErrorInput::source)?
        {
            ProjectPlanConfirmationRoute::Individual(exact) => exact,
            ProjectPlanConfirmationRoute::Initiative(link) => return Ok(redirect(link)),
            ProjectPlanConfirmationRoute::Unavailable => return Ok(superseded()),
        };
        let material = exact
            .material_commit
            .as_deref()
            .ok_or("Project plan material is unavailable")?;
        resolve_target(
            state,
            project,
            &exact.review,
            exact.schema_binding.as_ref(),
            material,
        )?;
    }
    let mut command = match repository
        .admit_project_plan_confirmation(plan, version, fingerprint, command_id)
        .map_err(ErrorInput::source)?
    {
        ProjectPlanConfirmationRoute::Individual(command) => command,
        ProjectPlanConfirmationRoute::Initiative(link) => return Ok(redirect(link)),
        ProjectPlanConfirmationRoute::Unavailable => return Ok(superseded()),
    };
    owner.mark_admission_finished();
    publish(state, &repository, project, plan);
    let failure = execute_admitted(app, state, project, &repository, &mut command, &owner, None)?;
    if let Some(failure) = failure.as_ref() {
        crate::response::native::remember_failure(failure);
    }
    let command = repository
        .project_plan_confirmation(&command.command_id)
        .map_err(ErrorInput::source)?
        .ok_or("Admitted Project plan confirmation is unavailable")?;
    drop(owner);
    publish(state, &repository, project, plan);
    Ok(serde_json::json!({"kind":"accepted","save":projection(state, project, &command, locale)?}))
}

fn execute_admitted(
    app: &tauri::AppHandle,
    state: &RegistryState,
    project: &ProjectId,
    repository: &DefinitionPlanRepository,
    command: &mut ProjectPlanConfirmation,
    owner: &super::definition_confirmation::SaveOwner,
    predecessors: Option<sdable_core::initiative_plan::InitiativePlanAncestors>,
) -> Result<Option<sdable_core::error::ScopedError>, ErrorInput> {
    let execution = execute(
        app,
        state,
        project,
        repository,
        command,
        owner,
        predecessors,
    );
    let mut failure = execution
        .err()
        .map(|error| ErrorScope::named("confirm_definition_review").capture(error));
    if let Err(error) = repository
        .record_project_plan_confirmation_error(&command.command_id, failure.as_ref())
        .map_err(ErrorInput::source)
    {
        if let Some(primary) = failure.as_mut() {
            primary.handling_failed(ErrorScope::named("errorHandlingFailed").capture(error));
            return Err(primary.clone().into());
        }
        return Err(error);
    }
    Ok(failure)
}

pub(crate) struct InitiativeMemberCreation<'a> {
    pub group_command: &'a str,
    pub plan: &'a str,
    pub version_id: &'a str,
    pub fingerprint: &'a str,
    pub predecessors: Option<sdable_core::initiative_plan::InitiativePlanAncestors>,
}

pub(crate) fn create_initiative_member(
    state: &RegistryState,
    project: &ProjectId,
    repository: &DefinitionPlanRepository,
    creation: InitiativeMemberCreation<'_>,
) -> Result<sdable_core::authority::ChangeId, ErrorInput> {
    let InitiativeMemberCreation {
        group_command,
        plan,
        version_id,
        fingerprint,
        predecessors,
    } = creation;
    let command_id = ProjectPlanConfirmation::member_command(group_command, plan);
    let key = owner_key(&command_id);
    let owner = loop {
        if let Some(owner) = super::definition_confirmation::SaveOwner::acquire_owned(
            &state.execution_registry,
            &state.sessions,
            project,
            &key,
        )? {
            break owner;
        }
        let admission = state
            .execution_registry
            .lock()
            .map_err(|_| "execution registry lock poisoned")?
            .definition_save_owners
            .get(&(project.clone(), key.clone()))
            .cloned();
        if let Some(admission) = admission {
            admission.wait();
        }
    };
    let mut command = repository
        .admit_initiative_member_confirmation(plan, version_id, fingerprint, &command_id)
        .map_err(ErrorInput::source)?;
    owner.mark_admission_finished();
    publish(state, repository, project, plan);
    let failure = execute_admitted(
        &state.app_handle,
        state,
        project,
        repository,
        &mut command,
        &owner,
        predecessors,
    )?;
    drop(owner);
    publish(state, repository, project, plan);
    if let Some(error) = failure {
        return Err(error.into());
    }
    command.change_id.ok_or_else(|| {
        ErrorInput::message("The initiative member Plan saved without a Change identity")
    })
}

fn publish(
    state: &RegistryState,
    repository: &DefinitionPlanRepository,
    project: &ProjectId,
    plan: &str,
) {
    if let Ok(sessions) = repository.project_plan_sessions(plan) {
        for session in sessions {
            crate::control_plane::session_realtime::publish_project_plan_view(
                state,
                project,
                &sdable_core::session::SessionId::from(session),
                plan,
                None,
            );
        }
    }
}

pub(super) fn resolve_target(
    state: &RegistryState,
    project: &ProjectId,
    review: &sdable_core::session::DefinitionReviewBundle,
    binding: Option<&sdable_core::openspec::SchemaBinding>,
    material: &str,
) -> Result<(String, bool), ErrorInput> {
    let source = registered_project_source(state, project)?;
    state.git.execute_sync(|git| {
        let (destination, observed) =
            super::change_draft::resolve_change_ref(git, &source, review.destination_ref.clone())?;
        if material == sdable_core::git_material::UNBORN_HEAD {
            if observed != sdable_core::git_material::UNBORN_HEAD {
                return Err(super::definition_validation::rejection(
                    "The confirmed unborn Git basis is no longer available",
                ));
            }
        } else {
            git.resolve_ref(&source, material)
                .map_err(ErrorInput::source)?;
        }
        let formal = match binding {
            Some(binding) => {
                let formal = binding.supports_contexts();
                if formal {
                    let current = sdable_core::openspec::formal_package_pin(&state.resource_dir)
                        .map_err(ErrorInput::source)?;
                    let expected = sdable_core::openspec::governance_pin_yaml(&binding.identity)
                        .map_err(ErrorInput::source)?;
                    if current != expected {
                        return Err(super::definition_validation::rejection(
                            "The installed Sdable workflow no longer matches this Plan's saved workflow identity; create a new Plan under the current workflow",
                        ));
                    }
                }
                formal
            }
            None => super::change_draft::check_draft_workflow(git, &source, material)?,
        };
        Ok((destination, formal))
    })
}

fn execute(
    app: &tauri::AppHandle,
    state: &RegistryState,
    project: &ProjectId,
    repository: &DefinitionPlanRepository,
    command: &mut ProjectPlanConfirmation,
    owner: &super::definition_confirmation::SaveOwner,
    predecessors: Option<sdable_core::initiative_plan::InitiativePlanAncestors>,
) -> Result<(), ErrorInput> {
    let permit = owner.permit()?;
    let database = state.sessions.store_path_continuation(project, permit)?;
    let review = command.version.review.clone();
    let locale = super::definition_confirmation::original_material_locale(&review)?;
    let action_id = command.action_id();
    let basis = command.basis().map_err(ErrorInput::source)?;
    let progress_owner = control_plane::change::DefinitionProgressOwner { project, permit };
    if command.change_id.is_none() {
        let preview = sdable_core::action::definition_plan::creation_preview(
            project,
            action_id.clone(),
            &command.command_id,
            &command.version.version_id,
            &basis.workspace_head,
            control_plane::now_ms()?,
        );
        let _ = app.emit("sdable-action-execution-progress", &preview);
    }
    let change = match command.change_id.clone() {
        Some(id) => id,
        None => {
            let key = command.creation_command();
            let existing =
                state
                    .change
                    .authority
                    .read_owned_continuation(project, permit, |authority| {
                        authority
                            .creation_command_receipt(project, &key)
                            .map_err(ErrorInput::source)
                    })?;
            let created: Result<sdable_core::authority::ChangeRecord, ErrorInput> =
                if let Some(existing) = existing {
                    Ok(existing)
                } else {
                    let (destination, formal) = resolve_target(
                        state,
                        project,
                        &review,
                        review.schema_binding.as_ref(),
                        &basis.workspace_head,
                    )?;
                    let source = registered_project_source(state, project)?;
                    let pin = state.git.execute_sync(|git| {
                        super::change_draft::retain_formal_pin(
                            git,
                            &source,
                            &state.resource_dir,
                            formal,
                        )
                    })?;
                    let material = basis.workspace_head.clone();
                    state
                        .change
                        .authority
                        .write_owned_continuation(project, permit, |authority| {
                            match authority
                                .creation_command_receipt(project, &key)
                                .map_err(ErrorInput::source)?
                            {
                                Some(record) => Ok(record),
                                None => command
                                    .create_target(
                                        authority,
                                        project,
                                        &sdable_core::authority::DraftGitObservation {
                                            ref_name: destination,
                                            commit: material,
                                        },
                                        pin.as_deref(),
                                    )
                                    .map_err(ErrorInput::source),
                            }
                        })
                };
            match created {
                Ok(change) => {
                    repository
                        .bind_project_plan_confirmation_target(&command.command_id, &change.id)
                        .map_err(ErrorInput::source)?;
                    command.change_id = Some(change.id.clone());
                    change.id
                }
                Err(error) => {
                    let mut primary =
                        sdable_core::error::ErrorScope::named("defineChangeFailed").capture(error);
                    let diagnostic =
                        crate::response::diagnostic("defineChangeFailed", primary.clone());
                    match state.change.authority.write_owned_continuation(
                        project,
                        permit,
                        |authority| {
                            authority.record_project_plan_creation_failure(
                                project,
                                command,
                                &diagnostic,
                                primary.code,
                                &primary.technical_detail,
                                control_plane::now_ms()?,
                            )
                        },
                    ) {
                        Ok(action) => {
                            let _ = app.emit("sdable-action-execution-progress", &action);
                        }
                        Err(handling) => primary.handling_failed(
                            sdable_core::error::ErrorScope::named("errorHandlingFailed")
                                .capture(handling),
                        ),
                    }
                    return Err(primary.into());
                }
            }
        }
    };
    state
        .change
        .authority
        .write_owned_continuation(project, permit, |authority| {
            authority.discard_provisional_definition_action(project, &action_id)
        })?;
    let _fence = super::definition_projection_fence::acquire_owned(
        &state.execution_registry,
        &state.sessions,
        project,
        &change,
        &owner_key(&command.command_id),
        permit,
    )?;
    if super::definition_materialization::definition_materialization_receipt_owned(
        state,
        project,
        &change,
        action_id.as_str(),
        locale,
        permit,
    )?
    .is_some()
    {
        if let Some(action) =
            state
                .change
                .authority
                .read_owned_continuation(project, permit, |authority| {
                    authority.action_execution(project, &action_id)
                })?
        {
            let _ = app.emit("sdable-action-execution-progress", &action);
        }
        return Ok(());
    }
    let mut action =
        state
            .change
            .authority
            .write_owned_continuation(project, permit, |authority| {
                authority.admit_project_plan_creation_action(
                    project,
                    command,
                    control_plane::now_ms()?,
                )
            })?;
    if review.is_legacy_standalone() {
        if action.status != sdable_core::action::ActionStatus::Completed {
            return Err("Unfinished historical definition".into());
        }
        let _ = app.emit("sdable-action-execution-progress", &action);
        emit_change_projection_invalidation(state, project);
        return Ok(());
    }
    if !matches!(
        action.status,
        sdable_core::action::ActionStatus::Active | sdable_core::action::ActionStatus::Completed
    ) {
        action = state.change.reactivate_owned_definition_execution(
            project,
            action_id.as_str(),
            permit,
        )?;
    }
    let _ = app.emit("sdable-action-execution-progress", &action);
    let mut action =
        state
            .change
            .authority
            .write_owned_continuation(project, permit, |authority| {
                authority.prepare_project_plan_action(
                    project,
                    &change,
                    command,
                    control_plane::now_ms()?,
                )
            })?;
    if sdable_core::action::definition_plan::requires_material_restart(&action) {
        action = state.change.reactivate_owned_definition_execution(
            project,
            action.id.as_str(),
            permit,
        )?;
    }
    let _ = app.emit("sdable-action-execution-progress", &action);
    super::definition_materialization::materialize_change_definition(
        app,
        project,
        &change,
        action.id.as_str(),
        locale,
        serde_json::to_value(&command.version.review).map_err(ErrorInput::source)?,
        predecessors,
        progress_owner,
        &database,
    )?;
    emit_change_projection_invalidation(state, project);
    Ok(())
}
