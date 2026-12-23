use super::records::{self, Row, Rows, TABLES, json, parse};
use super::*;
use rusqlite::{OptionalExtension, params, params_from_iter};
use std::collections::BTreeSet;

fn error(value: impl Into<ErrorInput>) -> ErrorInput {
    value.into()
}
pub(super) fn transaction(db: &Connection) -> Result<(), ErrorInput> {
    if db.is_autocommit() {
        Err("Work storage requires the caller's SQL transaction".into())
    } else {
        Ok(())
    }
}
pub(super) fn project_identity(project: &ProjectId) -> Result<(), ErrorInput> {
    if project.as_str().is_empty() {
        Err("Work storage requires a nonempty Project identity".into())
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod command_query_tests {
    use super::*;

    thread_local! {
        static READ_TRACE: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
    }

    fn take_reads() -> Vec<String> {
        READ_TRACE.with_borrow_mut(std::mem::take)
    }

    #[test]
    fn action_and_round_readers_query_only_their_owner_tables() {
        let mut db = Connection::open_in_memory().unwrap();
        initialize_schema(&db).unwrap();
        let project: ProjectId = "p".to_string().into();
        crate::project_storage::bind_new_database_owner(&mut db, &project).unwrap();
        use rusqlite::trace::{TraceEvent, TraceEventCodes};
        db.trace_v2(
            TraceEventCodes::SQLITE_TRACE_PROFILE,
            Some(|event| {
                if let TraceEvent::Profile(statement, _) = event {
                    let sql = statement.sql();
                    if sql.trim_start().starts_with("SELECT ") {
                        READ_TRACE.with_borrow_mut(|trace| trace.push(sql.into_owned()));
                    }
                }
            }),
        );
        let tx = db.transaction().unwrap();
        let selection = RecordSelection::Change("change".to_string().into());
        let _ = take_reads();
        read_fixture_domains(&tx, &project, &selection).unwrap();
        let previous = take_reads();
        read_domain::<ActionStore>(&tx, &project, &selection).unwrap();
        let action = take_reads();
        read_domain::<crate::work_round::RoundStore>(&tx, &project, &selection).unwrap();
        let rounds = take_reads();
        eprintln!(
            "change-domain reads SELECT count: whole fixture={}, Action={}, WorkRound={}",
            previous.len(),
            action.len(),
            rounds.len(),
        );
        assert_eq!((previous.len(), action.len(), rounds.len()), (14, 4, 3));
        assert!(action.iter().all(|sql| {
            [
                "project_storage_owner",
                "work_actions",
                "work_round_submissions",
                "work_pending_commits",
            ]
            .iter()
            .any(|table| sql.contains(table))
        }));
        assert!(rounds.iter().all(|sql| {
            [
                "project_storage_owner",
                "work_rounds",
                "work_round_handoffs",
            ]
            .iter()
            .any(|table| sql.contains(table))
        }));
    }

    #[test]
    fn command_lookup_uses_one_indexed_read_and_preserves_ordered_matches() {
        use rusqlite::{
            StatementStatus,
            trace::{TraceEvent, TraceEventCodes},
        };
        thread_local! {
            static COST: std::cell::Cell<(usize, i32)> = const { std::cell::Cell::new((0, 0)) };
        }
        let measure = |history| {
            let db = Connection::open_in_memory().unwrap();
            initialize_schema(&db).unwrap();
            crate::work_storage::project_owner::scope_remaining_rows(&db, None).unwrap();
            let project: ProjectId = "p".to_string().into();
            for id in ["match:z", "match:a"] {
                let mut action = crate::action::test_support::sample_execution();
                action.id = id.to_owned().into();
                action.project_id = project.clone();
                action.source_command_id = Some("cmd:1".into());
                db.execute(
                    "INSERT INTO work_actions(id,change_id,action_id,session_id,record_json)
                     VALUES(?1,'change-1',?1,'session-1',?2)",
                    (id, serde_json::to_string(&action).unwrap()),
                )
                .unwrap();
            }
            for n in 0..history {
                db.execute(
                    "INSERT INTO work_actions(id,record_json) VALUES(?1,json_object('sourceCommandId','cmd:10'))",
                    [format!("unrelated:{n}")],
                ).unwrap();
            }
            let plan = db
                .prepare(&format!("EXPLAIN QUERY PLAN {ACTIONS_FOR_COMMAND}"))
                .unwrap()
                .query_map(["cmd:1"], |row| row.get::<_, String>(3))
                .unwrap()
                .collect::<Result<Vec<_>, _>>()
                .unwrap();
            assert!(
                plan.iter().any(
                    |row| row.contains("SEARCH") && row.contains("work_actions_source_command")
                ),
                "{plan:?}"
            );
            db.trace_v2(
                TraceEventCodes::SQLITE_TRACE_PROFILE,
                Some(|event| {
                    if let TraceEvent::Profile(statement, _) = event {
                        COST.with(|cost| {
                            let (count, steps) = cost.get();
                            cost.set((
                                count + 1,
                                steps + statement.get_status(StatementStatus::VmStep),
                            ));
                        });
                    }
                }),
            );
            let actions = actions_for_command(&db, &project, "cmd:1").unwrap();
            let cost = COST.with(|cost| cost.replace((0, 0)));
            db.trace_v2(TraceEventCodes::SQLITE_TRACE_PROFILE, None);
            assert_eq!(
                actions
                    .iter()
                    .map(|action| action.id.as_str())
                    .collect::<Vec<_>>(),
                ["match:a", "match:z"]
            );
            assert!(
                actions_for_command(&db, &project, "absent")
                    .unwrap()
                    .is_empty()
            );
            assert!(actions_for_command(&db, &project, "").is_err());
            assert!(actions_for_command(&db, &"other".to_owned().into(), "cmd:1").is_err());
            assert_eq!(cost.0, 1);
            cost
        };
        let smaller = measure(80);
        let larger = measure(800);
        assert_eq!(smaller, larger);
        eprintln!(
            "exact source-command lookup (80/800 unrelated Actions): {} SQL / {} VM steps",
            larger.0, larger.1
        );
    }
}

pub(super) fn workflow_control(
    db: &Connection,
    change: &ChangeId,
) -> Result<Option<crate::work_round::WorkflowControl>, ErrorInput> {
    let mut statement = db
        .prepare("SELECT playing,reason,updated_at_ms FROM work_round_workflows WHERE change_id=?1")
        .map_err(error)?;
    statement
        .query_row([change.as_str()], |row| {
            Ok(crate::work_round::WorkflowControl {
                change_id: change.clone(),
                playing: row.get::<_, i64>(0)? != 0,
                reason: row.get(1)?,
                updated_at_ms: row.get::<_, i64>(2)? as u64,
            })
        })
        .optional()
        .map_err(error)
}

pub(super) fn round_list_facts(
    db: &Connection,
    changes: &[ChangeId],
) -> Result<super::RoundListFacts, ErrorInput> {
    let mut facts = super::RoundListFacts::default();
    if changes.is_empty() {
        return Ok(facts);
    }
    let marks = vec!["?"; changes.len()].join(",");
    let mut statement = db
        .prepare(&format!(
            "SELECT change_id,session_id,review_session_id FROM work_rounds
         WHERE change_id IN ({marks})"
        ))
        .map_err(error)?;
    let rows = statement
        .query_map(
            params_from_iter(changes.iter().map(ChangeId::as_str)),
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, Option<String>>(2)?,
                ))
            },
        )
        .map_err(error)?;
    for row in rows {
        let (change, worker, reviewer) = row.map_err(error)?;
        let ids = facts
            .bound_sessions
            .entry(ChangeId::from(change))
            .or_default();
        ids.push(worker.into());
        ids.extend(reviewer.map(crate::session::SessionId::from));
    }
    for ids in facts.bound_sessions.values_mut() {
        ids.sort();
        ids.dedup();
    }
    if facts.bound_sessions.is_empty() {
        return Ok(facts);
    }
    let bound_changes: Vec<_> = facts.bound_sessions.keys().cloned().collect();
    let marks = vec!["?"; bound_changes.len()].join(",");
    let args = || params_from_iter(bound_changes.iter().map(ChangeId::as_str));
    let pending_summary = round_blockers::PENDING_SUMMARY_SQL;
    let waiting = crate::authority::HUMAN_DECISION_WAIT_SQL;
    // Past workers remain chat-capable and may later be rebound. Only a turn
    // inside its binding counts. Review follows implementation within a round.
    // Probe turns_session_started once per role instead of sorting every historical turn.
    let mut statement = db
        .prepare(&format!(
            "SELECT r.record_json, c.current_attempt_id,
                CASE WHEN r.round_outcome IS NULL AND c.stage='Running'
                    AND r.attempt_id=c.current_attempt_id THEN {pending_summary} END, {waiting},
                (SELECT CASE WHEN role.reviewer THEN b.review_session_id ELSE b.session_id END
                 FROM work_rounds b CROSS JOIN (SELECT 1 AS reviewer UNION ALL SELECT 0) role
                 WHERE b.change_id=r.change_id AND b.attempt_id=r.attempt_id
                   AND EXISTS (
                       SELECT 1 FROM turns t
                       WHERE t.session_id=CASE WHEN role.reviewer THEN b.review_session_id ELSE b.session_id END
                         AND t.started_at_ms >= json_extract(b.record_json,'$.createdAtMs')
                         AND t.started_at_ms <= CASE WHEN b.round_outcome IS NULL THEN 9223372036854775807
                                                   ELSE json_extract(b.record_json,'$.closedAtMs') END
                   )
                 ORDER BY b.round_ordinal DESC,role.reviewer DESC
                 LIMIT 1)
         FROM changes c JOIN work_rounds r ON r.id=COALESCE(
            (SELECT a.id FROM work_rounds a
             WHERE a.change_id=c.id
                AND a.attempt_id=c.current_attempt_id AND a.round_outcome IS NULL
             ORDER BY a.round_ordinal DESC,a.id DESC LIMIT 1),
            (SELECT h.id FROM work_rounds h
             WHERE h.change_id=c.id
             ORDER BY h.round_ordinal DESC,h.id DESC LIMIT 1)
         )
         WHERE c.id IN ({marks})"
        ))
        .map_err(error)?;
    let rows = statement
        .query_map(args(), |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, Option<String>>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, Option<String>>(4)?,
            ))
        })
        .map_err(error)?;
    for row in rows {
        let (record, attempt, pending, waiting, last_active) = row.map_err(error)?;
        let round: crate::work_round::WorkRound = parse(&record)?;
        if let Some(session) = last_active {
            facts
                .last_active_sessions
                .insert(round.change_id.clone(), session.into());
        }
        if parse::<crate::authority::HumanDecisionWait>(&waiting)?.is_waiting() {
            facts.awaiting_human.insert(round.change_id.clone());
        }
        if let Some(pending) = pending {
            facts
                .pending_blockers
                .insert(round.round_id.clone(), parse(&pending)?);
        }
        facts.rounds.insert(
            round.change_id.clone(),
            (round, attempt.map(crate::authority::AttemptId::from)),
        );
    }
    let mut statement = db
        .prepare(&format!(
            "SELECT change_id,playing,reason,updated_at_ms FROM work_round_workflows
         WHERE change_id IN ({marks})"
        ))
        .map_err(error)?;
    let rows = statement
        .query_map(args(), |row| {
            let change_id = ChangeId::from(row.get::<_, String>(0)?);
            Ok((
                change_id.clone(),
                crate::work_round::WorkflowControl {
                    change_id,
                    playing: row.get(1)?,
                    reason: row.get(2)?,
                    updated_at_ms: row.get::<_, i64>(3)? as u64,
                },
            ))
        })
        .map_err(error)?;
    for row in rows {
        let (id, control) = row.map_err(error)?;
        facts.controls.insert(id, control);
    }
    let mut statement = db
        .prepare(&format!(
            "SELECT r.change_id,r.id,json_extract(v.record_json,'$.result')
         FROM work_rounds r
         LEFT JOIN work_reviews v ON v.id=r.review_session_id AND v.change_id=r.change_id
         WHERE r.change_id IN ({marks}) AND r.review_session_id IS NOT NULL
         ORDER BY r.change_id,r.round_ordinal,r.id"
        ))
        .map_err(error)?;
    let rows = statement
        .query_map(args(), |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<String>>(2)?,
            ))
        })
        .map_err(error)?;
    let mut accepted_submissions = std::collections::BTreeMap::<String, u32>::new();
    for row in rows {
        let (change, round_id, result) = row.map_err(error)?;
        let ordinal = accepted_submissions.entry(change.clone()).or_default();
        *ordinal = ordinal.saturating_add(1);
        let approved = result
            .and_then(|json| {
                serde_json::from_str::<crate::evidence::review::ReviewResult>(&json).ok()
            })
            .map(|review| review.codebase.approved);
        facts.latest_reviews.insert(
            ChangeId::from(change),
            crate::work_round::WorkRoundListReview {
                round_id,
                submission_ordinal: *ordinal,
                approved,
            },
        );
    }
    Ok(facts)
}

