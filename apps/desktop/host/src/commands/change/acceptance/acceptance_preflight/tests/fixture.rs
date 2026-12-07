#![cfg(test)]
use super::*;
use crate::commands::definition_materials::test_git;

pub(crate) struct QualificationFixture {
    pub(crate) _root: tempfile::TempDir,
    pub(crate) source: std::path::PathBuf,
    pub(crate) controller: ChangeController,
    pub(crate) project: ProjectId,
    pub(crate) change: sdable_core::authority::ChangeId,
    pub(crate) presented: sdable_core::acceptance::AcceptPresentedBasis,
}
impl QualificationFixture {
    pub(crate) fn new() -> Self {
        Self::with_current_spec(false)
    }
    pub(super) fn with_reused_review() -> Self {
        Self::with_options(false, None, false, true)
    }
    pub(crate) fn with_current_spec(changed: bool) -> Self {
        Self::with_options(changed, None, false, false)
    }
    pub(crate) fn with_review_policy(policy: &str) -> Self {
        Self::with_options(false, Some(policy), false, false)
    }
    pub(crate) fn with_dirty_target_before_ready() -> Self {
        Self::with_options(false, None, true, false)
    }
    #[expect(
        clippy::disallowed_methods,
        reason = "Test-only fixture constructs historical receipts at the production owner boundary"
    )]
    fn with_options(
        changed: bool,
        policy: Option<&str>,
        dirty_target: bool,
        reuse_review: bool,
    ) -> Self {
        use sdable_core::authority::{AttemptId, AuthorityStore, CommandId};
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("source");
        fs::create_dir(&source).unwrap();
        let source = source.canonicalize().unwrap();
        git(&source, &["init", "-b", "main"]);
        git(&source, &["config", "user.name", "Test"]);
        git(&source, &["config", "user.email", "test@example.com"]);
        fs::create_dir_all(source.join("openspec/specs/example")).unwrap();
        fs::write(source.join("openspec/specs/example/spec.md"), "# Example\n\n### Requirement: Identity\n\nSystem SHALL retain identity.\n\n#### Scenario: Read\n\n- **WHEN** read\n- **THEN** preserve identity\n").unwrap();
        commit(&source);
        let head = test_git().resolve_ref(&source, "HEAD").unwrap();
        let project = ProjectId::from("project:accept-qualification".to_owned());
        let mut authority = AuthorityStore::default();
        let draft = authority
            .create_change_with_description(
                &project,
                CommandId::from("create".to_owned()),
                "Qualification".into(),
                "Exact qualification".into(),
                vec![],
                vec![],
                vec![],
                Some("main".into()),
            )
            .unwrap();
        let workspace = test_git()
            .ensure_workspace_at_commit(
                &source,
                draft.workspace.id.as_ref().unwrap().as_str(),
                &head,
                None,
            )
            .unwrap();
        sdable_core::persist_sdable_manifest(
            &source,
            &sdable_core::SdableManifest {
                schema_version: 1,
                project_id: project.clone(),
                worktree_directory: "worktree".into(),
                open_spec: None,
            },
        )
        .unwrap();
        let semantic = sdable_core::principle::basis_fingerprint(
            &sdable_core::openspec::OpenSpecCatalog::read_baseline(&workspace.path)
                .unwrap()
                .physical_fingerprint(),
            &[],
        );
        let attempt = AttemptId::from("attempt:qualification".to_owned());
        let running = authority
            .begin_running_with_basis(
                &project,
                &draft.id,
                CommandId::from("run".to_owned()),
                draft.revision,
                attempt.clone(),
                draft.workspace.id.clone().unwrap(),
                "main".into(),
                head,
                semantic,
                vec![],
            )
            .unwrap();
        if changed {
            fs::write(
                workspace.path.join("openspec/specs/example/spec.md"),
                "# Example\n\n### Requirement: Identity\n\nSystem SHALL retain current identity.\n\n#### Scenario: Read\n\n- **WHEN** read current material\n- **THEN** preserve identity\n",
            )
            .unwrap();
        }
        if dirty_target {
            fs::write(source.join("dirty"), "target dirty before Ready").unwrap();
        }
        let runtime_path = root.path().join("runtime.sqlite3");
        crate::control_plane::create_test_project_file(
            &runtime_path,
            &project,
            sdable_core::runtime::RuntimeStore::default(),
        );
        let runtime = crate::control_plane::preview::PreviewController::new();
        runtime.register(&project, runtime_path).unwrap();
        let basis = super::super::super::verification_basis_from_store(
            &runtime.snapshot(&project).unwrap(),
            &attempt,
            test_git().material_fingerprint(&workspace.path).unwrap(),
        );
        let (ready, mut presented, mut candidates, mut evidence, actions) =
            super::super::super::review_ready_fixture::form_ready_with_review_source(
                &mut authority,
                &project,
                &draft.id,
                CommandId::from("ready".to_owned()),
                running.revision,
                attempt,
                basis.clone(),
                basis,
                reuse_review,
            );
        if let Some(policy) = policy {
            let mut stored = serde_json::to_value(&evidence).unwrap();
            for review in stored["reviews"].as_object_mut().unwrap().values_mut() {
                review["policyDigest"] = policy.into();
            }
            evidence = serde_json::from_value(stored).unwrap();
            let mut stored = serde_json::to_value(&candidates).unwrap();
            for candidate in stored["candidates"].as_object_mut().unwrap().values_mut() {
                candidate["reviewBasis"]["policyDigest"] = policy.into();
            }
            candidates = serde_json::from_value(stored).unwrap();
            presented.review_basis.policy_digest = policy.into();
        }
        let controller = crate::control_plane::change::make_controller(
            authority,
            root.path().join("authority.json"),
        );
        let principles = root.path().join("principles.sqlite3");
        crate::control_plane::create_test_project_file(
            &principles,
            &project,
            sdable_core::principle::PrincipleStore::default(),
        );
        controller.behavior.register(&project, principles).unwrap();
        let mut actions = actions;
        for mut execution in actions.executions_for_project(&project) {
            execution.complete();
            actions.put(execution).unwrap();
        }
        controller
            .seed_change_domains_for_test(&project, &ready.id, &[], &[], |_, work| {
                work.candidates = candidates;
                work.evidence = evidence;
                work.actions = actions;
                Ok(())
            })
            .unwrap();
        Self {
            _root: root,
            source,
            controller,
            project,
            change: ready.id,
            presented,
        }
    }
    pub(crate) fn read(&self) -> sdable_core::acceptance::AcceptPreflight {
        self.try_read().unwrap()
    }
    pub(crate) fn try_read(&self) -> Result<sdable_core::acceptance::AcceptPreflight, ErrorInput> {
        let current_basis = |change: &sdable_core::authority::ChangeRecord| {
            let workspace = verified_change_workspace(&test_git(), &self.source, change)?;
            test_git()
                .material_fingerprint(&workspace.path)
                .map_err(ErrorInput::source)
        };
        self.try_read_with_basis(&current_basis)
    }

    pub(crate) fn try_read_with_basis(
        &self,
        current_basis: &dyn Fn(&sdable_core::authority::ChangeRecord) -> Result<String, ErrorInput>,
    ) -> Result<sdable_core::acceptance::AcceptPreflight, ErrorInput> {
        self.with_read_context(None, current_basis, |read, runtime| read.observe(runtime))
    }

    pub(in crate::commands) fn with_execution<T>(
        &self,
        execution: sdable_core::acceptance::AcceptExecution,
        read: impl FnOnce(
            &AcceptReadContext<'_>,
            &sdable_core::change_runtime::ChangeRuntime,
        ) -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        let current_basis = |change: &sdable_core::authority::ChangeRecord| {
            let workspace = verified_change_workspace(&test_git(), &self.source, change)?;
            test_git()
                .material_fingerprint(&workspace.path)
                .map_err(ErrorInput::source)
        };
        self.with_read_context(Some(execution), &current_basis, read)
    }

    fn with_read_context<T>(
        &self,
        execution: Option<sdable_core::acceptance::AcceptExecution>,
        current_basis: &dyn Fn(&sdable_core::authority::ChangeRecord) -> Result<String, ErrorInput>,
        read: impl FnOnce(
            &AcceptReadContext<'_>,
            &sdable_core::change_runtime::ChangeRuntime,
        ) -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        let (authority, work) =
            self.controller
                .authority
                .read_owned(&self.project, |authority| {
                    authority
                        .read_change_fixture(&self.project, &self.change)
                        .map_err(ErrorInput::from)
                })?;
        let change = authority
            .changes()
            .find(|change| change.id == self.change)
            .unwrap()
            .clone();
        let mut runtime = sdable_core::change_runtime::ChangeRuntime::build(
            change,
            &authority,
            &sdable_core::session::SessionStore::default(),
            &work.actions,
            &work.evidence,
            &work.candidates,
            &work.gates,
        );
        runtime.accept_execution = execution;
        read(
            &AcceptReadContext {
                executor: crate::control_plane::process::command_executor().as_ref(),
                git: &test_git(),
                change: &self.controller,
                source_path: &self.source,
                resource_dir: self._root.path(),
                node_command: None,
                openspec: sdable_core::openspec::read_runtime(
                    self._root.path(),
                    &sdable_core::node_runtime::NodeRuntimeConfiguration::default(),
                ),
                current_basis,
            },
            &runtime,
        )
    }
}
