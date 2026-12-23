use super::*;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceRuntimeRef {
    pub attempt_id: AttemptId,
    pub service_id: ServiceId,
}

impl ServiceRuntimeRef {
    pub fn new(attempt_id: AttemptId, service_id: ServiceId) -> Self {
        Self {
            attempt_id,
            service_id,
        }
    }

    pub fn run_id(&self) -> String {
        crate::runtime_instance::scoped_run_id(self.attempt_id.as_str(), self.service_id.as_str())
    }
}

impl RuntimeStore {
    pub fn begin_runtime_services(
        &mut self,
        basis: &AttemptRuntimeBasis,
        worktree: &Path,
    ) -> Result<Vec<AttemptServiceBinding>, RuntimeStoreError> {
        self.require_runtime_basis(basis)?;
        let bindings = basis
            .effective_services
            .iter()
            .map(|service| {
                let mut binding =
                    AttemptServiceBinding::new(basis, service, worktree.to_path_buf());
                binding.state = ServiceRuntimeState::Starting;
                binding
            })
            .collect::<Vec<_>>();
        for binding in &bindings {
            self.put_binding(binding.clone());
        }
        Ok(bindings)
    }

    pub fn publish_runtime_services(
        &mut self,
        basis: &AttemptRuntimeBasis,
        bindings: &[AttemptServiceBinding],
    ) -> Result<(), RuntimeStoreError> {
        self.require_runtime_basis(basis)?;
        for binding in bindings {
            let current = self
                .binding(&basis.attempt_id, &binding.service_id)
                .ok_or_else(|| {
                    RuntimeStoreError::InvalidService(
                        "Runtime Binding disappeared during startup".into(),
                    )
                })?;
            if !same_binding_scope(&current, binding)
                || !self.binding_is_current(binding)
                || matches!(
                    current.state,
                    ServiceRuntimeState::Stopping | ServiceRuntimeState::Stopped
                )
            {
                return Err(RuntimeStoreError::InvalidService(
                    "Startup result no longer belongs to the admitted runtime".into(),
                ));
            }
        }
        for binding in bindings {
            self.put_binding(binding.clone());
        }
        Ok(())
    }

    pub fn apply_runtime_observation(
        &mut self,
        expected: &AttemptServiceBinding,
        observed: &AttemptServiceBinding,
    ) -> bool {
        let Some(current) = self.binding(&expected.attempt_id, &expected.service_id) else {
            return false;
        };
        if current != *expected
            || !self.binding_is_current(&current)
            || !same_binding_scope(expected, observed)
            || expected.orchestration_directory != observed.orchestration_directory
            || current.phase == Some(ServiceRuntimePhase::Stop)
            || current.failure_kind == Some(ServiceFailureKind::CleanupFailed)
            || matches!(
                current.state,
                ServiceRuntimeState::Pending
                    | ServiceRuntimeState::Stopping
                    | ServiceRuntimeState::Stopped
            )
        {
            return false;
        }
        if current == *observed {
            return false;
        }
        self.put_binding(observed.clone());
        true
    }

    pub fn settle_runtime_binding(
        &mut self,
        expected: &AttemptServiceBinding,
        settled: AttemptServiceBinding,
    ) -> Result<(), RuntimeStoreError> {
        let current = self
            .binding(&expected.attempt_id, &expected.service_id)
            .ok_or_else(|| {
                RuntimeStoreError::InvalidService(
                    "Runtime Binding disappeared during settlement".into(),
                )
            })?;
        if !same_binding_scope(&current, expected)
            || current.orchestration_directory != expected.orchestration_directory
            || !same_binding_scope(expected, &settled)
            || settled.orchestration_directory != expected.orchestration_directory
        {
            return Err(RuntimeStoreError::InvalidService(
                "Runtime settlement belongs to a superseded instance".into(),
            ));
        }
        self.put_binding(settled);
        Ok(())
    }

    fn require_runtime_basis(&self, basis: &AttemptRuntimeBasis) -> Result<(), RuntimeStoreError> {
        if self.runtime_basis(&basis.attempt_id).as_ref() != Some(basis) {
            return Err(RuntimeStoreError::InvalidService(
                "Runtime basis changed before publication".into(),
            ));
        }
        Ok(())
    }
}

fn same_binding_scope(left: &AttemptServiceBinding, right: &AttemptServiceBinding) -> bool {
    left.project_id == right.project_id
        && left.change_id == right.change_id
        && left.attempt_id == right.attempt_id
        && left.service_id == right.service_id
        && left.runtime_revision == right.runtime_revision
        && left.runtime_basis_digest == right.runtime_basis_digest
        && left.runtime_instance_name == right.runtime_instance_name
        && left.worktree_path == right.worktree_path
}

#[cfg(test)]
mod tests;
