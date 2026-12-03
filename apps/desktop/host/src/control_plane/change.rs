use sdable_core::error::ErrorInput;
mod accept_finalization;
pub(crate) mod accept_observation;
pub(crate) mod cleanup;
#[cfg(test)]
mod commit_tests;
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
#[cfg(test)]
mod ready_commit_tests;
mod registry;
mod workspace_observation;

use super::behavior::BehaviorController;
#[cfg(any(test, debug_assertions))]
pub(crate) use registry::assert_publish_has_no_authority_guard;
pub(crate) use registry::{ProjectAuthorityRegistry, ProjectWriter, order_state};
#[cfg(test)]
use sdable_core::work_storage::FixtureDomains;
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
    #[cfg(test)]
    pub(crate) fn fixture_selection(&self) -> sdable_core::work_storage::FixtureSelection {
        use sdable_core::work_storage::FixtureSelection;
        match self {
            Self::Execution(id) => FixtureSelection::Action(id.clone()),
            Self::Session(id) => FixtureSelection::Session(id.clone()),
            Self::Change(id) => FixtureSelection::Change(id.clone()),
        }
    }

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

    #[cfg(test)]
    pub(crate) fn register(
        &self,
        project: ProjectId,
        repository: AuthorityRepository,
        resources: PathBuf,
    ) -> Result<(), ErrorInput> {
        self.register_with_lifecycle(
            project,
            repository,
            resources,
            super::project_handle::ProjectLifecycle::active_for_test(),
        )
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

    #[cfg(test)]
    pub(crate) fn seed_change_domains_for_test<T>(
        &self,
        project: &ProjectId,
        change: &ChangeId,
        commands: &[CommandId],
        references: &[ChangeId],
        update: impl FnOnce(&mut AuthorityStore, &mut FixtureDomains) -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        self.authority.write_owned(project, |repository| {
            repository.seed_change_domains_for_test(project, change, commands, references, update)
        })
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
pub(crate) use tests::{make_controller, reopen_controller};
