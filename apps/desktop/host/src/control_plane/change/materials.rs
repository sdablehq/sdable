use super::*;
use sdable_core::error::ErrorInput;
use std::{collections::BTreeSet, sync::Arc};
type Entry = Arc<parking_lot::Mutex<Option<PathBuf>>>;
#[derive(Default)]
pub(super) struct ProjectMaterials(Mutex<BTreeMap<ProjectId, Entry>>);
pub(crate) struct RetainedImage {
    reference: String,
    _lease: parking_lot::ArcMutexGuard<parking_lot::RawMutex, Option<PathBuf>>,
}
impl std::ops::Deref for RetainedImage {
    type Target = str;
    fn deref(&self) -> &str {
        &self.reference
    }
}
impl ProjectMaterials {
    pub(super) fn register(&self, project: &ProjectId, path: PathBuf) -> Result<(), ErrorInput> {
        let mut entries = self
            .0
            .lock()
            .map_err(|_| "Materials registry lock poisoned")?;
        if entries.contains_key(project) {
            return Err("Project materials already open".into());
        }
        if !path.is_dir() {
            return Err("Project materials directory is missing".into());
        }
        entries.insert(
            project.clone(),
            Arc::new(parking_lot::Mutex::new(Some(path))),
        );
        Ok(())
    }
    fn entry(&self, project: &ProjectId) -> Result<Entry, ErrorInput> {
        self.0
            .lock()
            .map_err(|_| "Materials registry lock poisoned")?
            .get(project)
            .cloned()
            .ok_or_else(|| "Project materials are not open".into())
    }
    fn lock(
        &self,
        project: &ProjectId,
    ) -> Result<parking_lot::ArcMutexGuard<parking_lot::RawMutex, Option<PathBuf>>, ErrorInput>
    {
        let guard = self.entry(project)?.lock_arc();
        if guard.is_none() {
            return Err("Project materials are closed".into());
        }
        Ok(guard)
    }
    pub(super) fn remove(&self, project: &ProjectId) -> Result<(), ErrorInput> {
        let entry = self
            .0
            .lock()
            .map_err(|_| "Materials registry lock poisoned")?
            .remove(project);
        if let Some(entry) = entry {
            entry.lock().take();
        }
        Ok(())
    }
}
impl ChangeController {
    pub(crate) fn image_resources(&self, project: &ProjectId) -> Result<PathBuf, ErrorInput> {
        Ok(self
            .resources
            .lock(project)?
            .as_ref()
            .expect("open materials")
            .clone())
    }
    pub(crate) fn retain_image(
        &self,
        project: &ProjectId,
        original: &str,
    ) -> Result<RetainedImage, ErrorInput> {
        let lease = self.resources.lock(project)?;
        let root = lease.as_ref().expect("open materials");
        if !root.is_dir() {
            return Err("Project materials disappeared".into());
        }
        let reference = sdable_core::evidence::resources::retain(root, original)?;
        Ok(RetainedImage {
            reference,
            _lease: lease,
        })
    }
    pub(crate) fn collect_materials(
        &self,
        project: &ProjectId,
        change: &ChangeId,
    ) -> Result<(), ErrorInput> {
        let lease = self.resources.lock(project)?;
        let root = lease.as_ref().expect("open materials");
        let references = self
            .authority
            .read_owned(project, |authority| {
                authority
                    .retained_image_references(project, change)
                    .map_err(ErrorInput::from)
            })?;
        collect_unreferenced(root, &references)
    }
}
fn collect_unreferenced(
    root: &std::path::Path,
    references: &BTreeSet<String>,
) -> Result<(), ErrorInput> {
    let retained = references
        .iter()
        .filter_map(|value| value.strip_prefix("sdable-image-v1:"))
        .filter_map(|value| value.split_once(':'))
        .map(|(digest, _)| format!("{digest}.image"))
        .collect::<BTreeSet<_>>();
    for entry in std::fs::read_dir(root).map_err(ErrorInput::from)? {
        let entry = entry.map_err(ErrorInput::from)?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.len() != 70
            || !name.ends_with(".image")
            || !name
                .as_bytes()
                .get(..64)
                .is_some_and(|prefix| prefix.iter().all(u8::is_ascii_hexdigit))
            || retained.contains(&name)
        {
            continue;
        }
        if !entry.file_type().map_err(ErrorInput::from)?.is_file() {
            return Err("Unexpected immutable image entry".into());
        }
        std::fs::remove_file(entry.path()).map_err(ErrorInput::from)?;
    }
    std::fs::File::open(root)
        .and_then(|file| file.sync_all())
        .map_err(ErrorInput::from)
}
#[cfg(test)]
mod tests;
