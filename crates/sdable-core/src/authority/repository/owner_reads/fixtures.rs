#![cfg(any(test, feature = "test-support"))]
use super::*;
use crate::work_storage::{FixtureDomains, FixtureSelection};

impl AuthorityRepository {
    pub fn read_fixture_domains(
        &self,
        project: &ProjectId,
        selection: &FixtureSelection,
    ) -> Result<FixtureDomains, AuthorityError> {
        self.with_read_snapshot(|repository| {
            work_storage::read_fixture_domains(&repository.db, project, selection)
        })
        .map_err(error)
    }

    pub fn read_change_fixture(
        &self,
        project: &ProjectId,
        change: &ChangeId,
    ) -> Result<(AuthorityStore, FixtureDomains), AuthorityError> {
        self.with_read_snapshot(|repository| {
            let authority = repository.authority_for_change(project, change)?;
            let domains = repository
                .read_fixture_domains(project, &FixtureSelection::Change(change.clone()))?;
            let record = authority
                .changes
                .get(change)
                .ok_or_else(|| AuthorityError::ChangeNotFound(change.clone()))?;
            authority.human_decisions(record, &domains.actions)?;
            Ok((authority, domains))
        })
        .map_err(error)
    }

    pub fn seed_domains_for_test<T>(
        &mut self,
        project: &ProjectId,
        selection: &FixtureSelection,
        seed: impl FnOnce(&mut FixtureDomains) -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        let tx =
            self.begin_project_write(project, crate::project_storage::BeginWritePolicy::ORDINARY)?;
        let before = work_storage::read_fixture_domains(&tx, project, selection)?;
        let mut after = before.clone();
        let result = seed(&mut after)?;
        let changes =
            work_storage::write_fixture_domains(&tx, project, selection, &before, &after)?;
        crate::change_history::append_work_changes(&tx, project, &changes)?;
        tx.commit().map_err(ErrorInput::source)?;
        Ok(result)
    }

    pub fn seed_change_domains_for_test<T>(
        &mut self,
        project: &ProjectId,
        change: &ChangeId,
        commands: &[CommandId],
        references: &[ChangeId],
        seed: impl FnOnce(&mut AuthorityStore, &mut FixtureDomains) -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        let mut transaction = self.begin_change(project, change, commands, references)?;
        let selection = FixtureSelection::Change(change.clone());
        let before = work_storage::read_fixture_domains(&transaction.tx, project, &selection)?;
        let mut after = before.clone();
        let result = seed(&mut transaction, &mut after)?;
        let changes = work_storage::write_fixture_domains(
            &transaction.tx,
            project,
            &selection,
            &before,
            &after,
        )?;
        crate::change_history::append_work_changes(&transaction.tx, project, &changes)?;
        transaction.commit()?;
        Ok(result)
    }
}
