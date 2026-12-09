use super::*;
use rusqlite::{Connection, OptionalExtension};

pub(super) fn encode<T: Serialize>(value: &T) -> Result<String, AuthorityError> {
    serde_json::to_string(value).map_err(error)
}

pub(super) fn decode<T: serde::de::DeserializeOwned>(s: String) -> Result<T, AuthorityError> {
    serde_json::from_str(&s).map_err(error)
}

pub(super) fn read_config(
    db: &Connection,
    project: &ProjectId,
) -> Result<ProjectOrchestration, AuthorityError> {
    db.query_row(
        "SELECT record_json FROM orchestration_projects WHERE project_id=?",
        [project.as_str()],
        |r| r.get::<_, String>(0),
    )
    .optional()
    .map_err(error)?
    .map(decode)
    .transpose()
    .map(|v| v.unwrap_or_else(|| ProjectOrchestration::new(project.clone())))
}

pub(super) fn summary(
    db: &Connection,
    project: &ProjectId,
) -> Result<OrchestrationSummary, AuthorityError> {
    use crate::orchestration::scheduling::{has_backpressure, waits_for_blocked_slot};
    let configuration = read_config(db, project)?;
    let mut query = db
        .prepare(
            "WITH active AS (
            SELECT id,change_id,record_json FROM orchestration_subscriptions
            WHERE project_id=?1 AND active=1
         ), human_starts AS (
            SELECT DISTINCT o.subscription_id,1 AS count
            FROM orchestration_operations o JOIN active a ON a.id=o.subscription_id
            WHERE json_extract(o.record_json,'$.state') IN ('recorded','accepted','unknown')
              AND (json_extract(o.record_json,'$.kind')='humanStart'
                   OR json_extract(o.record_json,'$.basis.temporary')=1)
         )
         SELECT a.change_id,json_extract(a.record_json,'$.group'),
                json_extract(a.record_json,'$.handedOver'),
                json_extract(a.record_json,'$.waitingReason') IS NOT NULL,
                json_extract(a.record_json,'$.activeOperationId') IS NOT NULL,
                COALESCE(h.count,0)
         FROM active a LEFT JOIN human_starts h ON h.subscription_id=a.id ORDER BY a.id",
        )
        .map_err(error)?;
    let mut rows = query.query([project.as_str()]).map_err(error)?;
    let mut tasks = Vec::new();
    let mut human_start_count = 0;
    let mut blocked = 0;
    let mut work_waiting = false;
    while let Some(row) = rows.next().map_err(error)? {
        let change_id = ChangeId::from(row.get::<_, String>(0).map_err(error)?);
        let group = serde_json::from_value(serde_json::Value::String(row.get(1).map_err(error)?))
            .map_err(error)?;
        let handed_over = row.get::<_, bool>(2).map_err(error)?;
        let waiting = row.get::<_, bool>(3).map_err(error)?;
        let operation_in_flight = row.get::<_, bool>(4).map_err(error)?;
        let human_starts = row.get::<_, i64>(5).map_err(error)? as usize;
        if !handed_over && group == Group::Blocked {
            blocked += 1;
        }
        work_waiting |= !handed_over
            && waits_for_blocked_slot(group, waiting, operation_in_flight, human_starts > 0);
        human_start_count += human_starts;
        tasks.push(OrchestrationMembership {
            change_id,
            group,
            handed_over,
            temporary: human_starts > 0,
        });
    }
    let backpressure = has_backpressure(blocked, configuration.blocked_limit, || work_waiting);
    Ok(OrchestrationSummary {
        configuration,
        tasks,
        backpressure,
        human_start_count,
    })
}