pub(super) fn save_workflow_control(
    db: &Connection,
    project: &ProjectId,
    control: &crate::work_round::WorkflowControl,
) -> Result<(), ErrorInput> {
    transaction(db)?;
    project_identity(project)?;
    crate::authority_storage::require_writable_change(db, project, control.change_id.as_str())?;
    db.execute(
        "INSERT INTO work_round_workflows(change_id,playing,reason,updated_at_ms) VALUES(?1,?2,?3,?4)
         ON CONFLICT(change_id) DO UPDATE SET playing=excluded.playing,reason=excluded.reason,updated_at_ms=excluded.updated_at_ms",
        params![
            control.change_id.as_str(),
            if control.playing { 1 } else { 0 },
            control.reason,
            control.updated_at_ms as i64
        ],
    )
    .map_err(error)?;
    Ok(())
}

pub(super) const ACTIONS_FOR_COMMAND: &str =
    "SELECT id,change_id,action_id,session_id,record_json FROM work_actions
     WHERE json_extract(record_json,'$.sourceCommandId')=?1 ORDER BY id";

pub(super) fn actions_for_command(
    db: &Connection,
    project: &ProjectId,
    command_id: &str,
) -> Result<Vec<ActionExecution>, ErrorInput> {
    if command_id.is_empty() {
        return Err("Command identity is empty".into());
    }
    let mut statement = db.prepare(ACTIONS_FOR_COMMAND)?;
    let mut rows = statement.query([command_id])?;
    let mut actions = Vec::new();
    while let Some(row) = rows.next()? {
        let action: ActionExecution = parse(&row.get::<_, String>(4)?)?;
        let id: String = row.get(0)?;
        let change: Option<String> = row.get(1)?;
        let action_id: Option<String> = row.get(2)?;
        let session: Option<String> = row.get(3)?;
        if &action.project_id != project
            || action.id.as_str() != id
            || action_id.as_deref() != Some(action.id.as_str())
            || action.change_id.as_ref().map(ChangeId::as_str) != change.as_deref()
            || action
                .session_id
                .as_ref()
                .map(crate::session::SessionId::as_str)
                != session.as_deref()
            || action.source_command_id.as_deref() != Some(command_id)
        {
            return Err("Action command lookup differs from its indexed identity".into());
        }
        action.validate().map_err(ErrorInput::message)?;
        actions.push(action);
    }
    Ok(actions)
}

