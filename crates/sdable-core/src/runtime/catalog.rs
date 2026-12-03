use super::*;

impl RuntimeStore {
    pub fn services(&self, project_id: &ProjectId) -> Vec<ProjectServiceDefinition> {
        self.services_by_project
            .get(project_id)
            .map(|items| items.values().cloned().collect())
            .unwrap_or_default()
    }
    pub fn service(
        &self,
        project_id: &ProjectId,
        service_id: &ServiceId,
    ) -> Option<ProjectServiceDefinition> {
        self.services_by_project
            .get(project_id)
            .and_then(|items| items.get(service_id))
            .cloned()
    }
    pub fn create_service(
        &mut self,
        project_id: ProjectId,
        configuration: ProjectServiceConfiguration,
    ) -> Result<ProjectServiceDefinition, RuntimeStoreError> {
        let id = self.next_service_id(&project_id, configuration.bundle.id.clone())?;
        let service = ProjectServiceDefinition::new(id, configuration);
        self.store_service(project_id, service, false)
    }

    pub(super) fn update_service(
        &mut self,
        project_id: ProjectId,
        service_id: ServiceId,
        configuration: ProjectServiceConfiguration,
    ) -> Result<ProjectServiceDefinition, RuntimeStoreError> {
        let current = self
            .service(&project_id, &service_id)
            .ok_or_else(|| RuntimeStoreError::rejected("Service is not configured".into()))?;
        let mut service = ProjectServiceDefinition::new(service_id, configuration);
        service.revision = current.revision.checked_add(1).ok_or_else(|| {
            RuntimeStoreError::InvalidService("Service revision exhausted".into())
        })?;
        self.store_service(project_id, service, true)
    }

    fn store_service(
        &mut self,
        project_id: ProjectId,
        service: ProjectServiceDefinition,
        require_existing: bool,
    ) -> Result<ProjectServiceDefinition, RuntimeStoreError> {
        service
            .validate()
            .map_err(RuntimeStoreError::rejected_input)?;
        let mut candidate = self
            .services_by_project
            .get(&project_id)
            .cloned()
            .unwrap_or_default();
        if require_existing && !candidate.contains_key(&service.id) {
            return Err(RuntimeStoreError::rejected(format!(
                "service is not configured: {}",
                service.id
            )));
        }
        candidate.insert(service.id.clone(), service.clone());
        validate_service_catalog(&candidate).map_err(RuntimeStoreError::rejected_input)?;
        let changed = self
            .service(&project_id, &service.id)
            .map(|current| current.qualification_digest())
            .transpose()?
            != Some(service.qualification_digest()?);
        self.services_by_project
            .insert(project_id.clone(), candidate);
        if changed {
            let mut invalid = std::collections::BTreeSet::from([service.id.clone()]);
            loop {
                let previous = invalid.len();
                for dependent in self.services(&project_id) {
                    if dependent
                        .depends_on_service_ids
                        .iter()
                        .any(|id| invalid.contains(id))
                    {
                        invalid.insert(dependent.id);
                    }
                }
                if invalid.len() == previous {
                    break;
                }
            }
            for id in invalid {
                self.setup_qualifications
                    .remove(&service_scope_key(&project_id, &id));
            }
        }
        Ok(service)
    }

