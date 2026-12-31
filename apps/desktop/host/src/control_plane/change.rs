use sdable_core::error::ErrorInput;
mod accept_finalization;
pub(crate) mod accept_observation;
pub(crate) mod cleanup;
mod commits;
mod definition_progress;
pub(crate) use definition_progress::DefinitionProgressOwner;
mod evidence_admission;
mod execution_receipts;
pub(crate) use evidence_admission::CaptureEvidenceAdmission;
mod materials;
mod project_files;
mod reads;
pub(crate) use reads::project_accept_actions;
mod registry;
mod workspace_observation;

use super::behavior::BehaviorController;
#[cfg(any(test, debug_assertions))]
pub(crate) use registry::assert_publish_has_no_authority_guard;
pub(crate) use registry::{ProjectAuthorityRegistry, ProjectWriter, order_state};
use sdable_core::{
    ProjectId,
    action::ActionStore,
    authority::{AuthorityStore, ChangeId, CommandId},
    authority_storage::AuthorityRepository,
    candidate::CandidateStore,
    candidate_gate::CandidateGateStore,
    evidence::EvidenceStore,
    session::SessionId,
};
use std::{collections::BTreeMap, path::PathBuf, sync::Mutex};

pub(crate) enum ActionReadScope {
    Execution(sdable_core::action::ActionExecutionId),
    Session(SessionId),
    Change(ChangeId),
}

impl ActionReadScope {
    pub(crate) fn read(
        &self,
        repo: &AuthorityRepository,
        project: &ProjectId,
    ) -> Result<ActionStore, ErrorInput> {
        let actions = match self {
            Self::Execution(id) => repo.action_receipts(project, id)?,
            Self::Session(id) => repo.actions_for_session(project, id)?,
            Self::Change(id) => repo.actions_for_change(project, id)?,
        };
        Ok(actions)
    }
}

pub struct ChangeController {
    pub(crate) authority: ProjectAuthorityRegistry,
    resources: materials::ProjectMaterials,
    workspace_access: super::resource_access::ResourceAccess<(ProjectId, ChangeId)>,
    pub(crate) behavior: BehaviorController,
}

impl ChangeController {
    pub(crate) fn new(behavior: BehaviorController) -> Self {
        Self {
            authority: ProjectAuthorityRegistry::default(),
            resources: materials::ProjectMaterials::default(),
            workspace_access: Default::default(),
            behavior,
        }
    }

    pub(crate) fn register_with_lifecycle(
        &self,
        project: ProjectId,
        repository: AuthorityRepository,
        resources: PathBuf,
        lifecycle: std::sync::Arc<super::project_handle::ProjectLifecycle>,
    ) -> Result<(), ErrorInput> {
        self.resources.register(&project, resources)?;
        if let Err(error) =
            self.authority
                .insert_with_lifecycle(project.clone(), repository, lifecycle)
        {
            self.resources.remove(&project)?;
            return Err(error);
        }
        Ok(())
    }

    pub(crate) fn remove(&self, project: &ProjectId) -> Result<(), ErrorInput> {
        self.resources.remove(project)?;
        self.authority.remove(project)?;
        Ok(())
    }

    pub(crate) fn update_authority<T>(
        &self,
        project: &ProjectId,
        change: &ChangeId,
        commands: &[CommandId],
        references: &[ChangeId],
        update: impl FnOnce(&mut AuthorityStore) -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        self.authority.write_owned(project, |repository| {
            repository.update_change(project, change, commands, references, update)
        })
    }
}