fn create_record_tables(db: &Connection, tables: &[&str]) -> Result<(), ErrorInput> {
    for table in tables {
        db.execute_batch(&format!(
            "CREATE TABLE IF NOT EXISTS {table} (
                project_id TEXT NOT NULL CHECK(length(project_id)>0),
                id TEXT NOT NULL CHECK(length(id)>0),
                change_id TEXT,
                action_id TEXT,
                session_id TEXT,
                record_json TEXT NOT NULL CHECK(json_valid(record_json)),
                PRIMARY KEY(project_id,id)
             ) STRICT;
             CREATE INDEX IF NOT EXISTS {table}_change ON {table}(project_id,change_id,id);
             CREATE INDEX IF NOT EXISTS {table}_action ON {table}(project_id,action_id,id);
             CREATE INDEX IF NOT EXISTS {table}_session ON {table}(project_id,session_id,id);"
        ))
        .map_err(error)?;
    }
    Ok(())
}

pub(super) fn create_work_round_tables(db: &Connection) -> Result<(), ErrorInput> {
    create_record_tables(db, super::records::ROUND_TABLES)?;
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS work_round_workflows (
           project_id TEXT NOT NULL CHECK(length(project_id)>0),
           change_id TEXT NOT NULL CHECK(length(change_id)>0),
           playing INTEGER NOT NULL CHECK(playing IN (0,1)),
           reason TEXT,
           updated_at_ms INTEGER NOT NULL CHECK(updated_at_ms>=0),
           PRIMARY KEY(project_id,change_id)
         ) STRICT;",
    )
    .map_err(error)
}

