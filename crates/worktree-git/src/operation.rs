use super::*;
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum GitWorktreeOperation {
    None,
    Rebase {
        branch: String,
        original_head: String,
        onto: String,
    },
    Merge,
    CherryPick,
    Revert,
    ApplyPatch,
    Bisect,
    Sequencer,
}

impl GitWorktreeOperation {
    pub fn name(&self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Rebase { .. } => "rebase",
            Self::Merge => "merge",
            Self::CherryPick => "cherry-pick",
            Self::Revert => "revert",
            Self::ApplyPatch => "am",
            Self::Bisect => "bisect",
            Self::Sequencer => "sequencer",
        }
    }
}

fn exists(path: &Path) -> std::io::Result<bool> {
    path.try_exists()
}

fn required_state<E>(path: &Path) -> Result<String, Error<E>> {
    let value = fs::read_to_string(path)?;
    let value = value.trim();
    if value.is_empty() {
        return Err(Error::ReadFailed(format!(
            "Git operation state is empty: {}",
            path.display()
        )));
    }
    Ok(value.to_owned())
}

pub fn observe_operation_at<E>(git_dir: &Path) -> Result<GitWorktreeOperation, Error<E>> {
    for directory in ["rebase-merge", "rebase-apply"] {
        let state = git_dir.join(directory);
        if exists(&state)? {
            if directory == "rebase-apply" && exists(&state.join("applying"))? {
                return Ok(GitWorktreeOperation::ApplyPatch);
            }
            return Ok(GitWorktreeOperation::Rebase {
                branch: required_state(&state.join("head-name"))?,
                original_head: required_state(&state.join("orig-head"))?,
                onto: required_state(&state.join("onto"))?,
            });
        }
    }
    for (marker, operation) in [
        ("MERGE_HEAD", GitWorktreeOperation::Merge),
        ("MERGE_AUTOSTASH", GitWorktreeOperation::Merge),
        ("CHERRY_PICK_HEAD", GitWorktreeOperation::CherryPick),
        ("REVERT_HEAD", GitWorktreeOperation::Revert),
        ("BISECT_START", GitWorktreeOperation::Bisect),
        ("sequencer", GitWorktreeOperation::Sequencer),
    ] {
        if exists(&git_dir.join(marker))? {
            return Ok(operation);
        }
    }
    Ok(GitWorktreeOperation::None)
}
