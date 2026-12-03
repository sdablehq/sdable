use super::*;
use crate::ProjectId;
use crate::guide::{GuideDirectoryEntry, GuideStore};

impl SqliteConfiguration<GuideStore> {
    pub fn accepted_guide_directory(
        &self,
        project: &ProjectId,
    ) -> Result<Vec<GuideDirectoryEntry>> {
        self.check_generation()?;
        let read = crate::authority_storage::read_owned_expected(
            &self.path,
            project,
            self.file_identity,
            crate::authority_storage::READ_DEADLINE,
            |repository| {
                let value = repository
                    .db
                    .query_row(
                        "SELECT envelope FROM configuration_values WHERE kind = ?1",
                        [&self.identity.kind],
                        |row| {
                            let bytes = row.get_ref(0)?.as_blob()?;
                            Ok(envelope::guide_directory(bytes, &self.identity, project))
                        },
                    )
                    .optional()
                    .map_err(sql_error);
                Ok(value.and_then(|row| row.ok_or(StorageError::Missing)?))
            },
        )
        .map_err(project_owner_error)??;
        self.check_generation()?;
        Ok(read)
    }
}