pub(super) fn initialize_schema(db: &Connection) -> Result<(), ErrorInput> {
    create_record_tables(db, TABLES)?;
    create_record_tables(db, &["work_ready_requests"])?;
    create_work_round_tables(db)?;
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS work_gate_results (
           project_id TEXT NOT NULL CHECK(length(project_id)>0),
           ordinal INTEGER NOT NULL CHECK(ordinal>=0),
           change_id TEXT NOT NULL,
           action_id TEXT NOT NULL,
           record_json TEXT NOT NULL CHECK(json_valid(record_json)),
           PRIMARY KEY(project_id,ordinal)
         ) STRICT;
         CREATE INDEX IF NOT EXISTS work_gate_results_change ON work_gate_results(project_id,change_id,ordinal);
         CREATE TABLE IF NOT EXISTS work_gate_sequence (
           project_id TEXT PRIMARY KEY NOT NULL CHECK(length(project_id)>0),
           next_ordinal INTEGER NOT NULL CHECK(next_ordinal>=0)
         ) STRICT;"
    ).map_err(error)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum RowLayout {
    #[cfg(any(test, feature = "test-support"))]
    Historical,
    #[cfg(any(test, feature = "test-support"))]
    RoundOwner,
    ProjectOwner,
}

impl RowLayout {
    fn has_row_owner(self, _table: &str) -> bool {
        match self {
            #[cfg(any(test, feature = "test-support"))]
            Self::Historical => true,
            #[cfg(any(test, feature = "test-support"))]
            Self::RoundOwner => !super::records::ROUND_TABLES.contains(&_table),
            Self::ProjectOwner => false,
        }
    }
}

