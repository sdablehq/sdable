use super::{AuthorityRepository, error};
use crate::{
    ProjectId,
    authority::{AuthorityError, ChangeId},
    material_references::collect_images,
};
use std::collections::BTreeSet;

impl AuthorityRepository {
    pub fn retained_image_references(
        &self,
        project: &ProjectId,
        cleanup: &ChangeId,
    ) -> Result<BTreeSet<String>, AuthorityError> {
        let tx = crate::project_storage::read_transaction(&self.db).map_err(error)?;
        self.verify_project_owner(project).map_err(error)?;
        let mut result = BTreeSet::new();
        crate::work_storage::collect_image_references(&tx, cleanup, &mut result).map_err(error)?;
        collect_images(
            &tx,
            "SELECT payload_json AS payload FROM change_history_events
             WHERE (change_id IS NULL OR change_id<>?1) AND project_id=?2",
            [cleanup.as_str(), project.as_str()],
            &mut result,
        )
        .map_err(error)?;
        tx.commit().map_err(error)?;
        Ok(result)
    }
}

#[cfg(test)]
mod tests;
