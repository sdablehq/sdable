use super::*;

/// Observations do not grant ownership. In particular, a path may have been
/// created by a concurrent writer and a missing path can still be registered.
#[derive(Debug)]
pub struct SiteObservation {
    pub path: PathBuf,
    pub present: Result<bool>,
    pub registration: Result<Option<Site>>,
}

#[derive(Debug)]
pub struct WorktreeObservation {
    pub common: PathBuf,
    pub target: SiteObservation,
    pub previous: Option<SiteObservation>,
    pub expected_head: Option<String>,
    pub references: BTreeMap<String, Result<Option<String>>>,
}

impl Repository {
    fn observe_site_location(&self, path: &Path) -> SiteObservation {
        SiteObservation {
            path: path.to_owned(),
            present: crate::entry(path)
                .map(|entry| entry.is_some())
                .map_err(Failure::from),
            registration: self.site_at(path),
        }
    }

    /// Enter only at the write boundary or after another confirmed effect.
    /// Each probe is independent so a failed Git read cannot hide a directory.
    pub(in crate::recovery) fn observe_site_change<T>(
        &self,
        stage: &'static str,
        target: &Path,
        previous: Option<&Path>,
        expected_head: Option<&str>,
        refs: &[&str],
        apply: impl FnOnce() -> Result<T>,
    ) -> Result<T> {
        apply().map_err(|cause| Failure::Worktree {
            stage,
            observation: Box::new(WorktreeObservation {
                common: self.common().to_owned(),
                target: self.observe_site_location(target),
                previous: previous.map(|path| self.observe_site_location(path)),
                expected_head: expected_head.map(str::to_owned),
                references: refs
                    .iter()
                    .map(|&name| (name.to_owned(), self.recovery_ref(name)))
                    .collect(),
            }),
            cause: Box::new(cause),
        })
    }
}
