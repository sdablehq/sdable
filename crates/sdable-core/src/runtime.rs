pub use crate::runtime_types::*;
use crate::{
    ProjectId,
    authority::{AttemptId, ChangeId},
    runtime_instance::RuntimePresentationKind,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};
mod captures;
mod catalog;
#[path = "runtime_defaults.rs"]
mod defaults;
mod instances;
pub use instances::ServiceRuntimeRef;
mod preview_configuration;
#[path = "runtime_service_definition.rs"]
mod service_definition;
#[cfg(test)]
mod startup_tests;
#[path = "workspace_preparation.rs"]
mod workspace_preparation;
pub use workspace_preparation::*;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeStore {
    #[serde(default)]
    services_by_project: BTreeMap<ProjectId, BTreeMap<ServiceId, ProjectServiceDefinition>>,
    #[serde(default)]
    selections_by_change: BTreeMap<ChangeId, ChangeRuntimeSelection>,
    #[serde(default)]
    runtime_basis_by_attempt: BTreeMap<AttemptId, AttemptRuntimeBasis>,
    #[serde(default)]
    bindings: BTreeMap<String, AttemptServiceBinding>,
    captures: BTreeMap<String, RegisteredPreviewCapture>,
    #[serde(default)]
    startup_test_runs: BTreeMap<ProjectId, ProjectStartupTestRun>,
    #[serde(default)]
    setup_qualifications: BTreeMap<String, ProjectSetupQualification>,
    #[serde(default)]
    workspace_commands: BTreeMap<ProjectId, String>,
    #[serde(default)]
    default_service_ids_by_project: BTreeMap<ProjectId, Vec<ServiceId>>,
    #[serde(default)]
    workspace_preparations: BTreeMap<AttemptId, WorkspacePreparation>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    workspace_preparation_history: Vec<WorkspacePreparation>,
}
fn service_scope_key(project_id: &ProjectId, service_id: &ServiceId) -> String {
    format!("{}::{}", project_id.as_str(), service_id.as_str())
}
fn binding_key(attempt_id: &AttemptId, service_id: &ServiceId) -> String {
    format!("{}::{}", attempt_id.as_str(), service_id.as_str())
}
impl Default for RuntimeStore {
    fn default() -> Self {
        Self {
            services_by_project: BTreeMap::new(),
            selections_by_change: BTreeMap::new(),
            runtime_basis_by_attempt: BTreeMap::new(),
            bindings: BTreeMap::new(),
            captures: BTreeMap::new(),
            startup_test_runs: BTreeMap::new(),
            setup_qualifications: BTreeMap::new(),
            workspace_commands: BTreeMap::new(),
            default_service_ids_by_project: BTreeMap::new(),
            workspace_preparations: BTreeMap::new(),
            workspace_preparation_history: Vec::new(),
        }
    }
}
impl RuntimeStore {
    pub fn storage_identity(
        project: &ProjectId,
    ) -> crate::configuration_storage::ConfigurationIdentity {
        crate::configuration_storage::ConfigurationIdentity::project(
            "project.runtime",
            project.as_str(),
        )
    }

    pub fn validate_storage(&self, project: &ProjectId) -> Result<(), String> {
        if self.project_ids().iter().any(|id| id != project) {
            return Err("Runtime store contains another Project".into());
        }
        if self
            .bindings
            .iter()
            .any(|(key, value)| *key != binding_key(&value.attempt_id, &value.service_id))
            || self
                .setup_qualifications
                .iter()
                .any(|(key, value)| *key != service_scope_key(&value.project_id, &value.service_id))
        {
            return Err("Runtime keys do not match their records".into());
        }
        self.validate_capture_registry(project)?;
        for run in self.startup_test_runs.values() {
            if let Some(basis) = &run.workspace_cleanup {
                basis.validate()?;
                if basis.workspace_id != run.id {
                    return Err("Startup cleanup differs from the original test Workspace".into());
                }
            }
        }
        Ok(())
    }

