use super::*;

impl RuntimeStore {
    pub fn adopt_runtime_basis(
        &mut self,
        selection: &ChangeRuntimeSelection,
        attempt: AttemptId,
        services: Vec<ProjectServiceDefinition>,
        node: Option<String>,
        now: u64,
    ) -> Result<AttemptRuntimeBasis, RuntimeStoreError> {
        let node = if services.is_empty() {
            None
        } else {
            match node {
                Some(node) if !node.is_empty() => Some(node),
                _ => {
                    return Err(RuntimeStoreError::InvalidService(
                        "Nonempty Service runtime requires a real Node basis".into(),
                    ));
                }
            }
        };
        let previous = self.runtime_basis(&attempt);
        if let Some(previous) = &previous {
            if previous.project_id != selection.project_id
                || previous.change_id != selection.change_id
            {
                return Err(RuntimeStoreError::InvalidService(
                    "Attempt runtime basis belongs to another scope".into(),
                ));
            }
            if previous.matches_admitted_input(selection, &services, node.as_deref()) {
                return Ok(previous.clone());
            }
            if !previous.effective_services.is_empty() && !self.runtime_services_stopped(previous) {
                return Err(RuntimeStoreError::InvalidService(
                    "Previous runtime resources must be stopped before adopting a new basis".into(),
                ));
            }
        }
        let revision = previous.map_or(1, |basis| basis.runtime_revision + 1);
        let basis =
            AttemptRuntimeBasis::create(selection, attempt.clone(), revision, services, node, now)?;
        self.runtime_basis_by_attempt.insert(attempt, basis.clone());
        Ok(basis)
    }

    pub fn binding_is_current(&self, binding: &AttemptServiceBinding) -> bool {
        self.runtime_basis_by_attempt
            .get(&binding.attempt_id)
            .is_some_and(|basis| {
                binding.project_id == basis.project_id
                    && binding.change_id == basis.change_id
                    && binding.runtime_revision == basis.runtime_revision
                    && binding.runtime_basis_digest == basis.digest
                    && basis
                        .effective_services
                        .iter()
                        .any(|service| service.id == binding.service_id)
            })
    }

    pub fn runtime_services_stopped(&self, basis: &AttemptRuntimeBasis) -> bool {
        !basis.effective_services.is_empty()
            && basis.effective_services.iter().all(|service| {
                self.binding(&basis.attempt_id, &service.id)
                    .is_some_and(|binding| binding.state == ServiceRuntimeState::Stopped)
            })
    }

    pub(super) fn frozen_runtime_selection(basis: &AttemptRuntimeBasis) -> ChangeRuntimeSelection {
        ChangeRuntimeSelection {
            project_id: basis.project_id.clone(),
            change_id: basis.change_id.clone(),
            inherit_project_defaults: false,
            selected_service_ids: basis.selected_service_ids.clone(),
            revision: basis.selection_revision,
            updated_at_ms: basis.created_at_ms,
        }
    }

    pub fn services_for_runtime_start(
        &self,
        project: &ProjectId,
        change: &ChangeId,
        attempt: &AttemptId,
        node_basis: Option<&str>,
    ) -> Result<Vec<ProjectServiceDefinition>, RuntimeStoreError> {
        match self.runtime_basis(attempt) {
            Some(basis) => {
                if &basis.project_id != project || &basis.change_id != change {
                    return Err(RuntimeStoreError::InvalidService(
                        "Attempt runtime basis belongs to another scope".into(),
                    ));
                }
                if self.runtime_services_stopped(&basis) {
                    self.resolve_selection(&Self::frozen_runtime_selection(&basis))
                } else {
                    Ok(basis.effective_services)
                }
            }
            None => self.resolve_change_services(project, change, node_basis),
        }
    }

    pub fn preview_configuration_changed(
        &self,
        attempt: &AttemptId,
        mut current_bundle: impl FnMut(&ServiceBundleReference) -> Option<ServiceBundleReference>,
    ) -> bool {
        let Some(basis) = self.runtime_basis(attempt) else {
            return false;
        };
        if !self.bindings_for_attempt(attempt).iter().any(|binding| {
            !matches!(
                binding.state,
                ServiceRuntimeState::Pending | ServiceRuntimeState::Stopped
            )
        }) {
            return false;
        }
        let Ok(mut current) = self.resolve_selection(&Self::frozen_runtime_selection(&basis))
        else {
            return true;
        };
        for service in &mut current {
            let Some(reference) = current_bundle(&service.bundle) else {
                return true;
            };
            service.bundle = reference;
        }
        !same_services(&basis.effective_services, &current)
    }
}

impl AttemptRuntimeBasis {
    pub fn matches_admitted_input(
        &self,
        selection: &ChangeRuntimeSelection,
        services: &[ProjectServiceDefinition],
        node: Option<&str>,
    ) -> bool {
        let node = if services.is_empty() { None } else { node };
        self.project_id == selection.project_id
            && self.change_id == selection.change_id
            && self.selection_revision == selection.revision
            && self.selected_service_ids == selection.selected_service_ids
            && self.node_runtime_basis.as_deref() == node
            && same_services(&self.effective_services, services)
    }
}

pub(super) fn same_services(
    left: &[ProjectServiceDefinition],
    right: &[ProjectServiceDefinition],
) -> bool {
    left.len() == right.len()
        && left.iter().all(|service| {
            right.iter().any(|other| {
                service.id == other.id
                    && service.format_version == other.format_version
                    && service.bundle == other.bundle
                    && service.configuration.configuration == other.configuration.configuration
                    && service
                        .depends_on_service_ids
                        .iter()
                        .collect::<BTreeSet<_>>()
                        == other.depends_on_service_ids.iter().collect::<BTreeSet<_>>()
                    && service.presentation == other.presentation
                    && service.timeout_seconds == other.timeout_seconds
            })
        })
}

#[cfg(test)]
mod tests;
