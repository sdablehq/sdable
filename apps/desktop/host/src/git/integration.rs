use super::*;

impl Operation {
    pub(super) fn fast_forward_managed_branch(
        &self,
        source_path: &Path,
        branch: &str,
        destination_ref: &str,
        expected_parent: &str,
        expected_candidate: &str,
        issued: &mut bool,
    ) -> Result<String, GitMaterialError> {
        if branch.trim().is_empty() {
            return Err(GitMaterialError::ReadFailed(
                "managed branch cannot be empty".to_string(),
            ));
        }
        let observation = self.observe_settled_checkout(source_path)?;
        let checked_out_branch = observation.branch.as_deref();
        if checked_out_branch
            .filter(|checked_out| {
                destination_ref == "HEAD"
                    || destination_ref == *checked_out
                    || destination_ref == format!("refs/heads/{checked_out}")
            })
            .is_none()
        {
            return Err(GitMaterialError::ReadFailed(
                "destination ref is not the checked-out branch".to_string(),
            ));
        }
        if observation.dirty() {
            return Err(GitMaterialError::DirtySource(observation));
        }
        let actual_parent = observation.head.as_deref().unwrap_or(UNBORN_HEAD);
        if actual_parent != expected_parent {
            return Err(GitMaterialError::BasisChanged(format!(
                "destination head changed before integration: expected {expected_parent}, actual {actual_parent}"
            )));
        }
        let managed_head = self.resolve_ref(source_path, branch)?;
        if managed_head != expected_candidate {
            return Err(GitMaterialError::BasisChanged(format!(
                "managed Candidate changed before integration: expected {expected_candidate}, actual {managed_head}"
            )));
        }
        if !self.candidate_contains_destination(
            source_path,
            expected_parent,
            Some(expected_candidate),
        )? {
            return Err(GitMaterialError::ReadFailed(
                "destination is not contained by the exact Ready Candidate".to_string(),
            ));
        }
        let merge = self.run_git_on_dispatch(
            source_path,
            &["merge", "--ff-only", expected_candidate],
            || *issued = true,
        );
        if let Err(error) = merge {
            if crate::control_plane::process::confirms_no_start(&ErrorInput::source(error.clone()))
            {
                *issued = false;
            }
            return Err(error);
        }
        let after = self.observe_settled_checkout(source_path)?;
        let after_branch = after.branch.as_deref();
        if after_branch
            .filter(|checked_out| {
                destination_ref == "HEAD"
                    || destination_ref == *checked_out
                    || destination_ref == format!("refs/heads/{checked_out}")
            })
            .is_none()
            || after.dirty()
            || after.head.as_deref() != Some(expected_candidate)
        {
            return Err(GitMaterialError::ReadFailed(
                "destination did not settle on the exact Candidate cleanly".to_string(),
            ));
        }
        Ok(expected_candidate.to_string())
    }
}

#[cfg(test)]
pub(super) mod tests;