    pub fn selection(&self, change_id: &ChangeId) -> Option<ChangeRuntimeSelection> {
        self.selections_by_change.get(change_id).cloned()
    }
    pub fn set_selection(
        &mut self,
        selection: ChangeRuntimeSelection,
    ) -> Result<ChangeRuntimeSelection, RuntimeStoreError> {
        let catalog = self
            .services_by_project
            .get(&selection.project_id)
            .cloned()
            .unwrap_or_default();
        if selection.inherit_project_defaults && !selection.selected_service_ids.is_empty() {
            return Err(RuntimeStoreError::rejected(
                "inherited selection cannot contain explicit targets".into(),
            ));
        }
        let mut seen = BTreeSet::new();
        for service_id in &selection.selected_service_ids {
            if !catalog.contains_key(service_id) {
                return Err(RuntimeStoreError::rejected(format!(
                    "selected service is not configured: {service_id}"
                )));
            }
            if !seen.insert(service_id) {
                return Err(RuntimeStoreError::rejected(format!(
                    "duplicate selected service: {service_id}"
                )));
            }
        }
        resolve_service_ids(&catalog, &selection.selected_service_ids)
            .map_err(RuntimeStoreError::rejected_input)?;
        self.selections_by_change
            .insert(selection.change_id.clone(), selection.clone());
        Ok(selection)
    }
    pub fn resolve_selection(
        &self,
        selection: &ChangeRuntimeSelection,
    ) -> Result<Vec<ProjectServiceDefinition>, RuntimeStoreError> {
        let catalog = self
            .services_by_project
            .get(&selection.project_id)
            .cloned()
            .unwrap_or_default();
        resolve_service_ids(&catalog, &selection.selected_service_ids).map(|ids| {
            ids.into_iter()
                .map(|id| catalog.get(&id).expect("resolved service exists").clone())
                .collect()
        })
    }
    pub fn create_runtime_basis(
        &mut self,
        project_id: &ProjectId,
        change_id: &ChangeId,
        attempt_id: AttemptId,
        node_runtime_basis: Option<String>,
        created_at_ms: u64,
    ) -> Result<AttemptRuntimeBasis, RuntimeStoreError> {
        self.create_runtime_basis_with(
            project_id,
            change_id,
            attempt_id,
            node_runtime_basis,
            created_at_ms,
            Ok,
        )
    }

    pub fn create_runtime_basis_with<E: From<RuntimeStoreError>>(
        &mut self,
        project_id: &ProjectId,
        change_id: &ChangeId,
        attempt_id: AttemptId,
        node_runtime_basis: Option<String>,
        created_at_ms: u64,
        resolve: impl FnOnce(Vec<ProjectServiceDefinition>) -> Result<Vec<ProjectServiceDefinition>, E>,
    ) -> Result<AttemptRuntimeBasis, E> {
        let previous = self.runtime_basis(&attempt_id);
        let selection = if let Some(basis) = previous.as_ref() {
            if &basis.project_id != project_id || &basis.change_id != change_id {
                return Err(RuntimeStoreError::InvalidService(
                    "Attempt runtime basis belongs to another scope".into(),
                )
                .into());
            }
            if basis.effective_services.is_empty() {
                return Ok(basis.clone());
            }
            if node_runtime_basis.as_deref().is_none_or(str::is_empty) {
                return Err(RuntimeStoreError::InvalidService(
                    "Nonempty Service runtime requires a real Node basis".into(),
                )
                .into());
            }
            if !self.runtime_services_stopped(basis) {
                if basis.node_runtime_basis != node_runtime_basis {
                    return Err(RuntimeStoreError::InvalidService(
                        "Node runtime changed while the Preview is not stopped".into(),
                    )
                    .into());
                }
                return Ok(basis.clone());
            }
            Self::frozen_runtime_selection(basis)
        } else {
            self.effective_selection(project_id, change_id, node_runtime_basis.as_deref())?
        };
        if &selection.project_id != project_id {
            return Err(RuntimeStoreError::InvalidService(
                "Change service selection belongs to another Project".into(),
            )
            .into());
        }
        let services = resolve(self.resolve_selection(&selection)?)?;
        let node_runtime_basis = if services.is_empty() {
            None
        } else {
            match node_runtime_basis {
                Some(node) if !node.is_empty() => Some(node),
                _ => {
                    return Err(RuntimeStoreError::InvalidService(
                        "Nonempty Service runtime requires a real Node basis".into(),
                    )
                    .into());
                }
            }
        };
        if let Some(basis) = previous {
            if basis.node_runtime_basis == node_runtime_basis
                && preview_configuration::same_services(&basis.effective_services, &services)
            {
                return Ok(basis);
            }
        }
        let revision = self
            .runtime_basis_by_attempt
            .get(&attempt_id)
            .map_or(1, |basis| basis.runtime_revision + 1);
        let basis = AttemptRuntimeBasis::create(
            &selection,
            attempt_id.clone(),
            revision,
            services,
            node_runtime_basis,
            created_at_ms,
        )?;
        self.runtime_basis_by_attempt
            .insert(attempt_id, basis.clone());
        Ok(basis)
    }
    pub fn runtime_basis(&self, attempt_id: &AttemptId) -> Option<AttemptRuntimeBasis> {
        self.runtime_basis_by_attempt.get(attempt_id).cloned()
    }
    pub fn put_binding(&mut self, binding: AttemptServiceBinding) {
        self.bindings.insert(
            binding_key(&binding.attempt_id, &binding.service_id),
            binding,
        );
    }
    pub fn binding(
        &self,
        attempt_id: &AttemptId,
        service_id: &ServiceId,
    ) -> Option<AttemptServiceBinding> {
        self.bindings
            .get(&binding_key(attempt_id, service_id))
            .cloned()
    }
    pub fn bindings_for_attempt(&self, attempt_id: &AttemptId) -> Vec<AttemptServiceBinding> {
        self.bindings
            .values()
            .filter(|binding| &binding.attempt_id == attempt_id)
            .cloned()
            .collect()
    }
    pub fn bindings(&self) -> Vec<AttemptServiceBinding> {
        self.bindings.values().cloned().collect()
    }
    pub fn bindings_for_project(&self, project_id: &ProjectId) -> Vec<AttemptServiceBinding> {
        self.bindings
            .values()
            .filter(|binding| &binding.project_id == project_id)
            .cloned()
            .collect()
    }
    pub fn remove_bindings_for_attempt(
        &mut self,
        attempt_id: &AttemptId,
    ) -> Vec<AttemptServiceBinding> {
        let keys = self
            .bindings
            .iter()
            .filter(|(_, binding)| &binding.attempt_id == attempt_id)
            .map(|(key, _)| key.clone())
            .collect::<Vec<_>>();
        keys.into_iter()
            .filter_map(|key| self.bindings.remove(&key))
            .collect()
    }
    pub fn put_setup_qualification(&mut self, qualification: ProjectSetupQualification) {
        self.setup_qualifications.insert(
            service_scope_key(&qualification.project_id, &qualification.service_id),
            qualification,
        );
    }

