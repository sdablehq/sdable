use super::*;
use worktree_git::objects;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct HistoryCommit {
    commit: String,
    summary: String,
    current: bool,
    observed: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct History {
    ref_name: String,
    observation_commit: String,
    current_commit: String,
    dirty: bool,
    observation_reachable: bool,
    commits_ahead: Option<u32>,
    truncated: bool,
    commits: Vec<HistoryCommit>,
}

impl GitSession {
    pub(crate) fn history(
        &self,
        source: &Path,
        reference: &str,
        observed: &str,
    ) -> Result<History, GitMaterialError> {
        self.history_inner(source, reference, observed)
            .map_err(GitMaterialError::classified)
    }

    fn history_inner(
        &self,
        source: &Path,
        reference: &str,
        observed: &str,
    ) -> Result<History, GitMaterialError> {
        let operation = self.read();
        let runner = worktree::Runner(&operation);
        let current = operation.resolve_ref_or_unborn(source, reference)?;
        let reachable = if current == UNBORN_HEAD || observed == UNBORN_HEAD {
            current == observed
        } else {
            operation.is_ancestor(source, observed, &current)?
        };
        let ahead = if current == observed {
            Some(0)
        } else if reachable {
            Some(objects::commit_count(&runner, source, observed, &current)?)
        } else {
            None
        };
        let mut commits = Vec::new();
        let mut found = current == UNBORN_HEAD && observed == UNBORN_HEAD;
        let mut truncated = false;
        if current != UNBORN_HEAD {
            for (commit, summary) in objects::summaries(&runner, source, &current, 51)? {
                if commits.len() == 50 {
                    truncated = true;
                    break;
                }
                found = commit == observed;
                commits.push(HistoryCommit {
                    current: commit == current,
                    commit,
                    summary,
                    observed: found,
                });
                if found {
                    break;
                }
            }
        }
        if !found && observed != UNBORN_HEAD {
            operation.verify_exact_commit(source, observed)?;
            commits.push(HistoryCommit {
                commit: observed.into(),
                summary: objects::summary(&runner, source, observed)?,
                current: observed == current,
                observed: true,
            });
        }
        let dirty = operation.observe(source)?.dirty();
        let latest = operation.resolve_ref_or_unborn(source, reference)?;
        GitMaterialError::check_material_basis(
            &current,
            &latest,
            "The target ref changed while reading Git history",
        )?;
        Ok(History {
            ref_name: reference.into(),
            observation_commit: observed.into(),
            current_commit: current,
            dirty,
            observation_reachable: reachable,
            commits_ahead: ahead,
            truncated,
            commits,
        })
    }
}
