use super::*;
use sdable_core::acceptance::{AcceptIntegrationBasis, AcceptPreparation};
use sdable_core::error::ErrorInput;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

mod requests;
pub(super) use requests::reconcile_request;
use sdable_core::acceptance::preparation_requests::{PreparationReceipt, PreparationRequest};

type PreparationScope = (ProjectId, sdable_core::authority::ChangeId);

#[derive(Default)]
pub(crate) struct AcceptPreparationOwner {
    busy: BTreeSet<PreparationScope>,
    active_requests: BTreeMap<PreparationScope, String>,
    pending_results: BTreeMap<String, PreparationReceipt>,
    prepared: BTreeMap<PreparationScope, PreparedAccept>,
    cleanup: BTreeMap<PreparationScope, PreparationCleanup>,
}
#[derive(Debug)]
struct PreparationOwnerPoisoned {
    cause: std::sync::PoisonError<String>,
}
impl std::fmt::Display for PreparationOwnerPoisoned {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Accept preparation owner lock poisoned: {}",
            self.cause.get_ref()
        )
    }
}
impl std::error::Error for PreparationOwnerPoisoned {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.cause)
    }
}
fn lock_owner(
    slot: &Mutex<AcceptPreparationOwner>,
) -> Result<std::sync::MutexGuard<'_, AcceptPreparationOwner>, ErrorInput> {
    slot.lock().map_err(|poison| {
        ErrorInput::source(PreparationOwnerPoisoned {
            cause: std::sync::PoisonError::new(poison.to_string()),
        })
    })
}
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub(super) struct PreparedAccept {
    pub id: String,
    pub revision: u64,
    pub acceptance_basis: String,
    pub material_fingerprint: String,
    pub integration: AcceptIntegrationBasis,
    pub cleanup: PreparationCleanup,
}
pub(super) fn definition_digest(
    change: &sdable_core::authority::ChangeRecord,
) -> Result<String, ErrorInput> {
    change.verify_legacy_scope()?;
    change.verify_references()?;
    let bytes = match &change.legacy_scope {
        Some(definition) => serde_json::to_vec(&(
            &change.frozen_definition,
            &change.definition_documents,
            definition,
        ))?,
        None => serde_json::to_vec(&(&change.frozen_definition, &change.definition_documents))?,
    };
    Ok(format!("definition:{:x}", Sha256::digest(bytes)))
}
fn scope(project: &ProjectId, change: &sdable_core::authority::ChangeId) -> PreparationScope {
    (project.clone(), change.clone())
}
pub(super) fn source_path(
    state: &RegistryState,
    project: &ProjectId,
) -> Result<PathBuf, ErrorInput> {
    state
        .registry
        .lock()?
        .projects()
        .iter()
        .find(|item| &item.id == project)
        .map(|item| item.source_path.clone())
        .ok_or_else(|| "project is not registered".into())
}
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub(super) struct PreparationCleanup {
    pub id: String,
    pub common: PathBuf,
    pub commit: Option<String>,
}
impl PreparationCleanup {
    pub(super) fn remove(
        &self,
        git: &crate::git::GitSession,
        source: &std::path::Path,
    ) -> Result<(), ErrorInput> {
        let commit = self.commit.as_deref().ok_or(
            "Accept preparation Git effect is unconfirmed; retaining the original cleanup obligation",
        )?;
        let basis = sdable_core::git_material::WorkspaceCleanupBasis {
            workspace_id: self.id.clone(),
            common_directory: self.common.clone(),
            commit: commit.into(),
        };
        git.remove_workspace_with_basis(source, &basis)
            .map_err(ErrorInput::source)
    }
}
fn progress_references(
    progress: Option<&sdable_core::acceptance::AcceptProgress>,
    id: &str,
) -> bool {
    progress.is_some_and(|progress| {
        !progress.done
            && (!progress.failed
                || progress.steps.iter().any(|step| {
                    matches!(
                        step.state,
                        sdable_core::acceptance::AcceptStepState::Pending
                            | sdable_core::acceptance::AcceptStepState::Active
                    )
                })
                || progress.external_effects_complete())
            && progress
                .presented_basis
                .as_ref()
                .and_then(|basis| basis.integration.as_ref())
                .is_some_and(|basis| basis.preparation_id == id)
    })
}
impl AcceptPreparationOwner {
    fn begin(&mut self, key: &PreparationScope) -> Result<(), ErrorInput> {
        if !self.busy.insert(key.clone()) {
            return Err("Accept preparation is in progress".into());
        }
        Ok(())
    }

