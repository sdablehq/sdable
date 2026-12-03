use super::records::TABLES;
#[cfg(test)]
use super::{ErrorInput, ProjectId, records::ROUND_TABLES};
#[cfg(test)]
use rusqlite::Connection;

#[cfg(test)]
pub(crate) fn scope_round_rows(
    db: &Connection,
    source: Option<&ProjectId>,
) -> Result<(), ErrorInput> {
    validate_rows(
        db,
        source,
        ROUND_TABLES
            .iter()
            .copied()
            .chain(["work_round_workflows", "work_round_blockers"]),
    )?;
    rebuild_record_tables(db, ROUND_TABLES)?;
    db.execute_batch(include_str!("project_round_owner.sql"))?;
    Ok(())
}

#[cfg(test)]
pub(crate) fn scope_remaining_rows(
    db: &Connection,
    source: Option<&ProjectId>,
) -> Result<(), ErrorInput> {
    let tables = TABLES
        .iter()
        .copied()
        .filter(|table| !ROUND_TABLES.contains(table))
        .chain(["work_ready_requests"])
        .collect::<Vec<_>>();
    validate_rows(
        db,
        source,
        tables
            .iter()
            .copied()
            .chain(["work_gate_results", "work_gate_sequence"]),
    )?;
    rebuild_record_tables(db, &tables)?;
    db.execute_batch(include_str!("project_work_owner.sql"))?;
    Ok(())
}

pub(crate) fn is_work_table(table: &str) -> bool {
    TABLES.contains(&table)
        || matches!(
            table,
            "work_ready_requests"
                | "work_gate_results"
                | "work_gate_sequence"
                | "work_round_workflows"
                | "work_round_blockers"
        )
}

#[cfg(test)]
fn validate_rows<'a>(
    db: &Connection,
    source: Option<&ProjectId>,
    tables: impl Iterator<Item = &'a str>,
) -> Result<(), ErrorInput> {
    if let Some(project) = source {
        for table in tables {
            let foreign: bool = db.query_row(
                &format!("SELECT EXISTS(SELECT 1 FROM {table} WHERE project_id IS NOT ?1)"),
                [project.as_str()],
                |row| row.get(0),
            )?;
            if foreign {
                return Err(ErrorInput::message(format!(
                    "Work table {table} contains another Project"
                )));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
fn rebuild_record_tables(db: &Connection, tables: &[&str]) -> Result<(), ErrorInput> {
    for table in tables {
        db.execute_batch(&format!(
            "CREATE TABLE next_{table} (
                id TEXT NOT NULL CHECK(length(id)>0),
                change_id TEXT,
                action_id TEXT,
                session_id TEXT,
                record_json TEXT NOT NULL CHECK(json_valid(record_json)),
                PRIMARY KEY(id)
             ) STRICT;
             INSERT INTO next_{table} SELECT id,change_id,action_id,session_id,record_json FROM {table};
             DROP TABLE {table};
             ALTER TABLE next_{table} RENAME TO {table};
             CREATE INDEX {table}_change ON {table}(change_id,id);
             CREATE INDEX {table}_action ON {table}(action_id,id);
             CREATE INDEX {table}_session ON {table}(session_id,id);"
        ))?;
    }
    Ok(())
}