    pub fn startup_services(
        &self,
        project: &ProjectId,
    ) -> Result<Vec<ProjectServiceDefinition>, RuntimeStoreError> {
        self.resolve_selection(&ChangeRuntimeSelection {
            project_id: project.clone(),
            change_id: ChangeId::from("startup-test".to_string()),
            selected_service_ids: self.default_service_ids(project),
            inherit_project_defaults: true,
            revision: 1,
            updated_at_ms: 0,
        })
    }

    pub fn put_startup_test_run(&mut self, run: ProjectStartupTestRun) {
        self.startup_test_runs.insert(run.project_id.clone(), run);
    }

    pub fn startup_test_run(&self, project: &ProjectId) -> Option<ProjectStartupTestRun> {
        self.startup_test_runs.get(project).cloned()
    }

    pub fn clear_startup_qualifications(&mut self, project: &ProjectId) {
        self.setup_qualifications
            .retain(|_, q| &q.project_id != project);
    }

    pub fn startup_test_configuration_matches(
        &self,
        run: &ProjectStartupTestRun,
        node: &str,
    ) -> bool {
        if self.default_service_ids(&run.project_id) != run.selected_service_ids
            || self.workspace_command(&run.project_id) != run.workspace_command
            || node != run.node_runtime_basis
        {
            return false;
        }
        self.startup_services(&run.project_id)
            .is_ok_and(|services| {
                services.len() == run.nodes.len()
                    && services.iter().zip(&run.nodes).all(|(service, tested)| {
                        service
                            .qualification_digest()
                            .ok()
                            .zip(tested.service.qualification_digest().ok())
                            .is_some_and(|(current, tested)| current == tested)
                    })
            })
    }
    pub fn setup_qualification(
        &self,
        project_id: &ProjectId,
        service_id: &ServiceId,
    ) -> Option<ProjectSetupQualification> {
        if let Some(run) = self.startup_test_runs.get(project_id) {
            if run.status != SetupTestStatus::Passed
                || !run.cleanup_complete
                || !self.startup_test_configuration_matches(run, &run.node_runtime_basis)
            {
                return None;
            }
        }
        self.setup_qualifications
            .get(&service_scope_key(project_id, service_id))
            .cloned()
    }
    pub fn project_ids(&self) -> BTreeSet<ProjectId> {
        self.services_by_project
            .keys()
            .cloned()
            .chain(
                self.bindings
                    .values()
                    .map(|binding| binding.project_id.clone()),
            )
            .chain(
                self.selections_by_change
                    .values()
                    .map(|v| v.project_id.clone()),
            )
            .chain(
                self.runtime_basis_by_attempt
                    .values()
                    .map(|v| v.project_id.clone()),
            )
            .chain(self.captures.values().map(|v| v.project_id.clone()))
            .chain(self.startup_test_runs.keys().cloned())
            .chain(
                self.startup_test_runs
                    .values()
                    .map(|v| v.project_id.clone()),
            )
            .chain(
                self.setup_qualifications
                    .values()
                    .map(|v| v.project_id.clone()),
            )
            .chain(self.workspace_commands.keys().cloned())
            .chain(self.default_service_ids_by_project.keys().cloned())
            .chain(
                self.workspace_preparations
                    .values()
                    .chain(self.workspace_preparation_history.iter())
                    .map(|v| v.project_id.clone()),
            )
            .collect()
    }
    pub fn project_snapshot(&self, project: &ProjectId) -> Self {
        let mut result = self.clone();
        result.services_by_project.retain(|p, _| p == project);
        result
            .selections_by_change
            .retain(|_, v| &v.project_id == project);
        result
            .runtime_basis_by_attempt
            .retain(|_, v| &v.project_id == project);
        result.bindings.retain(|_, v| &v.project_id == project);
        result.captures.retain(|_, v| &v.project_id == project);
        result
            .startup_test_runs
            .retain(|p, v| p == project && &v.project_id == project);
        result
            .setup_qualifications
            .retain(|_, v| &v.project_id == project);
        result.workspace_commands.retain(|p, _| p == project);
        result
            .default_service_ids_by_project
            .retain(|p, _| p == project);
        result
            .workspace_preparations
            .retain(|_, v| &v.project_id == project);
        result
            .workspace_preparation_history
            .retain(|v| &v.project_id == project);
        result
    }
    pub fn reconcile_interrupted_operations(&mut self) -> usize {
        let mut interrupted = self.reconcile_workspace_preparations();
        for binding in self.bindings.values_mut() {
            if matches!(
                binding.state,
                ServiceRuntimeState::Starting | ServiceRuntimeState::Stopping
            ) {
                binding.state = ServiceRuntimeState::Failed;
                binding.endpoint = None;
                binding.last_error = Some(
                    "Service ActionExecution was interrupted by a Host restart; retry is required"
                        .into(),
                );
                if let Some(preview) = binding.preview.as_mut() {
                    preview.state = AttemptPreviewStatus::Failed;
                    preview.error = binding.last_error.clone();
                }
                interrupted += 1;
            }
        }
        interrupted
    }
}