    fn next_service_id(
        &self,
        project_id: &ProjectId,
        bundle_id: String,
    ) -> Result<ServiceId, RuntimeStoreError> {
        let services = self.services_by_project.get(project_id);
        let base = bundle_id.as_str();
        for suffix in 1_u64.. {
            let candidate = if suffix == 1 {
                base.to_string()
            } else {
                format!("{base}-{suffix}")
            };
            let id = ServiceId::parse(candidate).map_err(RuntimeStoreError::InvalidService)?;
            if services.is_none_or(|items| !items.contains_key(&id)) {
                return Ok(id);
            }
        }
        unreachable!("u64 Service id space exhausted")
    }
    pub fn remove_service(
        &mut self,
        project_id: &ProjectId,
        service_id: &ServiceId,
    ) -> Result<Option<ProjectServiceDefinition>, RuntimeStoreError> {
        if self.default_service_ids(project_id).contains(service_id) {
            return Err(RuntimeStoreError::rejected(format!(
                "service {service_id} is a Project default target"
            )));
        }
        if let Some(dependent) = self
            .services(project_id)
            .into_iter()
            .find(|service| service.depends_on_service_ids.contains(service_id))
        {
            return Err(RuntimeStoreError::rejected(format!(
                "service {service_id} is required by {}",
                dependent.id
            )));
        }
        if self.selections_by_change.values().any(|selection| {
            &selection.project_id == project_id
                && selection.selected_service_ids.contains(service_id)
        }) {
            return Err(RuntimeStoreError::rejected(format!(
                "service {service_id} is selected by a Change"
            )));
        }
        self.setup_qualifications
            .remove(&service_scope_key(project_id, service_id));
        Ok(self
            .services_by_project
            .get_mut(project_id)
            .and_then(|services| services.remove(service_id)))
    }
    pub fn update_service_configuration(
        &mut self,
        project_id: ProjectId,
        service_id: ServiceId,
        mut configuration: ProjectServiceConfiguration,
        expected_revision: u64,
    ) -> Result<ProjectServiceDefinition, RuntimeStoreError> {
        let current = self.service_at_revision(&project_id, &service_id, expected_revision)?;
        configuration.depends_on_service_ids = current.depends_on_service_ids.clone();
        self.update_service(project_id, service_id, configuration)
    }

    pub fn connect_service_dependency(
        &mut self,
        project_id: &ProjectId,
        service_id: &ServiceId,
        dependency_service_id: ServiceId,
        expected_revision: u64,
    ) -> Result<ProjectServiceDefinition, RuntimeStoreError> {
        self.change_service_dependency(
            project_id,
            service_id,
            dependency_service_id,
            expected_revision,
            true,
        )
    }

    pub fn disconnect_service_dependency(
        &mut self,
        project_id: &ProjectId,
        service_id: &ServiceId,
        dependency_service_id: ServiceId,
        expected_revision: u64,
    ) -> Result<ProjectServiceDefinition, RuntimeStoreError> {
        self.change_service_dependency(
            project_id,
            service_id,
            dependency_service_id,
            expected_revision,
            false,
        )
    }

    fn service_at_revision(
        &self,
        project: &ProjectId,
        service: &ServiceId,
        expected: u64,
    ) -> Result<ProjectServiceDefinition, RuntimeStoreError> {
        let current = self
            .service(project, service)
            .ok_or_else(|| RuntimeStoreError::rejected("Service is not configured".into()))?;
        if current.revision != expected {
            return Err(RuntimeStoreError::rejected(format!(
                "Service revision changed: expected {expected}, actual {}",
                current.revision
            )));
        }
        Ok(current)
    }

    fn change_service_dependency(
        &mut self,
        project: &ProjectId,
        service: &ServiceId,
        dependency: ServiceId,
        expected: u64,
        connect: bool,
    ) -> Result<ProjectServiceDefinition, RuntimeStoreError> {
        let mut current = self.service_at_revision(project, service, expected)?;
        if self.service(project, &dependency).is_none() {
            return Err(RuntimeStoreError::rejected(format!(
                "Service dependency is not configured: {dependency}"
            )));
        }
        let connected = current.depends_on_service_ids.contains(&dependency);
        if connected == connect {
            return Ok(current);
        }
        if connect {
            current.depends_on_service_ids.push(dependency);
        } else {
            current
                .depends_on_service_ids
                .retain(|id| id != &dependency);
        }
        current.revision = current.revision.checked_add(1).ok_or_else(|| {
            RuntimeStoreError::InvalidService("Service revision exhausted".into())
        })?;
        self.store_service(project.clone(), current, true)
    }
}

#[cfg(test)]
mod tests;
