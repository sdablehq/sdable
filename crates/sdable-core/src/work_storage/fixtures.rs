use super::*;
use super::{
    records::TABLES,
    sql::{
        RowLayout, gate_rows, persist_gate_results, persist_rows, project_identity, read_rows_with,
        transaction,
    },
};

fn row_layout(db: &Connection) -> Result<RowLayout, ErrorInput> {
    let version: i64 = db.pragma_query_value(None, "user_version", |r| r.get(0))?;
    Ok(match version {
        v if v == crate::project_storage::PROJECT_LAYOUT_VERSION => RowLayout::ProjectOwner,
        48.. => RowLayout::ProjectOwner,
        47 => RowLayout::RoundOwner,
        _ => RowLayout::Historical,
    })
}

pub(crate) fn read_fixture_domains(
    db: &Connection,
    project: &ProjectId,
    scope: &RecordSelection,
) -> Result<FixtureDomains, ErrorInput> {
    transaction(db)?;
    project_identity(project)?;
    crate::project_storage::validate_owner(db, project).map_err(ErrorInput::from)?;
    let layout = row_layout(db)?;
    let rows = read_rows_with(db, project, scope, false, TABLES, layout)?;
    let mut work = FixtureDomains::default();
    for row in rows.values() {
        work.decode_row(project, row)?;
    }
    work.gates.results = gate_rows(db, project, scope, layout)?
        .into_iter()
        .map(|(_, value)| value)
        .collect();
    if work.encoded(project, scope)? != rows {
        return Err("Fixture record indexed identity differs from its object".into());
    }
    Ok(work)
}

pub(crate) fn write_fixture_domains(
    db: &Connection,
    project: &ProjectId,
    scope: &RecordSelection,
    before: &FixtureDomains,
    after: &FixtureDomains,
) -> Result<Vec<WorkChange>, ErrorInput> {
    transaction(db)?;
    project_identity(project)?;
    crate::project_storage::validate_owner(db, project).map_err(ErrorInput::from)?;
    let layout = row_layout(db)?;
    let before_rows = before.encoded(project, scope)?;
    let after_rows = after.encoded(project, scope)?;
    if read_rows_with(db, project, scope, false, TABLES, layout)? != before_rows {
        return Err("Work state changed or was not fully loaded for this scope".into());
    }
    if !matches!(
        scope,
        RecordSelection::Project | RecordSelection::GateConfiguration
    ) && before.gates.gates != after.gates.gates
    {
        return Err("Gate configuration changes require explicit Project scope".into());
    }
    let current_gates = gate_rows(db, project, scope, layout)?;
    if current_gates
        .iter()
        .map(|(_, result)| result)
        .ne(before.gates.results.iter())
    {
        return Err("Gate result sequence changed before commit".into());
    }
    let mut changes = persist_rows(db, project, &before_rows, &after_rows, layout)?;
    persist_gate_results(
        db,
        project,
        &current_gates,
        &after.gates.results,
        &mut changes,
        layout,
    )?;
    Ok(changes)
}
