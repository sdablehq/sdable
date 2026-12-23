use super::*;
use crate::ProjectId;

impl<T: Clone + Serialize + DeserializeOwned> SqliteConfiguration<T> {
    pub(crate) fn project_projection<P: DeserializeOwned>(
        &self,
        project: &ProjectId,
        invalid_data: &'static str,
    ) -> Result<P> {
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
                            Ok(envelope::decode_projection(
                                bytes,
                                &self.identity,
                                invalid_data,
                            ))
                        },
                    )
                    .optional()
                    .map_err(sql_error);
                Ok(value.and_then(|row| row.unwrap_or(Err(StorageError::Missing))))
            },
        )
        .map_err(project_owner_error)??;
        self.check_generation()?;
        Ok(read)
    }
}