fn project_filter(owner: Option<&str>) -> &'static str {
    if owner.is_some() {
        "project_id=:project"
    } else {
        "1"
    }
}

fn condition<'a>(table: &str, scope: &'a RecordSelection) -> (&'static str, Option<&'a str>) {
    #[cfg(any(test, feature = "test-support"))]
    if matches!(scope, RecordSelection::Actions) {
        return if matches!(
            table,
            "work_actions" | "work_pending_commits" | "work_round_submissions"
        ) {
            ("", None)
        } else {
            (" AND 0", None)
        };
    }
    if table == "work_gate_configuration" {
        return ("", None);
    }
    match scope {
        #[cfg(any(test, feature = "test-support"))]
        RecordSelection::Project => ("", None),
        RecordSelection::Change(id) => (" AND change_id=:scope", Some(id.as_str())),
        RecordSelection::Action(id)
            if matches!(
                table,
                "work_actions" | "work_pending_commits" | "work_round_submissions"
            ) =>
        {
            (" AND action_id=:scope", Some(id.as_str()))
        }
        RecordSelection::Session(id)
            if matches!(
                table,
                "work_actions" | "work_pending_commits" | "work_round_submissions"
            ) =>
        {
            (" AND session_id=:scope", Some(id.as_str()))
        }
        #[cfg(any(test, feature = "test-support"))]
        RecordSelection::Actions => (" AND 0", None),
        RecordSelection::Action(_)
        | RecordSelection::Session(_)
        | RecordSelection::GateConfiguration => (" AND 0", None),
    }
}

