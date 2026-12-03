use super::*;
use std::{
    collections::BTreeMap,
    sync::{
        Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::{SystemTime, UNIX_EPOCH},
};

pub(super) const DISPLAY_SNAPSHOT_TTL: Duration = Duration::from_secs(2);

pub(super) const DISPLAY_BASIS: &str = "workingTree";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum DisplaySource {
    FreshObservation,
    ReusedSnapshot,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DisplayObservation {
    pub observation: GitObservation,
    pub observed_at_ms: u64,
    pub repository: PathBuf,
    pub workspace: PathBuf,
    pub basis: &'static str,
    pub source: DisplaySource,
}

#[derive(Clone)]
struct Entry {
    common: PathBuf,
    workspace: PathBuf,
    observation: GitObservation,
    observed_at: Instant,
    observed_at_ms: u64,
}

pub(super) struct DisplaySnapshots {
    entries: Mutex<BTreeMap<PathBuf, Entry>>,
    write_epoch: AtomicU64,
    ttl: Duration,
}

impl Default for DisplaySnapshots {
    fn default() -> Self {
        Self {
            entries: Mutex::new(BTreeMap::new()),
            write_epoch: AtomicU64::new(0),
            ttl: DISPLAY_SNAPSHOT_TTL,
        }
    }
}

impl DisplaySnapshots {
    fn fresh(&self, workspace: &Path) -> Option<Entry> {
        let mut entries = self.entries.lock().ok()?;
        let entry = entries.get(workspace)?.clone();
        if entry.observed_at.elapsed() < self.ttl {
            return Some(entry);
        }
        entries.remove(workspace);
        None
    }

    fn epoch(&self) -> u64 {
        self.write_epoch.load(Ordering::Acquire)
    }

    fn store(
        &self,
        common: &Path,
        workspace: &Path,
        observation: GitObservation,
        observed_epoch: u64,
    ) -> Entry {
        let entry = Entry {
            common: common.to_owned(),
            workspace: workspace.to_owned(),
            observation,
            observed_at: Instant::now(),
            observed_at_ms: unix_millis(),
        };
        if let Ok(mut entries) = self.entries.lock() {
            if self.write_epoch.load(Ordering::Acquire) == observed_epoch {
                entries.insert(workspace.to_owned(), entry.clone());
            }
        }
        entry
    }

    pub(super) fn invalidate_repository(&self, common: &Path) {
        if let Ok(mut entries) = self.entries.lock() {
            self.write_epoch.fetch_add(1, Ordering::AcqRel);
            entries.retain(|_, entry| entry.common != common);
        }
    }

    pub(super) fn invalidate_workspace(&self, workspace: &Path) {
        let workspace = workspace
            .canonicalize()
            .unwrap_or_else(|_| workspace.to_path_buf());
        if let Ok(mut entries) = self.entries.lock() {
            self.write_epoch.fetch_add(1, Ordering::AcqRel);
            entries.remove(&workspace);
        }
    }

    pub(super) fn clear(&self) {
        if let Ok(mut entries) = self.entries.lock() {
            self.write_epoch.fetch_add(1, Ordering::AcqRel);
            entries.clear();
        }
    }

    #[cfg(test)]
    pub(super) fn with_ttl(ttl: Duration) -> Self {
        Self {
            entries: Mutex::new(BTreeMap::new()),
            write_epoch: AtomicU64::new(0),
            ttl,
        }
    }

}

impl Entry {
    fn project(&self, source: DisplaySource) -> DisplayObservation {
        DisplayObservation {
            observation: self.observation.clone(),
            observed_at_ms: self.observed_at_ms,
            repository: self.common.clone(),
            workspace: self.workspace.clone(),
            basis: DISPLAY_BASIS,
            source,
        }
    }
}

impl GitSession {
    pub(crate) fn observe_display(
        &self,
        source_path: &Path,
    ) -> Result<DisplayObservation, GitMaterialError> {
        let workspace = source_path
            .canonicalize()
            .unwrap_or_else(|_| source_path.to_path_buf());
        if let Some(entry) = self.git.display.fresh(&workspace) {
            return Ok(entry.project(DisplaySource::ReusedSnapshot));
        }
        let observed_epoch = self.git.display.epoch();
        let operation = self.with_operation("observe_display").read();
        let common = operation
            .git_common_directory(source_path)
            .map_err(GitMaterialError::classified)?;
        let observation = operation
            .observe(source_path)
            .map_err(GitMaterialError::classified)?;
        Ok(self
            .git
            .display
            .store(&common, &workspace, observation, observed_epoch)
            .project(DisplaySource::FreshObservation))
    }
}

fn unix_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |now| now.as_millis() as u64)
}

#[cfg(test)]
mod tests;
