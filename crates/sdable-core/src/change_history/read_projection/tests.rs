#![cfg(test)]
use super::*;

mod associations;
mod cutover;
mod lifecycle;
mod paging_cases;
mod time_cases;

fn summary(
    sequence: u64,
    kind: &str,
    source: HistorySource,
    occurred_at_ms: Option<u64>,
) -> HistorySummary {
    HistorySummary {
        event_id: format!("e{sequence}"),
        project_id: ProjectId::from("p".to_string()),
        change_id: ChangeId::from("c".to_string()),
        sequence,
        kind: kind.into(),
        schema_version: SCHEMA_VERSION,
        source,
        occurred_at_ms,
        recorded_at_ms: 999,
    }
}

fn action_source() -> HistorySource {
    HistorySource::Action {
        execution_id: crate::action::ActionExecutionId::from("x".to_string()),
        revision: 1,
    }
}

fn started(sequence: u64, key: ActionKey, time: Option<u64>) -> ReadEvent {
    let data = HistoryData::ActionStarted {
        key,
        actor: ActionActor::Human,
        session_id: None,
        attempt_id: None,
        supersedes_execution_id: None,
        steps: vec!["prepare".into()],
    };
    ReadEvent {
        summary: summary(sequence, data.kind(), action_source(), time),
        data,
    }
}

fn step(
    sequence: u64,
    status: ActionStepStatus,
    start: Option<u64>,
    end: Option<u64>,
) -> ReadEvent {
    let data = HistoryData::ActionStepRecorded {
        action_key: ActionKey::DefineChange,
        key: "prepare".into(),
        status,
        started_at_ms: start,
        finished_at_ms: end,
    };
    ReadEvent {
        summary: summary(sequence, data.kind(), action_source(), end.or(start)),
        data,
    }
}

fn settled(sequence: u64, key: ActionKey, status: ActionStatus, time: Option<u64>) -> ReadEvent {
    let receipt = crate::action::ActionJournalRecord {
        action_execution_id: crate::action::ActionExecutionId::from("x".to_string()),
        project_id: ProjectId::from("p".to_string()),
        change_id: Some(ChangeId::from("c".to_string())),
        attempt_id: None,
        session_id: None,
        domain: ActionDefinition::registered(key).domain,
        kind: key,
        status,
        failed_step: None,
        error_code: None,
        recoverable: false,
        updated_at_ms: time.unwrap_or(0),
        revision: 1,
        technical_detail_digest: None,
    };
    let data = HistoryData::ActionSettled { receipt };
    ReadEvent {
        summary: summary(sequence, data.kind(), action_source(), time),
        data,
    }
}

fn ids() -> (ProjectId, ChangeId) {
    (
        ProjectId::from("p".to_string()),
        ChangeId::from("c".to_string()),
    )
}
fn write(db: &mut Connection, events: &[ReadEvent]) -> Vec<HistorySummary> {
    let (p, c) = ids();
    let tx = db.transaction().unwrap();
    let facts: Vec<_> = events
        .iter()
        .map(|e| HistoryFact {
            source: e.summary.source.clone(),
            occurred_at_ms: e.summary.occurred_at_ms,
            data: e.data.clone(),
        })
        .collect();
    let result = append(&tx, &p, &c, &facts).unwrap();
    tx.commit().unwrap();
    result
}
fn materialize(events: &[ReadEvent]) -> Connection {
    let mut db = crate::change_history::tests::database();
    write(&mut db, events);
    db
}
fn main(db: &Connection) -> Vec<HistoryTimelineNode> {
    let (p, c) = ids();
    nodes(
        db,
        &p,
        &c,
        &HistoryNodeQuery {
            limit: 100,
            cursor: None,
        },
    )
    .unwrap()
    .items
}
fn project(events: &[ReadEvent]) -> Vec<HistoryTimelineNode> {
    main(&materialize(events))
}
fn step_page(db: &Connection, id: &str) -> Vec<HistoryStepLine> {
    let (p, c) = ids();
    steps(
        db,
        &p,
        &c,
        &HistoryStepQuery {
            history_version: 1,
            node_id: id.into(),
            limit: 100,
            cursor: None,
        },
    )
    .unwrap()
    .items
}
fn human(sequence: u64) -> ReadEvent {
    let data = HistoryData::HumanDecisionRecorded {
        execution_id: crate::action::ActionExecutionId::from("x".to_string()),
        command_id: crate::authority::CommandId::from("decision".to_string()),
        resolution: "continue".into(),
        original_blockers: Vec::new(),
        definition_revision: None,
    };
    ReadEvent {
        summary: summary(
            sequence,
            data.kind(),
            HistorySource::Change {
                revision: 1,
                command_id: Some(crate::authority::CommandId::from("decision".to_string())),
            },
            Some(sequence),
        ),
        data,
    }
}
