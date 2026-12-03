use super::*;
impl ProjectServiceDefinition {
    pub fn new(id: ServiceId, configuration: ProjectServiceConfiguration) -> Self {
        Self {
            id,
            revision: 1,
            configuration,
        }
    }
    pub fn has_valid_qualification(
        &self,
        qualification: Option<&ProjectSetupQualification>,
        node_basis: Option<&str>,
    ) -> bool {
        qualification.is_some_and(|q| {
            q.service_id == self.id
                && self.qualification_digest().ok().as_deref() == Some(q.service_digest.as_str())
                && node_basis == Some(q.node_runtime_basis.as_str())
        })
    }
    pub fn validate(&self) -> Result<(), RuntimeStoreError> {
        let fail = |message: &str| RuntimeStoreError::InvalidService(message.into());
        ServiceId::parse(self.id.to_string()).map_err(RuntimeStoreError::InvalidService)?;
        if self.format_version != 1 {
            return Err(fail(
                "unsupported Service envelope; recreate legacy Service configuration",
            ));
        }
        if self.revision == 0 || self.name.trim().is_empty() {
            return Err(fail("Service name and positive revision required"));
        }
        if !valid_name(&self.bundle.id)
            || self.bundle.version.is_empty()
            || !self
                .bundle
                .version
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        {
            return Err(fail("invalid Bundle identity"));
        }
        if self.bundle.digest.len() != 64
            || !self.bundle.digest.bytes().all(|c| c.is_ascii_hexdigit())
        {
            return Err(fail("Bundle SHA-256 digest required"));
        }
        if !self.configuration.configuration.is_object() {
            return Err(fail("Bundle configuration must be an object"));
        }
        if !(5..=600).contains(&self.timeout_seconds) {
            return Err(fail("invalid execution timeout"));
        }
        let mut dependencies = BTreeSet::new();
        for dependency in &self.depends_on_service_ids {
            if dependency == &self.id || !dependencies.insert(dependency) {
                return Err(fail("invalid Service dependency"));
            }
        }
        Ok(())
    }
    pub fn digest(&self) -> Result<String, RuntimeStoreError> {
        self.validate()?;
        digest_serializable("sdable-service-v1", self)
    }

    pub fn qualification_digest(&self) -> Result<String, RuntimeStoreError> {
        self.validate()?;
        digest_serializable(
            "sdable-service-qualification-v1",
            &(
                &self.id,
                self.format_version,
                &self.bundle.id,
                &self.configuration.configuration,
                &self.depends_on_service_ids,
                &self.presentation,
                self.timeout_seconds,
            ),
        )
    }
}

impl AttemptRuntimeBasis {
    pub(super) fn create(
        selection: &ChangeRuntimeSelection,
        attempt_id: AttemptId,
        runtime_revision: u64,
        services: Vec<ProjectServiceDefinition>,
        node_runtime_basis: Option<String>,
        created_at_ms: u64,
    ) -> Result<Self, RuntimeStoreError> {
        let mut basis = Self {
            project_id: selection.project_id.clone(),
            change_id: selection.change_id.clone(),
            attempt_id,
            runtime_revision,
            selection_revision: selection.revision,
            selected_service_ids: selection.selected_service_ids.clone(),
            effective_services: services,
            node_runtime_basis,
            digest: String::new(),
            created_at_ms,
        };
        basis.refresh_digest()?;
        Ok(basis)
    }
    pub(super) fn refresh_digest(&mut self) -> Result<(), RuntimeStoreError> {
        self.digest = digest_serializable(
            "sdable-attempt-runtime-basis-v1",
            &(
                &self.project_id,
                &self.change_id,
                &self.attempt_id,
                self.runtime_revision,
                self.selection_revision,
                &self.selected_service_ids,
                &self.effective_services,
                &self.node_runtime_basis,
            ),
        )?;
        Ok(())
    }
}

impl AttemptServiceBinding {
    pub fn new(
        basis: &AttemptRuntimeBasis,
        service: &ProjectServiceDefinition,
        worktree_path: PathBuf,
    ) -> Self {
        let preview = service
            .presentation
            .map(|presentation| AttemptPreviewState {
                capabilities: Default::default(),
                kind: if presentation == RuntimePresentationKind::EmbeddedWeb {
                    AttemptPreviewStateKind::Web
                } else {
                    AttemptPreviewStateKind::Tauri
                },
                state: AttemptPreviewStatus::Preparing,
                presentation,
                endpoint: None,
                native_surface_ref: None,
                error: None,
                diagnostic: None,
            });
        Self {
            project_id: basis.project_id.clone(),
            change_id: basis.change_id.clone(),
            attempt_id: basis.attempt_id.clone(),
            service_id: service.id.clone(),
            runtime_revision: basis.runtime_revision,
            runtime_basis_digest: basis.digest.clone(),
            runtime_instance_name: runtime_instance_name(
                &basis.project_id,
                &basis.attempt_id,
                &service.id,
            ),
            worktree_path,
            state: ServiceRuntimeState::Pending,
            failure_kind: None,
            orchestration_directory: None,
            phase: None,
            resource_ref: None,
            endpoint: None,
            last_error: None,
            diagnostic: None,
            observations: Vec::new(),
            preview,
        }
    }
}
