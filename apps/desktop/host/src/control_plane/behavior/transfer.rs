use super::*;
use sdable_core::error::{ErrorInput, ErrorScope, ScopedError};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::fs;

const PRINCIPLE_RECOVERY_SCOPE: ErrorScope = ErrorScope::named("startupOperationFailed");

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum PrincipleTransferRecoveryScope {
    Project,
    Global,
}

#[derive(Debug, Clone)]
pub(crate) struct PrincipleTransferRecoveryFailure {
    pub(crate) project_id: ProjectId,
    pub(crate) scope: PrincipleTransferRecoveryScope,
    pub(crate) retry_key: String,
    pub(crate) error: ScopedError,
}

#[derive(Debug)]
struct TransferRecoveryFailure {
    scope: PrincipleTransferRecoveryScope,
    error: ErrorInput,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct PrincipleTransfer {
    pub(crate) schema_version: u32,
    pub(crate) project_id: ProjectId,
    pub(crate) before: PrincipleRecord,
    pub(crate) after: PrincipleRecord,
    pub(crate) applied: bool,
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct TransferPointer {
    pub(crate) schema_version: u32,
    pub(crate) project_id: ProjectId,
}
impl BehaviorController {
    fn pointer_path(&self) -> PathBuf {
        self.global_path.with_extension("transfer.json")
    }
    fn transfer_path(&self, project: &ProjectId) -> Result<PathBuf, ErrorInput> {
        self.transfer_paths
            .lock()
            .map_err(|_| "Principle path registry lock poisoned")?
            .get(project)
            .cloned()
            .ok_or_else(|| "Project Principles are not activated".into())
    }
    pub(crate) fn recover_transfers_for_activation_typed(
        &self,
        project: &ProjectId,
        lifecycle: &std::sync::Arc<crate::control_plane::project_handle::ProjectLifecycle>,
    ) -> Result<(), PrincipleTransferRecoveryFailure> {
        let _operation = self.operation.lock().map_err(|_| {
            PrincipleTransferRecoveryFailure::from_error(
                project,
                PrincipleTransferRecoveryScope::Project,
                "Principle operation lock poisoned".into(),
            )
        })?;
        self.recover_transfer_typed(project, Some(lifecycle))
            .map_err(|failure| {
                PrincipleTransferRecoveryFailure::from_error(project, failure.scope, failure.error)
            })
    }
    pub(super) fn ensure_project_settled(&self, project: &ProjectId) -> Result<(), ErrorInput> {
        if read_optional::<TransferPointer>(&self.pointer_path())?
            .is_some_and(|pointer| &pointer.project_id == project)
        {
            return Err("Project Principle transfer must finish before removal".into());
        }
        if let Some(path) = self
            .transfer_paths
            .lock()
            .map_err(|_| "Principle path registry lock poisoned")?
            .get(project)
        {
            if read_optional::<PrincipleTransfer>(path)?.is_some() {
                return Err("Project Principle transfer must finish before removal".into());
            }
        }
        Ok(())
    }
    pub(super) fn ensure_settled(&self) -> Result<(), ErrorInput> {
        if let Some(pointer) = read_optional::<TransferPointer>(&self.pointer_path())? {
            return Err(sdable_core::error::ErrorInput::message(format!(
                "Principle scope transfer for {} requires recovery",
                pointer.project_id.as_str()
            )));
        }
        for (project, path) in self
            .transfer_paths
            .lock()
            .map_err(|_| "Principle path registry lock poisoned")?
            .iter()
        {
            if read_optional::<PrincipleTransfer>(path)?.is_some() {
                return Err(sdable_core::error::ErrorInput::message(format!(
                    "Principle scope transfer for {} requires recovery",
                    project.as_str()
                )));
            }
        }
        Ok(())
    }
    pub(super) fn begin_transfer(
        &self,
        project: &ProjectId,
        before: PrincipleRecord,
        after: PrincipleRecord,
    ) -> Result<(), ErrorInput> {
        let receipt = PrincipleTransfer {
            schema_version: 1,
            project_id: project.clone(),
            before,
            after,
            applied: false,
        };
        validate(project, &receipt)?;
        write_json(&self.transfer_path(project)?, &receipt, true)?;
        write_json(
            &self.pointer_path(),
            &TransferPointer {
                schema_version: 1,
                project_id: project.clone(),
            },
            true,
        )?;
        self.apply_transfer(project, receipt, None)
    }
    #[cfg(test)]
    pub(super) fn recover_transfer(
        &self,
        project: &ProjectId,
        lifecycle: Option<&std::sync::Arc<crate::control_plane::project_handle::ProjectLifecycle>>,
    ) -> Result<(), ErrorInput> {
        self.recover_transfer_typed(project, lifecycle)
            .map_err(|failure| failure.error)
    }
    fn recover_transfer_typed(
        &self,
        project: &ProjectId,
        lifecycle: Option<&std::sync::Arc<crate::control_plane::project_handle::ProjectLifecycle>>,
    ) -> Result<(), TransferRecoveryFailure> {
        let pointer = read_optional::<TransferPointer>(&self.pointer_path()).map_err(|error| {
            TransferRecoveryFailure::new(PrincipleTransferRecoveryScope::Global, error)
        })?;
        if pointer
            .as_ref()
            .is_some_and(|value| value.schema_version != 1)
        {
            return Err(TransferRecoveryFailure::new(
                PrincipleTransferRecoveryScope::Global,
                "Unsupported Principle transfer pointer",
            ));
        }
        let transfer_path = self.transfer_path(project).map_err(|error| {
            TransferRecoveryFailure::new(PrincipleTransferRecoveryScope::Project, error)
        })?;
        let receipt = read_optional::<PrincipleTransfer>(&transfer_path).map_err(|error| {
            TransferRecoveryFailure::new(PrincipleTransferRecoveryScope::Project, error)
        })?;
        let Some(receipt) = receipt else {
            if pointer
                .as_ref()
                .is_some_and(|value| &value.project_id == project)
            {
                return Err(TransferRecoveryFailure::new(
                    PrincipleTransferRecoveryScope::Global,
                    "Principle transfer fence has no original receipt",
                ));
            }
            return Ok(());
        };
        validate(project, &receipt).map_err(|error| {
            TransferRecoveryFailure::new(transfer_scope(&receipt.after.scope), error)
        })?;
        if receipt.applied {
            if pointer
                .as_ref()
                .is_some_and(|value| &value.project_id == project)
            {
                remove_durable(&self.pointer_path()).map_err(|error| {
                    TransferRecoveryFailure::new(PrincipleTransferRecoveryScope::Global, error)
                })?;
            }
            remove_durable(&transfer_path).map_err(|error| {
                TransferRecoveryFailure::new(PrincipleTransferRecoveryScope::Project, error)
            })?;
            return Ok(());
        }
        if pointer
            .as_ref()
            .is_some_and(|value| &value.project_id != project)
        {
            return Err(TransferRecoveryFailure::new(
                PrincipleTransferRecoveryScope::Global,
                "Another Project owns the pending Principle transfer",
            ));
        }
        if pointer.is_none() {
            write_json(
                &self.pointer_path(),
                &TransferPointer {
                    schema_version: 1,
                    project_id: project.clone(),
                },
                true,
            )
            .map_err(|error| {
                TransferRecoveryFailure::new(PrincipleTransferRecoveryScope::Global, error)
            })?;
        }
        self.apply_transfer_typed(project, receipt, lifecycle)
    }
    fn apply_transfer(
        &self,
        project: &ProjectId,
        receipt: PrincipleTransfer,
        lifecycle: Option<&std::sync::Arc<crate::control_plane::project_handle::ProjectLifecycle>>,
    ) -> Result<(), ErrorInput> {
        self.apply_transfer_typed(project, receipt, lifecycle)
            .map_err(|failure| failure.error)
    }
    fn apply_transfer_typed(
        &self,
        project: &ProjectId,
        mut receipt: PrincipleTransfer,
        lifecycle: Option<&std::sync::Arc<crate::control_plane::project_handle::ProjectLifecycle>>,
    ) -> Result<(), TransferRecoveryFailure> {
        let source = self
            .recovery_partition(project, &receipt.before.scope, lifecycle)
            .map_err(|error| {
                TransferRecoveryFailure::new(transfer_scope(&receipt.before.scope), error)
            })?;
        let target = self
            .recovery_partition(project, &receipt.after.scope, lifecycle)
            .map_err(|error| {
                TransferRecoveryFailure::new(transfer_scope(&receipt.after.scope), error)
            })?;
        let old = source
            .records()
            .iter()
            .find(|record| record.key == receipt.before.key);
        let new = target
            .records()
            .iter()
            .find(|record| record.key == receipt.after.key);
        let old_conflict = old.is_some_and(|record| record != &receipt.before);
        let new_conflict = new.is_some_and(|record| record != &receipt.after);
        if old_conflict || new_conflict || (old.is_none() && new.is_none()) {
            let conflict_scope = if old_conflict {
                transfer_scope(&receipt.before.scope)
            } else {
                transfer_scope(&receipt.after.scope)
            };
            return Err(TransferRecoveryFailure::new(
                conflict_scope,
                "Principle scope transfer conflicts with a later edit; original intent is retained",
            ));
        }
        self.recovery_update_partition(project, &receipt.after.scope, lifecycle, |store| {
            (store.compare_exchange_record(None, Some(&receipt.after))).map_err(ErrorInput::message)
        })
        .map_err(|error| {
            TransferRecoveryFailure::new(transfer_scope(&receipt.after.scope), error)
        })?;
        self.recovery_update_partition(project, &receipt.before.scope, lifecycle, |store| {
            (store.compare_exchange_record(Some(&receipt.before), None))
                .map_err(ErrorInput::message)
        })
        .map_err(|error| {
            TransferRecoveryFailure::new(transfer_scope(&receipt.before.scope), error)
        })?;
        receipt.applied = true;
        let transfer_path = self.transfer_path(project).map_err(|error| {
            TransferRecoveryFailure::new(PrincipleTransferRecoveryScope::Project, error)
        })?;
        write_json(&transfer_path, &receipt, false).map_err(|error| {
            TransferRecoveryFailure::new(PrincipleTransferRecoveryScope::Project, error)
        })?;
        remove_durable(&self.pointer_path()).map_err(|error| {
            TransferRecoveryFailure::new(PrincipleTransferRecoveryScope::Global, error)
        })?;
        remove_durable(&transfer_path).map_err(|error| {
            TransferRecoveryFailure::new(PrincipleTransferRecoveryScope::Project, error)
        })
    }
}

impl TransferRecoveryFailure {
    fn new(scope: PrincipleTransferRecoveryScope, error: impl Into<ErrorInput>) -> Self {
        Self {
            scope,
            error: error.into(),
        }
    }
}

impl PrincipleTransferRecoveryFailure {
    pub(crate) fn project_level(project: &ProjectId, error: ErrorInput) -> Self {
        Self::from_error(project, PrincipleTransferRecoveryScope::Project, error)
    }

    fn from_error(
        project: &ProjectId,
        scope: PrincipleTransferRecoveryScope,
        error: ErrorInput,
    ) -> Self {
        Self {
            project_id: project.clone(),
            scope,
            retry_key: format!("principleTransfer:{}", project.as_str()),
            error: PRINCIPLE_RECOVERY_SCOPE.capture(error),
        }
    }
}

fn transfer_scope(scope: &PrincipleScope) -> PrincipleTransferRecoveryScope {
    match scope {
        PrincipleScope::Global => PrincipleTransferRecoveryScope::Global,
        PrincipleScope::Project { .. } => PrincipleTransferRecoveryScope::Project,
    }
}

pub(crate) fn validate(project: &ProjectId, receipt: &PrincipleTransfer) -> Result<(), ErrorInput> {
    if receipt.schema_version != 1
        || &receipt.project_id != project
        || receipt.before.key != receipt.after.key
        || receipt.before.revision.checked_add(1) != Some(receipt.after.revision)
    {
        return Err("Invalid Principle scope transfer identity or revision".into());
    }
    let local = PrincipleScope::Project {
        project_id: project.clone(),
    };
    if !((receipt.before.scope == PrincipleScope::Global && receipt.after.scope == local)
        || (receipt.before.scope == local && receipt.after.scope == PrincipleScope::Global))
    {
        return Err("Principle transfer must cross the selected Project and Global scope".into());
    }
    Ok(())
}
pub(crate) fn read_optional<T: DeserializeOwned>(path: &Path) -> Result<Option<T>, ErrorInput> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_file() && !metadata.file_type().is_symlink() => {
            serde_json::from_slice(&fs::read(path).map_err(ErrorInput::from)?)
                .map(Some)
                .map_err(ErrorInput::from)
        }
        Ok(_) => Err("Principle transfer path is not a regular file".into()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(ErrorInput::from(error)),
    }
}
pub(crate) fn write_json(
    path: &Path,
    value: &impl Serialize,
    create: bool,
) -> Result<(), ErrorInput> {
    use sdable_core::managed_storage::{PublicationMode, WriterLease, publish_bytes};
    if !create {
        require_file(path)?;
    }
    let bytes = serde_json::to_vec_pretty(value).map_err(ErrorInput::from)?;
    let lease = WriterLease::try_acquire(path).map_err(ErrorInput::from)?;
    publish_bytes(
        &lease,
        path,
        &bytes,
        if create {
            PublicationMode::CreateNew
        } else {
            PublicationMode::Replace
        },
    )
    .map_err(ErrorInput::from)
}
pub(crate) fn remove_durable(path: &Path) -> Result<(), ErrorInput> {
    require_file(path)?;
    fs::remove_file(path).map_err(ErrorInput::from)?;
    sync_parent(path)
}
fn sync_parent(path: &Path) -> Result<(), ErrorInput> {
    fs::File::open(path.parent().ok_or("Principle path has no parent")?)
        .and_then(|file| file.sync_all())
        .map_err(ErrorInput::from)
}

#[cfg(test)]
mod tests;
