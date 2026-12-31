use super::*;

impl AuthorityStore {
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