pub(super) enum Scope<'a> {
    Project,
    Configuration,
    CurrentChange(&'a ChangeId),
    Change(&'a ChangeId),
    Subscription(&'a str),
}

pub(super) fn snapshot(
    db: &Connection,
    project: &ProjectId,
) -> Result<OrchestrationSnapshot, AuthorityError> {
    load(db, project, Scope::Project)
}

pub(super) fn load(
    db: &Connection,
    project: &ProjectId,
    scope: Scope<'_>,
) -> Result<OrchestrationSnapshot, AuthorityError> {
    let configuration = read_config(db, project)?;
    let mut state = OrchestrationSnapshot {
        configuration,
        subscriptions: Vec::new(),
        operations: Vec::new(),
        backpressure: false,
    };
    let (filter, target, load_operations) = match scope {
        Scope::Configuration => return Ok(state),
        Scope::Project => ("", None, true),
        Scope::CurrentChange(change) => (
            " AND s.change_id=?2 AND json_extract(s.record_json,'$.handedOver')=0",
            Some(change.as_str()),
            false,
        ),
        Scope::Change(change) => (" AND s.change_id=?2", Some(change.as_str()), true),
        Scope::Subscription(id) => (" AND s.id=?2", Some(id), false),
    };
    let args = || rusqlite::params_from_iter(std::iter::once(project.as_str()).chain(target));
    let mut subscriptions = db
        .prepare(&format!(
            "SELECT s.record_json FROM orchestration_subscriptions s
             WHERE s.project_id=?1 AND s.active=1{filter} ORDER BY s.id"
        ))
        .map_err(error)?;
    state.subscriptions = subscriptions
        .query_map(args(), |r| r.get::<_, String>(0))
        .map_err(error)?
        .map(|row| decode(row.map_err(error)?))
        .collect::<Result<_, _>>()?;

    if load_operations && !state.subscriptions.is_empty() {
        let mut operations = db
            .prepare(&format!(
                "SELECT o.record_json
                 FROM orchestration_operations o JOIN orchestration_subscriptions s ON s.id=o.subscription_id
                 WHERE s.project_id=?1 AND s.active=1{filter} AND (
                   o.id IN (json_extract(s.record_json,'$.activeOperationId'),json_extract(s.record_json,'$.lastOperationId'))
                   OR (json_extract(o.record_json,'$.kind')='humanStart'
                       AND (json_extract(o.record_json,'$.state') IN ('recorded','accepted','unknown')
                         OR o.rowid=(SELECT MAX(h.rowid) FROM orchestration_operations h
                             WHERE h.subscription_id=s.id AND json_extract(h.record_json,'$.kind')='humanStart')))
                 ) ORDER BY o.id"
            ))
            .map_err(error)?;
        state.operations = operations
            .query_map(args(), |r| r.get::<_, String>(0))
            .map_err(error)?
            .map(|row| decode(row.map_err(error)?))
            .collect::<Result<_, _>>()?;
    }
    if matches!(scope, Scope::Project) {
        state.refresh_backpressure();
    }
    Ok(state)
}

pub(super) fn capacity_occupancy(
    db: &Connection,
    project: &ProjectId,
) -> Result<(u32, u32), AuthorityError> {
    db.query_row(
        "SELECT COUNT(*) FILTER(WHERE json_extract(s.record_json,'$.group')='work'),
                COUNT(*) FILTER(WHERE json_extract(s.record_json,'$.group')='blocked')
         FROM orchestration_subscriptions s
         WHERE s.project_id=?1 AND s.active=1 AND json_extract(s.record_json,'$.handedOver')=0
           AND NOT EXISTS(
             SELECT 1 FROM orchestration_operations o
             WHERE o.subscription_id=s.id
               AND json_extract(o.record_json,'$.state') IN ('recorded','accepted','unknown')
               AND json_extract(o.record_json,'$.basis.temporary')=1
           )",
        [project.as_str()],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )
    .map_err(error)
}

pub(super) fn operation_for_settlement(
    db: &Connection,
    project: &ProjectId,
    id: &str,
) -> Result<(OrchestrationOperation, bool), AuthorityError> {
    let (record, attached) = db
        .query_row(
            "SELECT o.record_json, s.active=1 AND COALESCE((
                o.id IN (json_extract(s.record_json,'$.activeOperationId'),json_extract(s.record_json,'$.lastOperationId'))
                OR (json_extract(o.record_json,'$.kind')='humanStart'
                    AND json_extract(o.record_json,'$.state') IN ('recorded','accepted','unknown'))
             ),0)
             FROM orchestration_operations o JOIN orchestration_subscriptions s ON s.id=o.subscription_id
             WHERE o.id=?1 AND s.project_id=?2",
            (id, project.as_str()),
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, bool>(1)?)),
        )
        .optional()
        .map_err(error)?
        .ok_or_else(|| error("Original orchestration operation missing"))?;
    Ok((decode(record)?, attached))
}

pub(super) fn save_config(
    db: &Connection,
    configuration: &ProjectOrchestration,
) -> Result<(), AuthorityError> {
    db.execute(
        "INSERT INTO orchestration_projects VALUES(?1,?2)
         ON CONFLICT(project_id) DO UPDATE SET record_json=excluded.record_json",
        (configuration.project_id.as_str(), encode(configuration)?),
    )
    .map_err(error)?;
    Ok(())
}

pub(super) fn save_changes(
    db: &Connection,
    previous: &OrchestrationSnapshot,
    current: &OrchestrationSnapshot,
) -> Result<(), AuthorityError> {
    save_config(db, &current.configuration)?;
    for (index, subscription) in current.subscriptions.iter().enumerate() {
        if previous.subscriptions.get(index) == Some(subscription) {
            continue;
        }
        db.execute(
            "INSERT INTO orchestration_subscriptions VALUES(?1,?2,?3,?4,?5,?6)
             ON CONFLICT(id) DO UPDATE SET active=excluded.active,record_json=excluded.record_json",
            rusqlite::params![
                subscription.id,
                subscription.project_id.as_str(),
                subscription.change_id.as_str(),
                subscription.source.key(),
                !subscription.settled(),
                encode(subscription)?,
            ],
        )
        .map_err(error)?;
    }
    for (index, operation) in current.operations.iter().enumerate() {
        if previous.operations.get(index) == Some(operation) {
            continue;
        }
        save_operation(db, operation)?;
    }
    Ok(())
}

pub(super) fn save_operation(
    db: &Connection,
    operation: &OrchestrationOperation,
) -> Result<(), AuthorityError> {
    db.execute(
        "INSERT INTO orchestration_operations VALUES(?1,?2,?3)
         ON CONFLICT(id) DO UPDATE SET record_json=excluded.record_json",
        (
            &operation.id,
            &operation.subscription_id,
            encode(operation)?,
        ),
    )
    .map_err(error)?;
    Ok(())
}

#[derive(PartialEq, Eq)]
pub(super) struct PreparedSelection {
    pub(super) candidate: PreparedDraftCandidate,
    pub(super) authorization: Delegation,
}

pub(super) fn prepared_selection(
    db: &Connection,
    project: &ProjectId,
    state: &OrchestrationSnapshot,
) -> Result<Option<PreparedSelection>, AuthorityError> {
    let Some(authorization) = state.prepared_authorization().cloned() else {
        return Ok(None);
    };
    let Some(candidate) = candidates::next_prepared_candidate(db, project)? else {
        return Ok(None);
    };
    Ok(Some(PreparedSelection {
        candidate,
        authorization,
    }))
}