fn verification_condition(table: &str, change: &str) -> String {
    match table {
        "work_evidence" | "work_candidates" => format!(
            " AND json_extract(record_json,'$.attemptId')=(SELECT current_attempt_id FROM changes WHERE id={change})"
        ),
        "work_bindings" => format!(
            " AND json_extract(record_json,'$.evidenceId') IN (SELECT id FROM work_evidence WHERE change_id={change} AND json_extract(record_json,'$.attemptId')=(SELECT current_attempt_id FROM changes WHERE id={change}))"
        ),
        "work_reviews" => format!(
            " AND json_extract(record_json,'$.input.attemptId')=(SELECT current_attempt_id FROM changes WHERE id={change})"
        ),
        "work_round_submissions" => format!(
            " AND (id IN (SELECT json_extract(record_json,'$.readyRequestId') FROM work_reviews WHERE change_id={change} AND json_extract(record_json,'$.input.attemptId')=(SELECT current_attempt_id FROM changes WHERE id={change})) OR (json_extract(record_json,'$.result.status')='ready' AND json_extract(record_json,'$.result.candidateBasis')=(SELECT candidate_basis FROM changes WHERE id={change})))"
        ),
        "work_actions" => format!(
            " AND json_extract(record_json,'$.kind')='implementChange' AND json_extract(record_json,'$.attemptId')=(SELECT current_attempt_id FROM changes WHERE id={change}) AND id IN (SELECT action_id FROM work_round_submissions WHERE change_id={change} AND (id IN (SELECT json_extract(record_json,'$.readyRequestId') FROM work_reviews WHERE change_id={change} AND json_extract(record_json,'$.input.attemptId')=(SELECT current_attempt_id FROM changes WHERE id={change})) OR (json_extract(record_json,'$.result.status')='ready' AND json_extract(record_json,'$.result.candidateBasis')=(SELECT candidate_basis FROM changes WHERE id={change}))))"
        ),
        _ => String::new(),
    }
}

