use super::*;
use crate::authority::{Revision, WorkspaceId};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkspacePreparationBasis {
    pub workspace_id: WorkspaceId,
    pub revision: Revision,
}

fn required_basis<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<WorkspacePreparationBasis>, D::Error> {
    Option::deserialize(deserializer)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WorkspacePreparationStatus {
    Running,
    Succeeded,
    Failed,
    Skipped,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspacePreparation {
    pub project_id: ProjectId,
    pub attempt_id: AttemptId,
    pub workspace: PathBuf,
    #[serde(deserialize_with = "required_basis")]
    pub workspace_basis: Option<WorkspacePreparationBasis>,
    pub command: String,
    pub node_basis: String,
    pub status: WorkspacePreparationStatus,
    pub started_at_ms: u64,
    pub finished_at_ms: Option<u64>,
    pub exit_code: Option<i32>,
    pub output: String,
    pub output_truncated: bool,
    pub error: Option<String>,
    #[serde(default)]
    pub diagnostic: Option<serde_json::Value>,
    pub run_count: u32,
}

impl RuntimeStore {
    pub fn workspace_command(&self, project: &ProjectId) -> String {
        self.workspace_commands
            .get(project)
            .cloned()
            .unwrap_or_default()
    }

    pub fn set_workspace_command(
        &mut self,
        project: ProjectId,
        command: String,
    ) -> Result<(), String> {
        if command.len() > 32 * 1024 || command.contains('\0') {
            return Err("Workspace preparation command is invalid or exceeds 32 KiB".into());
        }
        let normalized = if command.trim().is_empty() {
            ""
        } else {
            &command
        };
        if self.workspace_command(&project) != normalized {
            self.setup_qualifications
                .retain(|_, qualification| qualification.project_id != project);
        }
        if command.trim().is_empty() {
            self.workspace_commands.remove(&project);
        } else {
            self.workspace_commands.insert(project, command);
        }
        Ok(())
    }

    pub fn workspace_preparations(&self, project: &ProjectId) -> Vec<WorkspacePreparation> {
        let mut runs = self
            .workspace_preparations
            .values()
            .chain(self.workspace_preparation_history.iter())
            .filter(|run| &run.project_id == project)
            .cloned()
            .collect::<Vec<_>>();
        runs.sort_by_key(|run| std::cmp::Reverse(run.started_at_ms));
        runs
    }

    pub fn workspace_preparation(&self, attempt: &AttemptId) -> Option<WorkspacePreparation> {
        self.workspace_preparations.get(attempt).cloned()
    }

    pub fn begin_workspace_preparation(
        &mut self,
        project: &ProjectId,
        attempt: &AttemptId,
        workspace: &Path,
        basis: &WorkspacePreparationBasis,
        node_basis: String,
        now: u64,
    ) -> Result<Option<WorkspacePreparation>, String> {
        self.begin_workspace_preparation_with_command(
            project, attempt, workspace, basis, node_basis, now, None,
        )
    }

    pub fn workspace_preparation_command_for(
        &self,
        project: &ProjectId,
        attempt: &AttemptId,
        basis: &WorkspacePreparationBasis,
        accepted_command: Option<&str>,
    ) -> String {
        let retry = self
            .workspace_preparations
            .get(attempt)
            .is_some_and(|prior| {
                prior.workspace_basis.as_ref() == Some(basis)
                    && prior.status == WorkspacePreparationStatus::Failed
            });
        if retry {
            self.workspace_command(project)
        } else {
            accepted_command
                .map(str::to_owned)
                .unwrap_or_else(|| self.workspace_command(project))
        }
    }

    pub fn begin_workspace_preparation_with_command(
        &mut self,
        project: &ProjectId,
        attempt: &AttemptId,
        workspace: &Path,
        basis: &WorkspacePreparationBasis,
        node_basis: String,
        now: u64,
        accepted_command: Option<String>,
    ) -> Result<Option<WorkspacePreparation>, String> {
        let prior = self.workspace_preparations.get(attempt).cloned();
        let same_basis = prior
            .as_ref()
            .is_some_and(|run| run.workspace_basis.as_ref() == Some(basis));
        if let Some(prior) = &prior {
            if &prior.project_id != project || prior.workspace != workspace {
                return Err("Workspace preparation binding mismatch".into());
            }
            match prior.status {
                WorkspacePreparationStatus::Succeeded | WorkspacePreparationStatus::Skipped => {
                    if same_basis {
                        return Ok(None);
                    }
                }
                WorkspacePreparationStatus::Running => {
                    return Err("Workspace preparation is already running".into());
                }
                WorkspacePreparationStatus::Failed => {}
            }
        }
        let command = self.workspace_preparation_command_for(
            project,
            attempt,
            basis,
            accepted_command.as_deref(),
        );
        if command.len() > 32 * 1024 || command.contains('\0') {
            return Err("Workspace preparation command is invalid or exceeds 32 KiB".into());
        }
        let command = if command.trim().is_empty() {
            String::new()
        } else {
            command
        };
        let skipped = command.is_empty();
        let run = WorkspacePreparation {
            project_id: project.clone(),
            attempt_id: attempt.clone(),
            workspace: workspace.to_path_buf(),
            workspace_basis: Some(basis.clone()),
            command,
            node_basis,
            status: if skipped {
                WorkspacePreparationStatus::Skipped
            } else {
                WorkspacePreparationStatus::Running
            },
            started_at_ms: now,
            finished_at_ms: skipped.then_some(now),
            exit_code: None,
            output: String::new(),
            output_truncated: false,
            error: None,
            diagnostic: None,
            run_count: prior.as_ref().map_or(Ok(1), |run| {
                run.run_count
                    .checked_add(1)
                    .ok_or("Workspace preparation run count exhausted")
            })?,
        };
        if let Some(prior) = prior {
            self.workspace_preparation_history.push(prior);
        }
        self.workspace_preparations
            .insert(attempt.clone(), run.clone());
        Ok(Some(run))
    }

    pub fn finish_workspace_preparation(
        &mut self,
        run: WorkspacePreparation,
    ) -> Result<(), String> {
        let current = self
            .workspace_preparations
            .get(&run.attempt_id)
            .ok_or("Workspace preparation was not started")?;
        if current.status != WorkspacePreparationStatus::Running
            || current.run_count != run.run_count
            || current.workspace_basis != run.workspace_basis
            || current.workspace != run.workspace
            || current.project_id != run.project_id
            || current.command != run.command
            || !matches!(
                run.status,
                WorkspacePreparationStatus::Succeeded | WorkspacePreparationStatus::Failed
            )
        {
            return Err("Workspace preparation receipt is stale".into());
        }
        self.workspace_preparations
            .insert(run.attempt_id.clone(), run);
        Ok(())
    }

    pub(super) fn reconcile_workspace_preparations(&mut self) -> usize {
        let mut count = 0;
        for run in self.workspace_preparations.values_mut() {
            if run.status == WorkspacePreparationStatus::Running {
                run.status = WorkspacePreparationStatus::Failed;
                run.error = Some(
                    "Host restarted during Workspace preparation; resume the Change to retry"
                        .into(),
                );
                count += 1;
            }
        }
        count
    }
}

#[cfg(test)]
#[path = "workspace_preparation/tests.rs"]
mod tests;
