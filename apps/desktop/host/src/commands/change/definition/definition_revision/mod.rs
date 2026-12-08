use super::command_support::DocumentsWorkflow;
use super::*;
use sdable_core::authority::{ChangeId, CommandId};
use sdable_core::error::ErrorInput;
use sha2::{Digest, Sha256};
pub(crate) mod decision;
#[path = "../definition_projection_target/mod.rs"]
pub(crate) mod definition_projection_target;
mod eligibility;
mod interaction;
pub(crate) mod progress;
mod tools;
pub(super) use interaction::{
    plan_data_for, process_interaction, proposal_content, withdraw_proposal,
};
#[cfg(feature = "definition-command-test-support")]
pub(crate) use tools::with_plan_publication_checkpoint;
pub(super) use tools::{append_tool, attach_notices};

fn current(
    state: &RegistryState,
    project: &ProjectId,
    change: &ChangeId,
) -> Result<ChangeRecord, ErrorInput> {
    state.change.authority.read_owned(project, |authority| {
        authority.change(project, change).map_err(ErrorInput::from)
    })
}

pub(super) fn enrich_pending_revision(
    state: &RegistryState,
    project: &ProjectId,
    change: &mut ChangeRecord,
) -> Result<(), ErrorInput> {
    let database = super::definition_instructions::project_database_path(state, project)?;
    let plans = sdable_core::session::DefinitionPlanRepository::open(&database, project)
        .map_err(ErrorInput::source)?;
    enrich_pending_revision_with(&plans, change)
}

pub(super) fn enrich_pending_revision_with(
    plans: &sdable_core::session::DefinitionPlanRepository,
    change: &mut ChangeRecord,
) -> Result<(), ErrorInput> {
    if change
        .definition_revision
        .as_ref()
        .is_some_and(|pending| pending.approved)
    {
        return Ok(());
    }
    let Some(version) = plans
        .has_undecided_revision_plan(&change.id)
        .map_err(ErrorInput::source)?
    else {
        return Ok(());
    };
    let base_frozen_revision = version
        .content
        .proposal
        .preparation
        .as_ref()
        .and_then(|preparation| preparation.revision_basis.as_ref())
        .and_then(|basis| basis.frozen_revision);
    change.definition_revision = Some(
        sdable_core::authority::definition_revision::DefinitionRevision {
            revision: u64::try_from(version.sequence).map_err(ErrorInput::from)?,
            base_frozen_revision,
            proposal: Some(version.content.proposal),
            plan_id: Some(version.plan_id),
            version_id: Some(version.version_id),
            approved: false,
        },
    );
    Ok(())
}

#[tauri::command(async, root = "crate")]
pub async fn revise_running_definition(
    worker_app: tauri::AppHandle,
    project_id: String,
    change_id: String,
    operation: String,
    expected_revision: u64,
    description: Option<String>,
    command_id: String,
    output_locale: sdable_core::session_context::OutputLocale,
) -> crate::response::AppResponse {
    let result = crate::control_plane::blocking::run("revise_running_definition", move || {
        let state = worker_app.state::<RegistryState>();
        let project = ProjectId::from(project_id);
        let change = ChangeId::from(change_id);
        let command = CommandId::from(command_id);
        let result: Result<_, ErrorInput> = (|| {
            ensure_registered_project(&state, &project)?;
            let mut record = match operation.as_str() {
                "edit" => state.change.update_authority(
                    &project,
                    &change,
                    &[command.clone()],
                    &[],
                    |store| {
                        (store.save_definition_description(
                            &project,
                            &change,
                            expected_revision,
                            description.ok_or("Description is required")?,
                            command.clone(),
                        ))
                        .map_err(ErrorInput::from)
                    },
                ),
                "approve" => {
                    let saved = current(&state, &project, &change)?;
                    if !saved.definition_revision.as_ref().is_some_and(|pending| {
                        pending.approved && pending.revision == expected_revision
                    }) {
                        return Err(
                            "Recovery requires an already approved Definition revision".into()
                        );
                    }
                    consume_workspace_revisions(&state, &project, &change, true, None)?;
                    current(&state, &project, &change)
                }
                _ => Err("Unknown Definition revision operation".into()),
            }?;
            enrich_pending_revision(&state, &project, &mut record)?;
            Ok(record)
        })();
        emit_change_projection_invalidation(&state, &project);
        state.publish_change_summaries(&project, std::slice::from_ref(&change));
        if result.is_ok() {
            crate::control_plane::session_realtime::publish_change_definition_material(
                &state,
                &project,
                &change,
                crate::control_plane::session_realtime::DefinitionMaterialCause::RevisionProjection,
                None,
            );
        }
        result
    })
    .await;
    crate::response::AppResponse::from_scoped_result(
        sdable_core::error::ErrorScope::named("revise_running_definition"),
        output_locale,
        result,
    )
}

fn retain_approved_definition(
    state: &RegistryState,
    change: &ChangeRecord,
) -> Result<(), ErrorInput> {
    let mut registry = state
        .execution_registry
        .lock()
        .map_err(|_| "execution registry lock poisoned")?;
    let key = (change.project_id.clone(), change.id.clone());
    if change
        .definition_revision
        .as_ref()
        .is_some_and(|revision| revision.approved)
    {
        registry.approved_definitions.insert(key);
    } else {
        registry.approved_definitions.remove(&key);
    }
    Ok(())
}

fn report_display_failure(state: &RegistryState, error: ErrorInput) {
    crate::control_plane::task_supervisor::report(
        &state.app_handle,
        sdable_core::error::ErrorScope::named("errorHandlingFailed").capture(error),
    );
}