fn validate_service_catalog(
    catalog: &BTreeMap<ServiceId, ProjectServiceDefinition>,
) -> Result<(), RuntimeStoreError> {
    for service in catalog.values() {
        service.validate()?;
        for dependency in &service.depends_on_service_ids {
            if !catalog.contains_key(dependency) {
                return Err(RuntimeStoreError::InvalidService(format!(
                    "service {} depends on missing service {dependency}",
                    service.id
                )));
            }
        }
    }
    let all = catalog.keys().cloned().collect::<Vec<_>>();
    resolve_service_ids(catalog, &all).map(|_| ())
}
fn resolve_service_ids(
    catalog: &BTreeMap<ServiceId, ProjectServiceDefinition>,
    selected: &[ServiceId],
) -> Result<Vec<ServiceId>, RuntimeStoreError> {
    fn visit(
        id: &ServiceId,
        catalog: &BTreeMap<ServiceId, ProjectServiceDefinition>,
        visiting: &mut BTreeSet<ServiceId>,
        visited: &mut BTreeSet<ServiceId>,
        ordered: &mut Vec<ServiceId>,
    ) -> Result<(), RuntimeStoreError> {
        if visited.contains(id) {
            return Ok(());
        }
        if !visiting.insert(id.clone()) {
            return Err(RuntimeStoreError::InvalidService(format!(
                "service dependency cycle includes {id}"
            )));
        }
        let service = catalog.get(id).ok_or_else(|| {
            RuntimeStoreError::InvalidService(format!("service is not configured: {id}"))
        })?;
        for dependency in &service.depends_on_service_ids {
            visit(dependency, catalog, visiting, visited, ordered)?;
        }
        visiting.remove(id);
        visited.insert(id.clone());
        ordered.push(id.clone());
        Ok(())
    }
    let mut visiting = BTreeSet::new();
    let mut visited = BTreeSet::new();
    let mut ordered = Vec::new();
    for id in selected {
        visit(id, catalog, &mut visiting, &mut visited, &mut ordered)?;
    }
    Ok(ordered)
}

