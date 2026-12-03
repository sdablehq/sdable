use super::*;
use crate::evidence::resources::collect_references;
use crate::{ProjectId, authority::ChangeId};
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
        crate::work_storage::collect_image_references(&tx, cleanup, &mut result)
            .map_err(error)?;
        collect_references(
            &tx,
            "change_history_events",
            "payload_json",
            Some(project),
            cleanup,
            &mut result,
        )
        .map_err(error)?;
        tx.commit().map_err(error)?;
        Ok(result)
    }
}

#[cfg(test)]
mod tests;
