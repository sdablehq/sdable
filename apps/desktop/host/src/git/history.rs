use super::*;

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
        let current = operation.resolve_ref_or_unborn(source, reference)?;
        let reachable = if current == UNBORN_HEAD || observed == UNBORN_HEAD {
            current == observed
        } else {
            operation.is_ancestor(source, observed, &current)?
        };
        let ahead = if current == observed {
            Some(0)
        } else if reachable {
            let output = operation.run_git(
                source,
                &[
                    "rev-list",
                    "--count",
                    &format!("{observed}..{current}"),
                    "--",
                ],
            )?;
            Some(
                git_text(&output.stdout)?
                    .trim()
                    .parse::<u32>()
                    .map_err(|error| {
                        GitMaterialError::ReadFailed("invalid Git history count".into())
                            .with_cause(ErrorInput::source(error))
                    })?,
            )
        } else {
            None
        };
        let mut commits = Vec::new();
        let mut found = current == UNBORN_HEAD && observed == UNBORN_HEAD;
        let mut truncated = false;
        if current != UNBORN_HEAD {
            let output = operation.run_git(
                source,
                &[
                    "log",
                    "--no-ext-diff",
                    "--no-textconv",
                    "--format=%H%x00%s",
                    "--max-count=51",
                    &current,
                    "--",
                ],
            )?;
            for line in git_text(&output.stdout)?.lines() {
                if commits.len() == 50 {
                    truncated = true;
                    break;
                }
                let (commit, summary) = line.split_once('\0').ok_or_else(|| {
                    GitMaterialError::ReadFailed("invalid Git history record".into())
                })?;
                if !valid_oid(commit) {
                    return Err(GitMaterialError::ReadFailed(
                        "invalid history commit identity".into(),
                    ));
                }
                found = commit == observed;
                commits.push(HistoryCommit {
                    commit: commit.into(),
                    summary: summary.into(),
                    current: commit == current,
                    observed: found,
                });
                if found {
                    break;
                }
            }
        }
        if !found && observed != UNBORN_HEAD {
            operation.verify_exact_commit(source, observed)?;
            let output = operation.run_git(
                source,
                &[
                    "show",
                    "--no-ext-diff",
                    "--no-textconv",
                    "-s",
                    "--format=%s",
                    observed,
                ],
            )?;
            commits.push(HistoryCommit {
                commit: observed.into(),
                summary: git_text(&output.stdout)?.trim().into(),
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
