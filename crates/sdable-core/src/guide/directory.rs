use super::{GuideDirectoryEntry, GuideStatus, GuideStore, latest_accepted};
use crate::{ProjectId, configuration_storage::SqliteConfiguration, managed_storage::StorageError};
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GuideRevisionHeader {
    project_id: ProjectId,
    revision: u64,
    status: GuideStatus,
    title: String,
}

#[derive(Deserialize)]
struct GuideDirectoryProjection {
    #[serde(default)]
    records: BTreeMap<String, Vec<GuideRevisionHeader>>,
}

impl GuideDirectoryProjection {
    fn accepted(self, project: &ProjectId) -> Vec<GuideDirectoryEntry> {
        self.records
            .into_iter()
            .filter_map(|(id, versions)| {
                let head =
                    latest_accepted(versions.into_iter(), |head| (head.status, head.revision))?;
                (head.project_id == *project).then(|| GuideDirectoryEntry {
                    id,
                    title: head.title,
                })
            })
            .collect()
    }
}

impl SqliteConfiguration<GuideStore> {
    pub fn accepted_guide_directory(
        &self,
        project: &ProjectId,
    ) -> Result<Vec<GuideDirectoryEntry>, StorageError> {
        let directory: GuideDirectoryProjection =
            self.project_projection(project, "invalid Guide directory")?;
        Ok(directory.accepted(project))
    }
}