pub fn setup_material_basis(
    workspace: &Path,
    service: &ProjectServiceDefinition,
) -> Result<String, RuntimeStoreError> {
    service.validate()?;
    let mut digest = Sha256::new();
    digest.update(b"sdable-service-setup-basis-v1\0");
    digest.update(service.digest()?.as_bytes());
    digest.update([0]);
    digest.update(workspace.to_string_lossy().as_bytes());
    Ok(format!("setup-basis:{:x}", digest.finalize()))
}
pub fn runtime_instance_name(
    project_id: &ProjectId,
    attempt_id: &AttemptId,
    service_id: &ServiceId,
) -> String {
    format!(
        "sdable-{}-{}-{}",
        short_identifier(project_id.as_str()),
        short_identifier(attempt_id.as_str()),
        short_identifier(service_id.as_str())
    )
}
pub fn verification_basis(material_basis: &str, runtime_basis_digest: &str) -> String {
    let mut digest = Sha256::new();
    digest.update(b"sdable-verification-basis-v1\0");
    digest.update(material_basis.as_bytes());
    digest.update([0]);
    digest.update(runtime_basis_digest.as_bytes());
    format!("verification-basis:{:x}", digest.finalize())
}

#[derive(Debug, Clone)]
pub enum RuntimeStoreError {
    Rejected(crate::error::OperationRejection),
    InvalidService(String),
    Persistence(crate::error::ErrorInput),
}
impl std::fmt::Display for RuntimeStoreError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Rejected(rejection) => std::fmt::Display::fmt(rejection, formatter),
            Self::InvalidService(message) => {
                write!(formatter, "invalid service definition: {message}")
            }
            Self::Persistence(message) => {
                write!(
                    formatter,
                    "service runtime storage failed: {}",
                    message.as_error()
                )
            }
        }
    }
}
impl std::error::Error for RuntimeStoreError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Rejected(rejection) => Some(rejection),
            Self::Persistence(cause) => Some(cause.as_error()),
            Self::InvalidService(_) => None,
        }
    }
}

impl RuntimeStoreError {
    fn rejected(message: String) -> Self {
        Self::Rejected(crate::error::OperationRejection {
            message,
            data: None,
            source: None,
        })
    }
    fn rejected_input(self) -> Self {
        match self {
            Self::InvalidService(message) => Self::Rejected(crate::error::OperationRejection {
                message,
                data: None,
                source: None,
            }),
            other => other,
        }
    }
}

fn digest_serializable<T: Serialize>(domain: &str, value: &T) -> Result<String, RuntimeStoreError> {
    let bytes =
        serde_json::to_vec(value).map_err(|error| RuntimeStoreError::Persistence(error.into()))?;
    let mut digest = Sha256::new();
    digest.update(domain.as_bytes());
    digest.update([0]);
    digest.update(bytes);
    Ok(format!("sha256:{:x}", digest.finalize()))
}
fn short_identifier(value: &str) -> String {
    let readable: String = value
        .chars()
        .filter_map(|character| {
            if character.is_ascii_alphanumeric() {
                Some(character.to_ascii_lowercase())
            } else if character == '-' || character == '_' {
                Some('-')
            } else {
                None
            }
        })
        .take(8)
        .collect();
    let readable = readable.trim_matches('-');
    let readable = if readable.is_empty() { "id" } else { readable };
    let digest = Sha256::digest(value.as_bytes());
    format!(
        "{readable}-{:08x}",
        u32::from_be_bytes(digest[..4].try_into().expect("four digest bytes"))
    )
}
fn valid_name(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && value
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '-' | '_'))
}
#[cfg(test)]
mod tests;