    fn snapshot(&self, key: &PreparationScope) -> PreparationBasis {
        PreparationBasis {
            prepared: self.prepared.get(key).cloned(),
            cleanup: self
                .prepared
                .get(key)
                .map(|item| item.cleanup.clone())
                .or_else(|| self.cleanup.get(key).cloned()),
        }
    }
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct PreparationBasis {
    prepared: Option<PreparedAccept>,
    cleanup: Option<PreparationCleanup>,
}
impl PreparationBasis {
    fn remove(
        &self,
        slot: &Mutex<AcceptPreparationOwner>,
        git: &crate::git::GitSession,
        source: &std::path::Path,
        key: &PreparationScope,
        id: Option<&str>,
        progress: Option<&sdable_core::acceptance::AcceptProgress>,
    ) -> Result<(), ErrorInput> {
        let Some(cleanup) = self
            .cleanup
            .as_ref()
            .filter(|cleanup| id.is_none_or(|id| cleanup.id == id))
        else {
            return Ok(());
        };
        if progress_references(progress, &cleanup.id) {
            return if id.is_some() {
                Ok(())
            } else {
                Err("The original Accept still references this preparation".into())
            };
        }
        cleanup.remove(
            &git.with_business_scope(key.0.clone(), Some(key.1.clone())),
            source,
        )?;
        let mut owner = lock_owner(slot)?;
        owner.prepared.remove(key);
        owner.cleanup.remove(key);
        Ok(())
    }
    fn validate(
        &self,
        git: &crate::git::GitSession,
        source: &std::path::Path,
        workspace: &crate::git::VerifiedWorkspace,
        change: &sdable_core::authority::ChangeRecord,
        basis: &str,
        id: &str,
    ) -> Result<AcceptIntegrationBasis, ErrorInput> {
        let prepared = self
            .prepared
            .as_ref()
            .filter(|item| item.id == id)
            .ok_or("Accept preparation is unavailable; check again")?;
        if prepared.revision != change.revision
            || prepared.acceptance_basis != basis
            || prepared.integration.definition_digest != definition_digest(change)?
        {
            return Err("Accept preparation basis changed".into());
        }
        if git
            .material_fingerprint(&workspace.path)
            .map_err(ErrorInput::source)?
            != prepared.material_fingerprint
        {
            return Err(ErrorInput::source(
                crate::git::GitMaterialError::BasisChanged(
                    "Original Candidate material changed after Git check".into(),
                ),
            ));
        }
        super::acceptance_prepared_execution::verify_target(git, source, &prepared.integration)?;
        let commit = super::acceptance_prepared_execution::prepared_commit(
            git,
            source,
            &prepared.integration,
        )?;
        if prepared.cleanup.commit.as_deref() != Some(commit.as_str()) {
            return Err("Accept preparation commit differs from its original result".into());
        }
        Ok(prepared.integration.clone())
    }
}

struct PreparationUse<'a> {
    slot: &'a Mutex<AcceptPreparationOwner>,
    key: PreparationScope,
    basis: PreparationBasis,
    active: bool,
}
impl<'a> PreparationUse<'a> {
    fn claim(
        slot: &'a Mutex<AcceptPreparationOwner>,
        key: &PreparationScope,
    ) -> Result<Self, ErrorInput> {
        let mut owner = lock_owner(slot)?;
        owner.begin(key)?;
        let basis = owner.snapshot(key);
        Ok(Self {
            slot,
            key: key.clone(),
            basis,
            active: true,
        })
    }
    fn finish<T>(mut self, result: Result<T, ErrorInput>) -> Result<T, ErrorInput> {
        self.active = false;
        finish_preparation(self.slot, &self.key, result)
    }
}
impl Drop for PreparationUse<'_> {
    fn drop(&mut self) {
        if self.active {
            if let Err(error) = finish_preparation(self.slot, &self.key, Ok(())) {
                let mut diagnostic =
                    sdable_core::error::ErrorScope::named("errorHandlingFailed").capture(error);
                crate::runtime_log::host_diagnostics::record(&mut diagnostic);
            }
        }
    }
}
pub(super) fn reclaim_accepted(
    slot: &Mutex<AcceptPreparationOwner>,
    git: &crate::git::GitSession,
    source: &std::path::Path,
    progress: &sdable_core::acceptance::AcceptProgress,
    integration: &AcceptIntegrationBasis,
    original_commit: impl FnOnce() -> Result<String, ErrorInput>,
) -> Result<(), ErrorInput> {
    let key = scope(&progress.project_id, &progress.change_id);
    let claim = PreparationUse::claim(slot, &key)?;
    let result = (|| {
        let cached = claim
            .basis
            .cleanup
            .as_ref()
            .filter(|item| item.id == integration.preparation_id);
        if let Some(cleanup) = cached {
            cleanup.remove(git, source)?;
            let mut owner = lock_owner(slot)?;
            owner.prepared.remove(&key);
            owner.cleanup.remove(&key);
        } else {
            let original = integration.original_workspace_cleanup.as_ref()
                .ok_or("The original preparation repository is unknown; its cleanup record has been retained")?;
            PreparationCleanup {
                id: integration.preparation_id.clone(),
                common: original.common_directory.clone(),
                commit: Some(original_commit()?),
            }
            .remove(git, source)?;
        }
        Ok(())
    })();
    claim.finish(result)
}

