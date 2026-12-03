use super::*;

pub(crate) struct GenerationScope {
    pub source: PathBuf,
    pub common: PathBuf,
    pub root: PathBuf,
}

impl GenerationScope {
    pub(crate) fn from_registered(
        git: &GitSession,
        source: &Path,
        owner: &str,
        request: &str,
        generation: &str,
    ) -> Result<Self, ErrorInput> {
        if owner.trim().is_empty() || request.trim().is_empty() {
            return Err(failure("Definition material owner or request is missing"));
        }
        crate::git::definition_workspace_id(generation).map_err(ErrorInput::source)?;
        let source = source.canonicalize().map_err(ErrorInput::from)?;
        let common = git
            .git_common_directory(&source)
            .map_err(ErrorInput::source)?;
        let root = source.join(".sdable/runtime/definition").join(generation);
        Ok(Self { source, common, root })
    }
}