pub(in crate::commands) fn consume_workspace_revisions(
    state: &RegistryState,
    project: &ProjectId,
    change: &ChangeId,
    legacy_retry: bool,
    startup: Option<&super::command_support::ProjectExecutionStartGuard>,
) -> Result<bool, ErrorInput> {
    consume_projections(state, project, change, legacy_retry, startup, None, None)
}

fn consume_projections(
    state: &RegistryState,
    project: &ProjectId,
    change: &ChangeId,
    legacy_retry: bool,
    startup: Option<&super::command_support::ProjectExecutionStartGuard>,
    exact: Option<u64>,
    exact_plan: Option<(&str, &str)>,
) -> Result<bool, ErrorInput> {
    let has_pending = state.change.authority.read_owned(project, |repository| {
        if legacy_retry {
            Ok(repository
                .change(project, change)?
                .definition_revision
                .is_some_and(|pending| {
                    pending.approved && exact.is_none_or(|rev| rev == pending.revision)
                }))
        } else {
            Ok(!repository
                .definition_workspace_revisions(project, change)?
                .is_empty())
        }
    })?;
    if !has_pending {
        return Ok(true);
    }
    let Some(_fence) = (if legacy_retry || exact.is_some() {
        super::definition_projection_fence::acquire(
            &state.execution_registry,
            &state.sessions,
            project,
            change,
        )
        .map(Some)
    } else {
        super::definition_projection_fence::try_acquire(
            &state.execution_registry,
            &state.sessions,
            project,
            change,
            startup,
        )
    })?
    else {
        return Ok(false);
    };
    let (record, revisions) = state.change.authority.read_owned(project, |repository| {
        repository.with_read_snapshot(|repository| {
            let record = repository.change(project, change)?;
            let revisions = if legacy_retry {
                record
                    .definition_revision
                    .clone()
                    .into_iter()
                    .filter(|pending| pending.approved)
                    .collect()
            } else {
                repository.definition_workspace_revisions(project, change)?
            };
            let revisions = match exact {
                Some(revision)
                    if revisions.iter().any(|pending| {
                        pending.revision == revision
                            && pending.plan_id.as_deref() == exact_plan.map(|(plan, _)| plan)
                            && pending.version_id.as_deref()
                                == exact_plan.map(|(_, version)| version)
                    }) =>
                {
                    let same = |pending: &sdable_core::authority::definition_revision::DefinitionRevision| {
                        pending.revision == revision
                            && pending.plan_id.as_deref() == exact_plan.map(|(plan, _)| plan)
                            && pending.version_id.as_deref()
                                == exact_plan.map(|(_, version)| version)
                    };
                    if revisions.first().is_some_and(|pending| !same(pending)) {
                        return Err(
                            "An earlier confirmed Definition must finish projection first".into(),
                        );
                    }
                    revisions.into_iter().filter(same).take(1).collect()
                }
                Some(_) => Vec::new(),
                None => revisions,
            };
            Ok((record, revisions))
        })
    })?;
    if revisions.is_empty() {
        return Ok(true);
    }
    let source = workspace_resolution::registered_project_source(state, project)?;
    let workspace = state.git.execute_sync(|git| {
        workspace_resolution::verified_definition_projection_workspace(git, &source, &record)
    })?;
    let name = record
        .open_spec_change_name
        .as_deref()
        .ok_or("Change has no OpenSpec identity")?;
    let change_root = workspace.path.join("openspec/changes").join(name);
    let creation_pin = state.git.execute_sync(|git| {
        super::context_governance::creation_pin(git, &source, &state.change, project, Some(change))
    })?;
    let node = selected_node_command(state)?;
    let executor = crate::control_plane::process::command_executor();
    let observed_binding = revisions.iter().any(|revision| {
        revision
            .proposal
            .as_ref()
            .and_then(|proposal| proposal.source_document_files.as_ref())
            .is_some_and(|files| files.contains_key(sdable_core::openspec::CHANGE_GOVERNANCE_FILE))
    });
    let schema = if creation_pin.is_some()
        || observed_binding
        || super::context_governance::binding_present(&change_root)?
    {
        let resolution = sdable_core::openspec::verify_change_governance(
            executor.as_ref(),
            &workspace.path,
            &state.resource_dir,
            node.as_deref(),
            name,
        )
        .map_err(ErrorInput::source)?;
        if let Some(pin) = creation_pin {
            sdable_core::openspec::verify_draft_pin(&resolution, &pin)
                .map_err(ErrorInput::source)?;
        }
        Some(resolution)
    } else {
        None
    };
    for revision in &revisions {
        let proposal = revision
            .proposal
            .as_ref()
            .ok_or("Approved Definition proposal is missing")?;
        let outputs = match schema.as_ref().map(|schema| schema.workflow().materials()) {
            Some(sdable_core::openspec::PlanMaterialContract::External(artifacts)) => {
                Some(definition_projection_target::external_outputs(
                    executor.as_ref(),
                    &workspace.path,
                    &state.resource_dir,
                    node.as_deref(),
                    &change_root,
                    artifacts,
                )?)
            }
            _ => None,
        };
        state.git.execute_sync(|git| {
            definition_documents::project_scoped_documents(
                git,
                &workspace.path,
                &record,
                proposal,
                outputs.as_deref(),
            )
        })?;
        super::context_governance::change_uses_local_context(&workspace.path, &change_root)?;
        state.change.authority.write_owned(project, |repository| {
            repository.finish_definition_workspace_revision(
                project,
                change,
                revision.revision,
                revision
                    .plan_id
                    .as_deref()
                    .zip(revision.version_id.as_deref()),
            )
        })?;
        emit_change_projection_invalidation(state, project);
    }
    if legacy_retry {
        retain_approved_definition(state, &current(state, project, change)?)?;
    }
    Ok(true)
}