fn discard_preparation(
    slot: &Mutex<AcceptPreparationOwner>,
    git: &crate::git::GitSession,
    source: &std::path::Path,
    key: &PreparationScope,
    id: &str,
    read_progress: impl FnOnce() -> Result<Option<sdable_core::acceptance::AcceptProgress>, ErrorInput>,
) -> Result<(), ErrorInput> {
    let claim = PreparationUse::claim(slot, key)?;
    let result = read_progress().and_then(|progress| {
        claim
            .basis
            .remove(slot, git, source, key, Some(id), progress.as_ref())
    });
    claim.finish(result)
}

#[tauri::command(root = "crate")]
pub async fn discard_accept_preparation(
    state: State<'_, RegistryState>,
    project_id: String,
    change_id: String,
    preparation_id: String,
) -> Result<(), crate::response::CommandError> {
    crate::command_error_scope!("discard_accept_preparation", async {
        let app = state.app_handle.clone();
        control_plane::blocking::run("Discard Accept preparation", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            let change = sdable_core::authority::ChangeId::from(change_id);
            let key = scope(&project, &change);
            let source = source_path(&state, &project)?;
            state.git.execute_sync(|git| {
                discard_preparation(
                    &state.accept_preparations,
                    git,
                    &source,
                    &key,
                    &preparation_id,
                    || {
                        super::acceptance_execution::read_authority(
                            &state.change,
                            &project,
                            |authority| authority.accept_progress(&change),
                        )
                    },
                )
            })
        })
        .await
    })
}
#[tauri::command(root = "crate")]
pub async fn prepare_accept(
    state: State<'_, RegistryState>,
    project_id: String,
    change_id: String,
    expected_revision: u64,
    expected_acceptance_basis: String,
) -> Result<AcceptPreparation, crate::response::CommandError> {
    prepare_accept_from(
        state,
        project_id,
        change_id,
        expected_revision,
        expected_acceptance_basis,
        None,
    )
    .await
}

