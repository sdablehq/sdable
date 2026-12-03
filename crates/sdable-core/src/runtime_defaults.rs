use super::*;

impl RuntimeStore {
    pub fn validate_workspace_defaults(&self) -> Result<(), RuntimeStoreError> {
        for (project, ids) in &self.default_service_ids_by_project {
            let catalog = self
                .services_by_project
                .get(project)
                .cloned()
                .unwrap_or_default();
            resolve_service_ids(&catalog, ids)?;
        }
        Ok(())
    }

    pub fn default_service_ids(&self, project: &ProjectId) -> Vec<ServiceId> {
        self.default_service_ids_by_project
            .get(project)
            .cloned()
            .unwrap_or_default()
    }

    pub fn set_default_service_ids(
        &mut self,
        project: &ProjectId,
        ids: Vec<ServiceId>,
    ) -> Result<(), RuntimeStoreError> {
        let catalog = self
            .services_by_project
            .get(project)
            .cloned()
            .unwrap_or_default();
        if ids.iter().collect::<BTreeSet<_>>().len() != ids.len() {
            return Err(RuntimeStoreError::rejected(
                "duplicate default target".into(),
            ));
        }
        resolve_service_ids(&catalog, &ids).map_err(RuntimeStoreError::rejected_input)?;
        self.default_service_ids_by_project
            .insert(project.clone(), ids);
        Ok(())
    }

    pub fn ready_default_service_ids(
        &self,
        project: &ProjectId,
        node_basis: Option<&str>,
    ) -> Result<Vec<ServiceId>, RuntimeStoreError> {
        if let Some(run) = self.startup_test_run(project) {
            if run.status != SetupTestStatus::Passed
                || !run.cleanup_complete
                || !node_basis
                    .is_some_and(|node| self.startup_test_configuration_matches(&run, node))
            {
                return Ok(Vec::new());
            }
        }
        let catalog = self
            .services_by_project
            .get(project)
            .cloned()
            .unwrap_or_default();
        let mut ready = Vec::new();
        for id in self.default_service_ids(project) {
            let services = resolve_service_ids(&catalog, std::slice::from_ref(&id))?;
            if services.iter().all(|service_id| {
                catalog.get(service_id).is_some_and(|service| {
                    service.has_valid_qualification(
                        self.setup_qualification(project, service_id).as_ref(),
                        node_basis,
                    )
                })
            }) {
                ready.push(id);
            }
        }
        Ok(ready)
    }

    pub fn has_preview_start_targets(
        &self,
        project: &ProjectId,
        change: &ChangeId,
        attempt: &AttemptId,
    ) -> Result<bool, RuntimeStoreError> {
        if let Some(basis) = self.runtime_basis(attempt) {
            if &basis.project_id != project || &basis.change_id != change {
                return Err(RuntimeStoreError::InvalidService(
                    "Attempt runtime basis belongs to another scope".into(),
                ));
            }
            return Ok(!basis.effective_services.is_empty());
        }
        Ok(!self
            .configured_change_selection(project, change)?
            .selected_service_ids
            .is_empty())
    }

    pub fn configured_change_services(
        &self,
        project: &ProjectId,
        change: &ChangeId,
    ) -> Result<Vec<ProjectServiceDefinition>, RuntimeStoreError> {
        self.resolve_selection(&self.configured_change_selection(project, change)?)
    }

    fn configured_change_selection(
        &self,
        project: &ProjectId,
        change: &ChangeId,
    ) -> Result<ChangeRuntimeSelection, RuntimeStoreError> {
        let mut selection = self.selection(change).unwrap_or(ChangeRuntimeSelection {
            project_id: project.clone(),
            change_id: change.clone(),
            inherit_project_defaults: true,
            selected_service_ids: Vec::new(),
            revision: 0,
            updated_at_ms: 0,
        });
        if &selection.project_id != project {
            return Err(RuntimeStoreError::InvalidService(
                "Change service selection belongs to another Project".into(),
            ));
        }
        if selection.inherit_project_defaults {
            selection.selected_service_ids = self.default_service_ids(project);
        }
        Ok(selection)
    }

    pub fn effective_selection(
        &self,
        project: &ProjectId,
        change: &ChangeId,
        node_basis: Option<&str>,
    ) -> Result<ChangeRuntimeSelection, RuntimeStoreError> {
        let mut selection = self.configured_change_selection(project, change)?;
        if selection.inherit_project_defaults {
            selection.selected_service_ids = self.ready_default_service_ids(project, node_basis)?;
        }
        Ok(selection)
    }

    pub fn resolve_change_services(
        &self,
        project: &ProjectId,
        change: &ChangeId,
        node_basis: Option<&str>,
    ) -> Result<Vec<ProjectServiceDefinition>, RuntimeStoreError> {
        self.resolve_selection(&self.effective_selection(project, change, node_basis)?)
    }
}

#[cfg(test)]
#[path = "runtime_defaults/tests.rs"]
mod tests;