pub(super) fn read_rows_with(
    db: &Connection,
    project: &ProjectId,
    scope: &RecordSelection,
    verification: bool,
    tables: &[&'static str],
    layout: RowLayout,
) -> Result<Rows, ErrorInput> {
    let mut rows = Rows::new();
    for &table in tables {
        let (base_condition, key) = condition(table, scope);
        let condition = if verification {
            let guard = verification_condition(table, ":scope");
            if guard.is_empty() {
                base_condition.to_string()
            } else {
                format!(" AND change_id=:scope{guard}")
            }
        } else {
            base_condition.to_string()
        };
        let owner_arg = layout.has_row_owner(table).then_some(project.as_str());
        let project_filter = project_filter(owner_arg);
        let mut query = db
            .prepare(&format!(
                "SELECT id,change_id,action_id,record_json,session_id FROM {table}
             WHERE {project_filter}{condition} ORDER BY id"
            ))
            .map_err(error)?;
        let mut cursor = query
            .query(params_from_iter(owner_arg.into_iter().chain(key)))
            .map_err(error)?;
        while let Some(record) = cursor.next().map_err(error)? {
            let row = Row {
                table,
                key: record.get(0).map_err(error)?,
                change: record.get(1).map_err(error)?,
                action: record.get(2).map_err(error)?,
                json: record.get(3).map_err(error)?,
                session: record.get(4).map_err(error)?,
            };
            rows.insert((table, row.key.clone()), row);
        }
    }
    Ok(rows)
}

pub(super) fn read_rows_for_changes(
    db: &Connection,
    change_ids: &[ChangeId],
    verification: bool,
    tables: &[&'static str],
) -> Result<std::collections::BTreeMap<ChangeId, Rows>, ErrorInput> {
    let mut grouped = std::collections::BTreeMap::new();
    if change_ids.is_empty() {
        return Ok(grouped);
    }
    let marks = vec!["?"; change_ids.len()].join(",");
    for &table in tables {
        let guard = if verification {
            verification_condition(table, &format!("{table}.change_id"))
        } else {
            String::new()
        };
        let mut query = db
            .prepare(&format!(
                "SELECT id,change_id,action_id,record_json,session_id FROM {table}
                 WHERE change_id IN ({marks}){guard} ORDER BY change_id,id"
            ))
            .map_err(error)?;
        let mut cursor = query
            .query(params_from_iter(change_ids.iter().map(ChangeId::as_str)))
            .map_err(error)?;
        while let Some(record) = cursor.next().map_err(error)? {
            let key: String = record.get(0).map_err(error)?;
            let change: Option<String> = record.get(1).map_err(error)?;
            let change = change.ok_or("Work record lacks its Change scope")?;
            let row = Row {
                table,
                key: key.clone(),
                change: Some(change.clone()),
                action: record.get(2).map_err(error)?,
                json: record.get(3).map_err(error)?,
                session: record.get(4).map_err(error)?,
            };
            grouped
                .entry(ChangeId::from(change))
                .or_insert_with(Rows::new)
                .insert((table, key), row);
        }
    }
    Ok(grouped)
}

pub(super) fn gate_rows(
    db: &Connection,
    project: &ProjectId,
    scope: &RecordSelection,
    layout: RowLayout,
) -> Result<Vec<(i64, CandidateGateResult)>, ErrorInput> {
    let (condition, key) = condition("work_gate_results", scope);
    let owner_arg = layout
        .has_row_owner("work_gate_results")
        .then_some(project.as_str());
    let project_filter = project_filter(owner_arg);
    let mut query = db
        .prepare(&format!(
            "SELECT ordinal,change_id,action_id,record_json FROM work_gate_results
         WHERE {project_filter}{condition} ORDER BY ordinal"
        ))
        .map_err(error)?;
    let mut cursor = query
        .query(params_from_iter(owner_arg.into_iter().chain(key)))
        .map_err(error)?;
    let mut rows = Vec::new();
    while let Some(row) = cursor.next().map_err(error)? {
        let result: CandidateGateResult = parse(&row.get::<_, String>(3).map_err(error)?)?;
        if result.project_id != *project
            || result.change_id.as_str() != row.get::<_, String>(1).map_err(error)?
            || result.action_execution_id.as_str() != row.get::<_, String>(2).map_err(error)?
        {
            return Err("Gate result indexed ownership differs from its object".into());
        }
        rows.push((row.get(0).map_err(error)?, result));
    }
    Ok(rows)
}

pub(super) fn persist_rows(
    db: &Connection,
    project: &ProjectId,
    before_rows: &Rows,
    after_rows: &Rows,
    layout: RowLayout,
) -> Result<Vec<WorkChange>, ErrorInput> {
    let mut changes = Vec::new();
    let keys: BTreeSet<_> = before_rows
        .keys()
        .chain(after_rows.keys())
        .cloned()
        .collect();
    for key in keys {
        let prior = before_rows.get(&key);
        let next = after_rows.get(&key);
        if prior == next {
            continue;
        }
        if prior
            .zip(next)
            .is_some_and(|(a, b)| a.change != b.change || a.action != b.action)
        {
            return Err("Work record ownership is immutable".into());
        }
        let owner_scoped = !layout.has_row_owner(key.0);
        let (identity, owner_arg) = if owner_scoped {
            ("id=?1", None)
        } else {
            ("project_id=?2 AND id=?1", Some(project.as_str()))
        };
        let identity_args = || params_from_iter(std::iter::once(key.1.as_str()).chain(owner_arg));
        if prior.is_none() {
            let exists: bool = db
                .query_row(
                    &format!("SELECT EXISTS(SELECT 1 FROM {} WHERE {identity})", key.0),
                    identity_args(),
                    |row| row.get(0),
                )
                .map_err(error)?;
            if exists {
                return Err("Work identity already exists outside this scope".into());
            }
        }
        if let Some(change) = next.or(prior).and_then(|row| row.change.as_deref()) {
            crate::authority_storage::require_writable_change(db, project, change)?;
        }
        match next {
            Some(row) => {
                let (owner_column, owner_value) = if owner_scoped {
                    ("", "")
                } else {
                    (",project_id", ",?6")
                };
                let table = row.table;
                let project = project.as_str();
                db.execute(
                    &format!(
                        "INSERT INTO {table}(id,change_id,action_id,record_json,session_id{owner_column})
                         VALUES(?1,?2,?3,?4,?5{owner_value}) ON CONFLICT DO UPDATE
                         SET record_json=excluded.record_json,session_id=excluded.session_id"
                    ),
                    params_from_iter(params![row.key,row.change,row.action,row.json,row.session]
                        .iter().copied().chain((!owner_scoped).then_some(&project as &dyn rusqlite::ToSql))),
                ).map_err(error)?;
            }
            None => {
                db.execute(
                    &format!("DELETE FROM {} WHERE {identity}", key.0),
                    identity_args(),
                )
                .map_err(error)?;
            }
        }
        if let Some(change) = records::change(key.0, prior, next)? {
            changes.push(change);
        }
    }
    Ok(changes)
}

pub(super) fn persist_gate_results(
    db: &Connection,
    project: &ProjectId,
    before: &[(i64, CandidateGateResult)],
    after: &[CandidateGateResult],
    changes: &mut Vec<WorkChange>,
    layout: RowLayout,
) -> Result<(), ErrorInput> {
    let mut next = 0;
    for (ordinal, result) in before {
        if after.get(next) == Some(result) {
            next += 1;
            continue;
        }
        crate::authority_storage::require_writable_change(db, project, result.change_id.as_str())?;
        if layout == RowLayout::ProjectOwner {
            db.execute("DELETE FROM work_gate_results WHERE ordinal=?1", [ordinal])?;
        } else {
            db.execute(
                "DELETE FROM work_gate_results WHERE project_id=?1 AND ordinal=?2",
                params![project.as_str(), ordinal],
            )?;
        }
        changes.push(WorkChange::GateResult(RecordChange {
            before: Some(result.clone()),
            after: None,
        }));
    }
    for result in &after[next..] {
        crate::authority_storage::require_writable_change(db, project, result.change_id.as_str())?;
        let ordinal = next_gate_ordinal(db, project, layout)?;
        let record = json(result)?;
        if layout == RowLayout::ProjectOwner {
            db.execute(
                "INSERT INTO work_gate_results(ordinal,change_id,action_id,record_json) VALUES(?1,?2,?3,?4)",
                (ordinal, result.change_id.as_str(), result.action_execution_id.as_str(), record),
            )?;
        } else {
            db.execute(
                "INSERT INTO work_gate_results(project_id,ordinal,change_id,action_id,record_json) VALUES(?1,?2,?3,?4,?5)",
                (project.as_str(), ordinal, result.change_id.as_str(), result.action_execution_id.as_str(), record),
            )?;
        }
        changes.push(WorkChange::GateResult(RecordChange {
            before: None,
            after: Some(result.clone()),
        }));
    }
    Ok(())
}

fn next_gate_ordinal(
    db: &Connection,
    project: &ProjectId,
    layout: RowLayout,
) -> Result<i64, ErrorInput> {
    let (key, owner, init) = if layout == RowLayout::ProjectOwner {
        (
            "singleton",
            None,
            "INSERT INTO work_gate_sequence(singleton,next_ordinal) VALUES(1,0) ON CONFLICT(singleton) DO NOTHING",
        )
    } else {
        (
            "project_id",
            Some(project.as_str()),
            "INSERT INTO work_gate_sequence(project_id,next_ordinal) VALUES(?1,0) ON CONFLICT(project_id) DO NOTHING",
        )
    };
    let filter = if owner.is_some() { "?1" } else { "1" };
    db.execute(init, params_from_iter(owner))?;
    let ordinal: i64 = db.query_row(
        &format!("SELECT next_ordinal FROM work_gate_sequence WHERE {key}={filter}"),
        params_from_iter(owner),
        |row| row.get(0),
    )?;
    let following = ordinal
        .checked_add(1)
        .ok_or("Gate result sequence exhausted")?;
    if let Some(owner) = owner {
        db.execute(
            "UPDATE work_gate_sequence SET next_ordinal=?2 WHERE project_id=?1",
            (owner, following),
        )?;
    } else {
        db.execute(
            "UPDATE work_gate_sequence SET next_ordinal=?1 WHERE singleton=1",
            [following],
        )?;
    }
    Ok(ordinal)
}

pub(super) fn delete_change(
    db: &Connection,
    project: &ProjectId,
    change: &ChangeId,
) -> Result<(), ErrorInput> {
    transaction(db)?;
    project_identity(project)?;
    crate::project_storage::validate_owner(db, project).map_err(error)?;
    for table in TABLES {
        db.execute(
            &format!("DELETE FROM {table} WHERE change_id=?1"),
            [change.as_str()],
        )?;
    }
    db.execute(
        "DELETE FROM work_gate_results WHERE change_id=?1",
        [change.as_str()],
    )?;
    db.execute(
        "DELETE FROM work_round_workflows WHERE change_id=?1",
        [change.as_str()],
    )
    .map_err(error)?;
    Ok(())
}
