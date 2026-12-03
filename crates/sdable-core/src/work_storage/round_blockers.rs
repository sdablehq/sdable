use crate::{
    authority::ChangeId,
    error::ErrorInput,
    work_round::{RuntimeWorkRoundBlocker, WorkRoundBlocker, WorkRoundBlockerScope},
};
use rusqlite::{Connection, OptionalExtension, params};

pub(crate) const PENDING_SUMMARY_SQL: &str = "(SELECT json_object(
    'count', count(*) OVER (),
    'firstId', b.id,
    'firstTitle', json_extract(b.record_json, '$.content.title'),
    'workerSessionId', r.session_id)
    FROM work_round_blockers b
    WHERE b.change_id=r.change_id AND b.attempt_id=r.attempt_id AND b.round_id=r.id
        AND b.decision_command_id IS NULL
    ORDER BY b.report_id,b.ordinal LIMIT 1)";

#[cfg(test)]
pub(crate) const SCHEMA: &str = "
CREATE TABLE work_round_blockers (
    project_id TEXT NOT NULL,
    id TEXT NOT NULL,
    change_id TEXT NOT NULL REFERENCES changes(id) ON DELETE CASCADE,
    attempt_id TEXT NOT NULL,
    round_id TEXT NOT NULL,
    report_id TEXT NOT NULL,
    ordinal INTEGER NOT NULL CHECK (ordinal >= 0),
    record_json TEXT CHECK (record_json IS NULL OR json_valid(record_json)),
    decision_command_id TEXT,
    PRIMARY KEY(id),
    UNIQUE(project_id, round_id, report_id, ordinal),
    UNIQUE(project_id, decision_command_id)
) STRICT;
CREATE INDEX work_round_blockers_round ON work_round_blockers(project_id, change_id, attempt_id, round_id, report_id, ordinal);
";

pub(crate) fn insert(
    db: &Connection,
    report: &str,
    ordinal: u32,
    item: &WorkRoundBlocker,
) -> Result<(), ErrorInput> {
    let scope = &item.scope;
    db.execute(
        "INSERT INTO work_round_blockers(id,change_id,attempt_id,round_id,report_id,ordinal,record_json)
         VALUES(?1,?2,?3,?4,?5,?6,?7)",
        params![
            item.id, scope.change_id.as_str(), scope.attempt_id.as_str(), scope.round_id,
            report, ordinal, serde_json::to_string(item)?
        ],
    )?;
    Ok(())
}

pub(crate) fn list(
    db: &Connection,
    scope: &WorkRoundBlockerScope,
    report: Option<&str>,
) -> Result<Vec<WorkRoundBlocker>, ErrorInput> {
    let mut rows = db.prepare(
        "SELECT record_json FROM work_round_blockers
         WHERE change_id=?1 AND attempt_id=?2 AND round_id=?3 AND (?4 IS NULL OR report_id=?4)
         ORDER BY report_id, ordinal",
    )?;
    let items = rows.query_map(
        params![
            scope.change_id.as_str(),
            scope.attempt_id.as_str(),
            scope.round_id,
            report
        ],
        |row| row.get::<_, String>(0),
    )?;
    items.map(|row| Ok(serde_json::from_str(&row?)?)).collect()
}

pub(crate) fn list_runtime(
    db: &Connection,
    change: &ChangeId,
) -> Result<Vec<RuntimeWorkRoundBlocker>, ErrorInput> {
    let mut statement = db.prepare(
        "SELECT b.record_json, t.started_at_ms,
                b.decision_command_id IS NULL
         FROM work_round_blockers b
         LEFT JOIN turns t ON t.id=json_extract(b.record_json,'$.originTurnId')
         WHERE b.change_id=?1
         ORDER BY t.started_at_ms DESC, b.rowid DESC",
    )?;
    let rows = statement.query_map([change.as_str()], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, Option<i64>>(1)?,
            row.get(2)?,
        ))
    })?;
    rows.map(|row| {
        let (record, turn_started_at_ms, actionable) = row?;
        Ok(RuntimeWorkRoundBlocker {
            item: serde_json::from_str(&record)?,
            turn_started_at_ms: turn_started_at_ms
                .map(u64::try_from)
                .transpose()
                .map_err(ErrorInput::source)?,
            actionable,
        })
    })
    .collect()
}

pub(crate) fn read(db: &Connection, id: &str) -> Result<Option<WorkRoundBlocker>, ErrorInput> {
    let row: Option<String> = db
        .query_row(
            "SELECT record_json FROM work_round_blockers WHERE id=?1",
            [id],
            |row| row.get(0),
        )
        .optional()?;
    row.map(|record| serde_json::from_str(&record).map_err(ErrorInput::from))
        .transpose()
}

pub(crate) fn by_command(
    db: &Connection,
    command: &str,
) -> Result<Option<WorkRoundBlocker>, ErrorInput> {
    let row: Option<String> = db
        .query_row(
            "SELECT record_json FROM work_round_blockers WHERE decision_command_id=?1",
            [command],
            |row| row.get(0),
        )
        .optional()?;
    row.map(|record| serde_json::from_str(&record).map_err(ErrorInput::from))
        .transpose()
}

pub(crate) fn save_decision(
    db: &Connection,
    item: &WorkRoundBlocker,
    command: &str,
) -> Result<(), ErrorInput> {
    db.execute(
        "UPDATE work_round_blockers SET record_json=?2,decision_command_id=?3 WHERE id=?1",
        params![item.id, serde_json::to_string(item)?, command],
    )?;
    Ok(())
}
