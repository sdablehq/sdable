use super::*;

#[cfg(test)]
fn restart_epoch() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos())
        .unwrap_or_default()
}

impl AuthorityStore {
    #[cfg(test)]
    pub fn load(path: &Path) -> Result<Self, AuthorityError> {
        match fs::read_to_string(path) {
            Ok(contents) => {
                let mut authority: Self = serde_json::from_str(&contents)
                    .map_err(|error| AuthorityError::Persistence(error.to_string()))?;
                let mut pending_changes = BTreeSet::new();
                for (key, progress) in &authority.cleanup_progress {
                    progress.validate()?;
                    if progress.result.is_none() && !pending_changes.insert(&progress.change_id) {
                        return Err(AuthorityError::Persistence(
                            "Multiple pending cleanup requests for one Change".into(),
                        ));
                    }
                    if &progress.key() != key
                        || (progress.result.is_none()
                            && !authority
                                .changes
                                .get(&progress.change_id)
                                .is_some_and(|change| change.project_id == progress.project_id))
                    {
                        return Err(AuthorityError::Persistence(
                            "Invalid cleanup request binding".into(),
                        ));
                    }
                }
                for (command, outcome) in &authority.command_outcomes {
                    if let CommandOutcome::AttentionResolution(receipt) = outcome {
                        if command != &receipt.command_id {
                            return Err(AuthorityError::Persistence(
                                "Human decision command identity mismatch".into(),
                            ));
                        }
                    }
                }
                authority.migrate_workspace_authority();
                authority.migrate_accept_effect_scope();
                let leased_projects: Vec<ProjectId> = authority.leases.keys().cloned().collect();
                for project_id in leased_projects {
                    authority.restart_project(&project_id);
                }
                let mut restart_active = Vec::new();
                for change in authority.changes.values_mut() {
                    if change.stage == Stage::Running
                        && change.execution_state == ExecutionState::Active
                    {
                        restart_active.push((
                            change.project_id.clone(),
                            change.id.clone(),
                            change.revision,
                        ));
                    }
                }
                for (project_id, change_id, revision) in restart_active {
                    authority.stop_change(
                        &project_id,
                        &change_id,
                        CommandId::from(format!(
                            "restart-stop|{}|{}|{}",
                            project_id.as_str(),
                            change_id.as_str(),
                            restart_epoch()
                        )),
                        revision,
                    )?;
                }
                Ok(authority)
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(AuthorityError::Persistence(error.to_string())),
        }
    }

    #[cfg(test)]
    pub fn persist(&self, path: &Path) -> Result<(), AuthorityError> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|error| AuthorityError::Persistence(error.to_string()))?;
        }
        let contents = serde_json::to_string_pretty(self)
            .map_err(|error| AuthorityError::Persistence(error.to_string()))?;
        let temporary = path.with_extension("json.tmp");
        fs::write(&temporary, contents)
            .map_err(|error| AuthorityError::Persistence(error.to_string()))?;
        fs::rename(&temporary, path)
            .map_err(|error| AuthorityError::Persistence(error.to_string()))?;
        Ok(())
    }

    #[cfg(test)]
    fn migrate_workspace_authority(&mut self) {
        fn migrate_change_workspace(change: &mut ChangeRecord) {
            if change.observation.is_none()
                && let (Some(ref_name), Some(commit)) = (
                    change.workspace.base_ref.clone(),
                    change.workspace.base_head.clone(),
                )
            {
                change.observation = Some(DraftGitObservation { ref_name, commit, restoration: None });
            }
            if change.workspace.id.is_some() {
                return;
            }
            let legacy_id = change
                .legacy_definition_worktree_path
                .as_deref()
                .and_then(|path| Path::new(path).file_name())
                .and_then(|name| name.to_str())
                .filter(|name| !name.is_empty())
                .map(|name| WorkspaceId::from(name.to_string()));
            change.workspace.id = Some(legacy_id.unwrap_or_else(|| workspace_id(&change.id)));
            if change.legacy_definition_worktree_path.is_some()
                || change.definition_fingerprint.is_some()
            {
                change.workspace.state = WorkspaceState::Active;
            }
            change.legacy_definition_worktree_path = None;
        }

        let legacy_workspace_by_change = self
            .attempts
            .values()
            .filter_map(|attempt| {
                attempt
                    .legacy_worktree_path
                    .as_deref()
                    .and_then(|path| Path::new(path).file_name())
                    .and_then(|name| name.to_str())
                    .map(|name| {
                        (
                            attempt.change_id.clone(),
                            WorkspaceId::from(name.to_string()),
                        )
                    })
            })
            .collect::<BTreeMap<_, _>>();
        for change in self.changes.values_mut() {
            migrate_change_workspace(change);
            if change.workspace.state == WorkspaceState::Planned
                && let Some(workspace_id) = legacy_workspace_by_change.get(&change.id)
            {
                change.workspace.id = Some(workspace_id.clone());
                change.workspace.state = WorkspaceState::Active;
            }
        }
        let workspace_by_change = self
            .changes
            .iter()
            .filter_map(|(id, change)| {
                change
                    .workspace
                    .id
                    .clone()
                    .map(|workspace| (id.clone(), workspace))
            })
            .collect::<BTreeMap<_, _>>();
        for attempt in self.attempts.values_mut() {
            if attempt.workspace_id.is_none() {
                attempt.workspace_id = workspace_by_change.get(&attempt.change_id).cloned();
            }
            attempt.legacy_worktree_path = None;
            attempt.legacy_allocation_receipt_id = None;
        }
        for outcome in self.command_outcomes.values_mut() {
            match outcome {
                CommandOutcome::Change(change) => migrate_change_workspace(change),
                CommandOutcome::Changes(changes) => {
                    for change in changes {
                        migrate_change_workspace(change);
                    }
                }
                CommandOutcome::Attempt(attempt) => {
                    if attempt.workspace_id.is_none() {
                        attempt.workspace_id = workspace_by_change.get(&attempt.change_id).cloned();
                    }
                    attempt.legacy_worktree_path = None;
                    attempt.legacy_allocation_receipt_id = None;
                }
                CommandOutcome::AttentionResolution(commit) => {
                    migrate_change_workspace(&mut commit.change)
                }
                CommandOutcome::Receipt(_) => {}
            }
        }
        for receipt in self.receipts.values_mut() {
            if receipt.state == ReceiptState::Prepared
                && (receipt.description.starts_with("allocate-worktree|")
                    || receipt.description.starts_with("openspec-new-change|"))
            {
                receipt.state = ReceiptState::Failed;
                receipt.result = Some(
                    "retired by single-Workspace authority migration; re-verify the Workspace"
                        .to_string(),
                );
            }
        }
    }

    #[cfg(test)]
    fn migrate_accept_effect_scope(&mut self) {
        let mut owners = BTreeMap::<ReceiptId, BTreeSet<(ProjectId, ChangeId)>>::new();
        for progress in self.accept_progress.values() {
            for receipt_id in progress
                .steps
                .iter()
                .filter_map(|step| step.receipt_id.as_ref())
            {
                owners
                    .entry(receipt_id.clone())
                    .or_default()
                    .insert((progress.project_id.clone(), progress.change_id.clone()));
            }
        }
        for (receipt_id, candidates) in owners {
            let Some(receipt) = self.receipts.get_mut(&receipt_id) else {
                continue;
            };
            if receipt.change_id.is_some() || candidates.len() != 1 {
                continue;
            }
            let Some((project_id, change_id)) = candidates.into_iter().next() else {
                continue;
            };
            if receipt.project_id == project_id {
                receipt.change_id = Some(change_id);
            }
        }
        for outcome in self.command_outcomes.values_mut() {
            if let CommandOutcome::Receipt(receipt) = outcome
                && let Some(stored) = self.receipts.get(&receipt.id)
            {
                *receipt = stored.clone();
            }
        }
    }

    pub fn changes(&self) -> impl Iterator<Item = &ChangeRecord> {
        self.changes.values()
    }

    pub fn changes_for_project(&self, project_id: &ProjectId) -> Vec<ChangeRecord> {
        self.changes
            .values()
            .filter(|change| &change.project_id == project_id)
            .cloned()
            .collect()
    }

    pub fn attempts_for_project(&self, project_id: &ProjectId) -> Vec<AttemptRecord> {
        self.attempts
            .values()
            .filter(|attempt| &attempt.project_id == project_id)
            .cloned()
            .collect()
    }

    pub fn rebind_project_worktree_paths(
        &mut self,
        project_id: &ProjectId,
        old_source: &Path,
        new_source: &Path,
    ) -> Result<usize, AuthorityError> {
        let _ = (project_id, old_source, new_source);
        Ok(0)
    }

    pub fn attempt(&self, attempt_id: &AttemptId) -> Option<AttemptRecord> {
        self.attempts.get(attempt_id).cloned()
    }
}