pub(super) async fn prepare_accept_from(
    state: State<'_, RegistryState>,
    project_id: String,
    change_id: String,
    expected_revision: u64,
    expected_acceptance_basis: String,
    delegated: Option<sdable_core::orchestration::AdmittedOperation>,
) -> Result<AcceptPreparation, crate::response::CommandError> {
    crate::command_error_scope!("prepare_accept", async {
        let project = ProjectId::from(project_id);
        let change = sdable_core::authority::ChangeId::from(change_id);
        let key = scope(&project, &change);
        let cleanup_app = state.app_handle.clone();
        let tracked = delegated.is_some();
        let command = if let Some(op) = delegated {
            let validation_app = state.app_handle.clone();
            let validation_project = project.clone();
            let validation_change = change.clone();
            let command_id = op.link().id.clone();
            let validation_id = command_id.clone();
            let validation_basis = serde_json::json!({"revision":expected_revision,"acceptanceBasis":expected_acceptance_basis});
            crate::control_plane::blocking::run("Accept preparation validation", move || {
                use tauri::Manager;
                let state = validation_app.state::<RegistryState>();
                super::orchestration::validate_admitted(
                    &state,
                    &op,
                    &validation_project,
                    &validation_change,
                    &validation_id,
                    &validation_basis,
                    sdable_core::orchestration::OperationKind::PrepareAccept,
                )
            })
            .await?;
            command_id
        } else {
            format!("prepare:{}", uuid::Uuid::new_v4())
        };
        let request = tracked.then(|| PreparationRequest {
            command_id: command.clone(),
            project_id: project.clone(),
            change_id: change.clone(),
            revision: expected_revision,
            acceptance_basis: expected_acceptance_basis.clone(),
        });
        let original = {
            let mut owner = lock_owner(&state.accept_preparations)?;
            owner.begin(&key)?;
            owner.active_requests.insert(key.clone(), command.clone());
            owner.snapshot(&key)
        };
        super::acceptance_execution::run(
            &state,
            project.as_str().to_owned(),
            change.as_str().to_owned(),
            command,
            Some(Box::new(move || {
                use tauri::Manager;
                finish_preparation(
                    &cleanup_app.state::<RegistryState>().accept_preparations,
                    &key,
                    Ok(()),
                )
            })),
            move |app, git, executor| {
                use tauri::Manager;
                let state = app.state::<RegistryState>();
                if let Some(request) = &request {
                    state.change.authority.write_owned(&project, |authority| {
                        authority
                            .accept_preparation_requests()
                            .begin(request)
                            .map_err(ErrorInput::from)
                    })?;
                }
                let result = prepare_inner(
                    executor,
                    &git,
                    &state,
                    &project,
                    &change,
                    expected_revision,
                    &expected_acceptance_basis,
                    original,
                );
                match request {
                    Some(request) => requests::complete_request(&state, &request, result),
                    None => result,
                }
            },
        )
        .await
    })
}
fn finish_preparation<T>(
    slot: &Mutex<AcceptPreparationOwner>,
    key: &PreparationScope,
    result: Result<T, ErrorInput>,
) -> Result<T, ErrorInput> {
    let cleanup = lock_owner(slot).map(|mut owner| {
        owner.busy.remove(key);
        owner.active_requests.remove(key);
    });
    match (result, cleanup) {
        (result, Ok(())) => result,
        (Ok(_), Err(cleanup)) => Err(cleanup),
        (Err(primary), Err(cleanup)) => Err(ErrorInput::combined(
            "Accept preparation failed and owner cleanup also failed",
            vec![primary, cleanup],
        )),
    }
}
fn prepare_inner(
    executor: &dyn sdable_core::command_execution::CommandExecutor,
    git: &crate::git::GitSession,
    state: &RegistryState,
    project: &ProjectId,
    change_id: &sdable_core::authority::ChangeId,
    revision: u64,
    basis: &str,
    original: PreparationBasis,
) -> Result<AcceptPreparation, ErrorInput> {
    let runtime = super::acceptance_execution::load_runtime(state, project, change_id)?;
    let preflight = compute_accept_preflight_with_runtime(executor, git, state, &runtime)?;
    super::acceptance_preflight::report::require_observed(&preflight)?;
    if !preflight.eligible
        || runtime.change.revision != revision
        || preflight.acceptance_basis.as_deref() != Some(basis)
        || preflight.operation != sdable_core::acceptance::AcceptPreflightOperation::Accept
    {
        return Err("Accept preparation basis changed or is blocked".into());
    }
    let final_commit_message = preflight
        .final_commit_message
        .clone()
        .ok_or("Ready Candidate has no reviewed commit message; Rework is required")?;
    let changes = preflight
        .basis_changes
        .ok_or("Accept basis has not changed")?;
    let source = source_path(state, project)?;
    let workspace = verified_change_workspace(git, &source, &runtime.change)?;
    let parent = preflight
        .destination_observation
        .and_then(|item| item.head)
        .ok_or("Accept target has no committed head")?;
    let destination_ref = preflight
        .destination_ref
        .ok_or("Accept has no destination ref")?;
    let key = scope(project, change_id);
    let progress =
        super::acceptance_execution::read_authority(&state.change, project, |authority| {
            authority.accept_progress(change_id)
        })?;
    original.remove(
        &state.accept_preparations,
        git,
        &source,
        &key,
        None,
        progress.as_ref(),
    )?;
    let id = format!(
        "accept-{}-{}",
        std::process::id(),
        state
            .action_sequence
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    );
    let temporary_index = state.management_root.join(format!("{id}.index"));
    let node = if runtime.change.definition_documents.is_some() {
        selected_node_command(state)?
    } else {
        None
    };
    let context = super::acceptance_preparation_material::PreparationMaterialContext {
        executor,
        git,
        source: &source,
        workspace: &workspace,
        change: &runtime.change,
        resource_dir: &state.resource_dir,
        node: node.as_deref(),
        temporary_index: &temporary_index,
        id: &id,
        basis,
        final_commit_message: &final_commit_message,
        parent: &parent,
        destination_ref: &destination_ref,
        current_spec_paths: &changes.current_spec_paths,
    };
    let (result, prepared) = super::acceptance_preparation_material::prepare_material(
        &context,
        || {
            let latest = super::acceptance_execution::load_runtime(state, project, change_id)?;
            super::acceptance_preflight::with_read_context(executor, git, state, project, |read| {
                recheck_preparation(read, &latest, revision, basis, &parent)
            })
        },
        |cleanup| {
            let mut owner = lock_owner(&state.accept_preparations)?;
            if let Some(cleanup) = cleanup {
                owner.cleanup.insert(key.clone(), cleanup);
            } else {
                owner.cleanup.remove(&key);
            }
            Ok(())
        },
    )?;
    if let Some(prepared) = prepared {
        let mut owner = lock_owner(&state.accept_preparations)?;
        owner.prepared.insert(key.clone(), prepared);
        owner.cleanup.remove(&key);
    }
    Ok(result)
}

