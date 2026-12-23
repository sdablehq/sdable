use super::{
    domains::DomainRecords,
    records::Rows,
    sql::{self, RowLayout},
    *,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecordSelection {
    #[cfg(any(test, feature = "test-support"))]
    Project,
    #[cfg(any(test, feature = "test-support"))]
    Actions,
    GateConfiguration,
    Change(ChangeId),
    Action(ActionExecutionId),
    Session(crate::session::SessionId),
}

fn read_domain_filtered<T: DomainRecords>(
    db: &Connection,
    project: &ProjectId,
    selection: &RecordSelection,
    verification: bool,
    tables: &[&'static str],
) -> Result<T, ErrorInput> {
    sql::transaction(db)?;
    sql::project_identity(project)?;
    crate::project_storage::validate_owner(db, project).map_err(ErrorInput::from)?;
    read_owned_domain_filtered(db, project, selection, verification, tables)
}

pub(crate) fn read_owned_domain_filtered<T: DomainRecords>(
    db: &Connection,
    project: &ProjectId,
    selection: &RecordSelection,
    verification: bool,
    tables: &[&'static str],
) -> Result<T, ErrorInput> {
    let rows = sql::read_rows_with(
        db,
        project,
        selection,
        verification,
        tables,
        RowLayout::ProjectOwner,
    )?;
    let mut result = T::default();
    for row in rows.values() {
        result.decode_row(project, row)?;
    }
    if result.gate_results().is_some() && !matches!(selection, RecordSelection::GateConfiguration) {
        let results = sql::gate_rows(db, project, selection, RowLayout::ProjectOwner)?;
        result.set_gate_results(results.into_iter().map(|(_, result)| result).collect());
    }
    let mut encoded = Rows::new();
    result.encode_into(&mut encoded, project, selection)?;
    if encoded != rows {
        return Err("Domain record indexed identity differs from its object".into());
    }
    Ok(result)
}

pub(crate) fn read_owned_changes_filtered<T: DomainRecords>(
    db: &Connection,
    project: &ProjectId,
    change_ids: &[ChangeId],
    verification: bool,
    tables: &[&'static str],
) -> Result<std::collections::BTreeMap<ChangeId, Option<T>>, ErrorInput> {
    sql::transaction(db)?;
    sql::project_identity(project)?;
    crate::project_storage::validate_owner(db, project).map_err(ErrorInput::from)?;
    let grouped = sql::read_rows_for_changes(db, change_ids, verification, tables)?;
    let mut result = std::collections::BTreeMap::new();
    for change in change_ids {
        let mut domain = T::default();
        let valid = match grouped.get(change) {
            None => true,
            Some(rows) => {
                let decoded = rows
                    .values()
                    .try_for_each(|row| domain.decode_row(project, row));
                if decoded.is_err() {
                    false
                } else {
                    let mut encoded = Rows::new();
                    let selection = RecordSelection::Change(change.clone());
                    domain
                        .encode_into(&mut encoded, project, &selection)
                        .is_ok()
                        && &encoded == rows
                }
            }
        };
        result.insert(change.clone(), valid.then_some(domain));
    }
    Ok(result)
}

pub(crate) fn read_domain<T: DomainRecords>(
    db: &Connection,
    project: &ProjectId,
    selection: &RecordSelection,
) -> Result<T, ErrorInput> {
    read_domain_filtered(db, project, selection, false, T::TABLES)
}

pub(crate) fn save_domain<T: DomainRecords>(
    db: &Connection,
    project: &ProjectId,
    selection: &RecordSelection,
    before: &T,
    after: &T,
) -> Result<Vec<WorkChange>, ErrorInput> {
    sql::transaction(db)?;
    let mut previous = Rows::new();
    let mut next = Rows::new();
    before.encode_into(&mut previous, project, selection)?;
    after.encode_into(&mut next, project, selection)?;
    let mut changes = sql::persist_rows(db, project, &previous, &next, RowLayout::ProjectOwner)?;
    if let (Some(previous), Some(next)) = (before.gate_results(), after.gate_results())
        && !matches!(selection, RecordSelection::GateConfiguration)
        && previous != next
    {
        let rows = sql::gate_rows(db, project, selection, RowLayout::ProjectOwner)?;
        if rows.iter().map(|(_, result)| result).ne(previous.iter()) {
            return Err("Gate result sequence changed before commit".into());
        }
        sql::persist_gate_results(
            db,
            project,
            &rows,
            next,
            &mut changes,
            RowLayout::ProjectOwner,
        )?;
    }
    Ok(changes)
}

pub(crate) trait DomainEdit: Sized {
    fn read(
        db: &Connection,
        project: &ProjectId,
        selection: &RecordSelection,
    ) -> Result<Self, ErrorInput>;
    fn save(
        &self,
        db: &Connection,
        project: &ProjectId,
        selection: &RecordSelection,
        before: &Self,
    ) -> Result<Vec<WorkChange>, ErrorInput>;
}
impl<T: DomainRecords> DomainEdit for T {
    fn read(
        db: &Connection,
        project: &ProjectId,
        selection: &RecordSelection,
    ) -> Result<Self, ErrorInput> {
        read_domain(db, project, selection)
    }
    fn save(
        &self,
        db: &Connection,
        project: &ProjectId,
        selection: &RecordSelection,
        before: &Self,
    ) -> Result<Vec<WorkChange>, ErrorInput> {
        save_domain(db, project, selection, before, self)
    }
}

macro_rules! edit_domains {
    ($(($domain:ident, $index:tt)),+) => {
        impl<$($domain: DomainRecords),+> DomainEdit for ($($domain,)+) {
            fn read(db: &Connection, project: &ProjectId, selection: &RecordSelection) -> Result<Self, ErrorInput> {
                Ok(($(read_domain::<$domain>(db, project, selection)?,)+))
            }
            fn save(&self, db: &Connection, project: &ProjectId, selection: &RecordSelection, before: &Self) -> Result<Vec<WorkChange>, ErrorInput> {
                let mut changes = Vec::new();
                $(changes.extend(save_domain(db, project, selection, &before.$index, &self.$index)?);)+
                Ok(changes)
            }
        }
    };
}
edit_domains!((A, 0), (B, 1));
edit_domains!((A, 0), (B, 1), (C, 2));