fn recheck_preparation(
    read: &super::acceptance_preflight::AcceptReadContext<'_>,
    runtime: &sdable_core::change_runtime::ChangeRuntime,
    revision: u64,
    basis: &str,
    parent: &str,
) -> Result<(), ErrorInput> {
    let latest = read.qualify(runtime)?;
    super::acceptance_preflight::report::require_observed(&latest)?;
    if let Some(head) = latest
        .destination_observation
        .as_ref()
        .and_then(|item| item.head.as_deref())
    {
        crate::git::GitMaterialError::check_material_basis(
            parent,
            head,
            "The target branch changed during the acceptance check",
        )
        .map_err(ErrorInput::source)?;
    }
    if !latest.eligible
        || latest.revision != revision
        || latest.acceptance_basis.as_deref() != Some(basis)
        || latest
            .destination_observation
            .as_ref()
            .and_then(|item| item.head.as_deref())
            != Some(parent)
    {
        return Err("Accept preparation became stale while checking".into());
    }
    Ok(())
}

pub(super) struct PreparedAdmission<'a> {
    _claim: PreparationUse<'a>,
    pub integration: AcceptIntegrationBasis,
    pub commit: String,
}
pub(super) fn for_accept<'a>(
    git: &crate::git::GitSession,
    state: &'a RegistryState,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeRecord,
    basis: &str,
    id: &str,
) -> Result<PreparedAdmission<'a>, ErrorInput> {
    let key = scope(project, &change.id);
    let claim = PreparationUse::claim(&state.accept_preparations, &key)?;
    let source = source_path(state, project)?;
    let workspace = verified_change_workspace(git, &source, change)?;
    let integration = claim
        .basis
        .validate(git, &source, &workspace, change, basis, id)?;
    let commit = claim
        .basis
        .prepared
        .as_ref()
        .and_then(|prepared| prepared.cleanup.commit.clone())
        .ok_or("Accept preparation has no original commit identity")?;
    Ok(PreparedAdmission {
        _claim: claim,
        integration,
        commit,
    })
}

#[cfg(test)]
mod tests;

#[cfg(test)]
pub(super) mod recheck_tests;

#[cfg(test)]
mod identity_tests;
