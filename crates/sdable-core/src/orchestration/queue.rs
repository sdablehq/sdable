use crate::{
    ProjectId,
    authority::{ChangeId, Stage},
    authority_storage::read::PROJECT_OWNER,
    error::ErrorInput,
    initiative_plan::readiness::WITHDRAWN_MARKER_KEY,
};
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) const QUEUE_SCHEMA: &str = include_str!("queue.sql");

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum QueueObjectKind {
    Change,
    Initiative,
}

impl QueueObjectKind {
    pub(super) fn as_str(self) -> &'static str {
        match self {
            Self::Change => "change",
            Self::Initiative => "initiative",
        }
    }

    fn parse(value: &str) -> Result<Self, ErrorInput> {
        match value {
            "change" => Ok(Self::Change),
            "initiative" => Ok(Self::Initiative),
            other => Err(ErrorInput::message(format!(
                "Unknown orchestration queue object kind {other}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum QueueZone {
    Work,
    Blocked,
    Waiting,
    Outside,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum QueueMoveTarget {
    Waiting,
    Work,
    Outside,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueAnchor {
    pub kind: QueueObjectKind,
    pub id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectQueueMember {
    pub change_id: ChangeId,
    pub title: Option<String>,
    pub stage: Stage,
    pub group: Option<super::Group>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectQueueObject {
    pub kind: QueueObjectKind,
    pub id: String,
    pub title: Option<String>,
    pub zone: QueueZone,
    pub waiting_position: Option<u64>,
    pub manually_removed: bool,
    pub advancing: bool,
    pub members: Vec<ProjectQueueMember>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct QueueKey {
    pub(super) kind: QueueObjectKind,
    pub(super) id: String,
}

impl QueueKey {
    pub(super) fn change(id: impl Into<String>) -> Self {
        Self {
            kind: QueueObjectKind::Change,
            id: id.into(),
        }
    }

    pub(super) fn initiative(id: impl Into<String>) -> Self {
        Self {
            kind: QueueObjectKind::Initiative,
            id: id.into(),
        }
    }
}

pub(super) fn parse_stage(value: &str) -> Result<Stage, ErrorInput> {
    serde_json::from_value(serde_json::Value::String(value.to_owned())).map_err(ErrorInput::source)
}

fn parse_group(value: &str) -> Result<super::Group, ErrorInput> {
    serde_json::from_value(serde_json::Value::String(value.to_owned())).map_err(ErrorInput::source)
}

pub(super) fn delete_waiting(
    db: &Connection,
    project: &ProjectId,
    key: &QueueKey,
) -> Result<(), ErrorInput> {
    db.execute(
        "DELETE FROM orchestration_queue_entries
         WHERE project_id=?1 AND object_kind=?2 AND object_id=?3 AND state='waiting'",
        (project.as_str(), key.kind.as_str(), key.id.as_str()),
    )
    .map_err(ErrorInput::source)?;
    Ok(())
}

fn delete_object(db: &Connection, project: &ProjectId, key: &QueueKey) -> Result<(), ErrorInput> {
    db.execute(
        "DELETE FROM orchestration_queue_entries
         WHERE project_id=?1 AND object_kind=?2 AND object_id=?3",
        (project.as_str(), key.kind.as_str(), key.id.as_str()),
    )
    .map_err(ErrorInput::source)?;
    Ok(())
}

pub(super) fn is_manually_removed(
    db: &Connection,
    project: &ProjectId,
    key: &QueueKey,
) -> Result<bool, ErrorInput> {
    db.query_row(
        "SELECT EXISTS(
           SELECT 1 FROM orchestration_queue_entries
           WHERE project_id=?1 AND object_kind=?2 AND object_id=?3 AND state='removed'
         )",
        (project.as_str(), key.kind.as_str(), key.id.as_str()),
        |row| row.get(0),
    )
    .map_err(ErrorInput::source)
}

pub(super) fn waiting_exists(
    db: &Connection,
    project: &ProjectId,
    key: &QueueKey,
) -> Result<bool, ErrorInput> {
    db.query_row(
        "SELECT EXISTS(
           SELECT 1 FROM orchestration_queue_entries
           WHERE project_id=?1 AND object_kind=?2 AND object_id=?3 AND state='waiting'
         )",
        (project.as_str(), key.kind.as_str(), key.id.as_str()),
        |row| row.get(0),
    )
    .map_err(ErrorInput::source)
}

pub(super) fn append_waiting(
    db: &Connection,
    project: &ProjectId,
    key: &QueueKey,
) -> Result<(), ErrorInput> {
    db.execute(
        "INSERT INTO orchestration_queue_entries(project_id,object_kind,object_id,position,state)
         SELECT ?1,?2,?3,COALESCE(MAX(position),0)+1,'waiting'
         FROM orchestration_queue_entries WHERE project_id=?1 AND state='waiting'",
        (project.as_str(), key.kind.as_str(), key.id.as_str()),
    )
    .map_err(ErrorInput::source)?;
    Ok(())
}

fn ensure_waiting(db: &Connection, project: &ProjectId, key: &QueueKey) -> Result<(), ErrorInput> {
    if !is_manually_removed(db, project, key)? && !waiting_exists(db, project, key)? {
        append_waiting(db, project, key)?;
    }
    Ok(())
}

fn initiative_ready(db: &Connection, initiative: &str) -> Result<bool, ErrorInput> {
    let members = crate::initiative_plan::readiness::members(db, initiative)?;
    Ok(crate::initiative_plan::readiness::ready(&members))
}

fn initiative_has_pending_draft(
    db: &Connection,
    project: &ProjectId,
    initiative: &str,
    excluding: Option<&ChangeId>,
) -> Result<bool, ErrorInput> {
    db.query_row(
        "SELECT EXISTS(
           SELECT 1 FROM initiative_membership m
           JOIN changes c ON c.id=m.change_id
           JOIN change_prepared p ON p.change_id=m.change_id
           WHERE m.initiative_id=?2 AND c.stage='Draft' AND p.marked=1
             AND (?3 IS NULL OR c.id<>?3)
             AND NOT EXISTS(
               SELECT 1 FROM orchestration_subscriptions s
               WHERE s.project_id=?1 AND s.change_id=c.id AND s.active=1
             )
         )",
        rusqlite::params![
            project.as_str(),
            initiative,
            excluding.map(ChangeId::as_str)
        ],
        |row| row.get(0),
    )
    .map_err(ErrorInput::source)
}

pub(super) fn active_initiative_exists(
    db: &Connection,
    initiative: &str,
) -> Result<bool, ErrorInput> {
    db.query_row(
        "SELECT EXISTS(
           SELECT 1 FROM initiatives WHERE initiative_id=?1 AND abandoned=0
         )",
        [initiative],
        |row| row.get(0),
    )
    .map_err(ErrorInput::source)
}

fn independent_predicate() -> String {
    format!(
        "c.stage='Draft' AND p.marked=1
         AND NOT EXISTS(SELECT 1 FROM initiative_membership m WHERE m.change_id=c.id)
         AND NOT EXISTS(
           SELECT 1 FROM orchestration_subscriptions s
           WHERE s.project_id=?1 AND s.change_id=c.id
             AND (s.active=1 OR s.source_key=p.operation_id)
         )
         AND NOT EXISTS(
           SELECT 1 FROM change_prepared_commands r WHERE r.id=({WITHDRAWN_MARKER_KEY})
         )"
    )
}

fn independent_change_eligible(
    db: &Connection,
    project: &ProjectId,
    change: &ChangeId,
) -> Result<bool, ErrorInput> {
    db.query_row(
        &format!(
            "SELECT EXISTS(
               SELECT 1 FROM changes c JOIN change_prepared p ON p.change_id=c.id
               WHERE c.id=?2 AND {PROJECT_OWNER}=?1 AND {}
             )",
            independent_predicate()
        ),
        (project.as_str(), change.as_str()),
        |row| row.get(0),
    )
    .map_err(ErrorInput::source)
}

/// Recomputes the waiting intent of one top-level object after its readiness may have changed.
pub(crate) fn observe_change_readiness(
    db: &Connection,
    project: &ProjectId,
    change: &ChangeId,
) -> Result<(), ErrorInput> {
    let initiative: Option<String> = db
        .query_row(
            "SELECT initiative_id FROM initiative_membership WHERE change_id=?1",
            [change.as_str()],
            |row| row.get(0),
        )
        .optional()
        .map_err(ErrorInput::source)?;
    match initiative {
        Some(initiative) => refresh_initiative(db, project, &initiative),
        None => {
            let key = QueueKey::change(change.as_str());
            if independent_change_eligible(db, project, change)? {
                ensure_waiting(db, project, &key)
            } else {
                delete_waiting(db, project, &key)
            }
        }
    }
}

/// Recomputes one Initiative's waiting intent from its current member graph.
pub(crate) fn refresh_initiative(
    db: &Connection,
    project: &ProjectId,
    initiative: &str,
) -> Result<(), ErrorInput> {
    let key = QueueKey::initiative(initiative);
    if !active_initiative_exists(db, initiative)? {
        return delete_object(db, project, &key);
    }
    if initiative_ready(db, initiative)?
        && initiative_has_pending_draft(db, project, initiative, None)?
    {
        ensure_waiting(db, project, &key)
    } else {
        delete_waiting(db, project, &key)
    }
}

fn independent_candidates(
    db: &Connection,
    project: &ProjectId,
) -> Result<Vec<QueueKey>, ErrorInput> {
    let mut statement = db
        .prepare(&format!(
            "SELECT c.id FROM changes c JOIN change_prepared p ON p.change_id=c.id
             WHERE {PROJECT_OWNER}=?1 AND {}
             ORDER BY c.created_at_ms IS NULL,c.created_at_ms ASC,c.id ASC",
            independent_predicate()
        ))
        .map_err(ErrorInput::source)?;
    statement
        .query_map([project.as_str()], |row| row.get::<_, String>(0))
        .map_err(ErrorInput::source)?
        .map(|row| row.map(QueueKey::change).map_err(ErrorInput::source))
        .collect()
}

fn initiative_candidates(
    db: &Connection,
    project: &ProjectId,
) -> Result<Vec<QueueKey>, ErrorInput> {
    let mut statement = db
        .prepare(
            "SELECT i.initiative_id FROM initiatives i
             WHERE i.abandoned=0
               AND EXISTS(
                 SELECT 1 FROM initiative_membership m WHERE m.initiative_id=i.initiative_id
               )
             ORDER BY i.creation_sequence ASC,i.initiative_id ASC",
        )
        .map_err(ErrorInput::source)?;
    let initiatives = statement
        .query_map([], |row| row.get::<_, String>(0))
        .map_err(ErrorInput::source)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(ErrorInput::source)?;
    let mut candidates = Vec::new();
    for initiative in initiatives {
        if initiative_ready(db, &initiative)?
            && initiative_has_pending_draft(db, project, &initiative, None)?
        {
            candidates.push(QueueKey::initiative(initiative));
        }
    }
    Ok(candidates)
}

fn candidates(db: &Connection, project: &ProjectId) -> Result<Vec<QueueKey>, ErrorInput> {
    let mut all = independent_candidates(db, project)?;
    all.extend(initiative_candidates(db, project)?);
    Ok(all)
}

fn prune_removed_objects(db: &Connection, project: &ProjectId) -> Result<(), ErrorInput> {
    db.execute(
        &format!(
            "DELETE FROM orchestration_queue_entries
             WHERE project_id=?1 AND state='removed' AND object_kind='change'
               AND object_id NOT IN (SELECT id FROM changes WHERE {PROJECT_OWNER}=?1)"
        ),
        [project.as_str()],
    )
    .map_err(ErrorInput::source)?;
    db.execute(
        "DELETE FROM orchestration_queue_entries
         WHERE project_id=?1 AND state='removed' AND object_kind='initiative'
           AND object_id NOT IN (SELECT initiative_id FROM initiatives WHERE abandoned=0)",
        [project.as_str()],
    )
    .map_err(ErrorInput::source)?;
    Ok(())
}

/// Drops waiting intents whose top-level object no longer exists.
///
/// Explicit moves can keep a valid object waiting before it is a readiness
/// candidate, so reconciliation only removes references that cannot resolve.
fn prune_waiting_objects(db: &Connection, project: &ProjectId) -> Result<(), ErrorInput> {
    db.execute(
        &format!(
            "DELETE FROM orchestration_queue_entries
             WHERE project_id=?1 AND state='waiting' AND (
               (object_kind='change' AND (
                  object_id NOT IN (
                    SELECT c.id FROM changes c
                    WHERE {PROJECT_OWNER}=?1 AND c.stage IN ('Draft','Running','Ready')
                  )
                  OR EXISTS(SELECT 1 FROM initiative_membership m WHERE m.change_id=object_id)
               ))
               OR (object_kind='initiative' AND object_id NOT IN (
                 SELECT initiative_id FROM initiatives WHERE abandoned=0
               ))
             )"
        ),
        [project.as_str()],
    )
    .map_err(ErrorInput::source)?;
    Ok(())
}

/// Reconciles the persisted waiting list with the Project's current ready objects.
///
/// `reconcile` is additive: it appends newly ready candidates without erasing an
/// explicit move that has not been admitted yet. Eligibility is still enforced
/// by candidate selection, so a non-ready waiting entry is harmless and visible.
pub(crate) fn reconcile(db: &Connection, project: &ProjectId) -> Result<(), ErrorInput> {
    prune_waiting_objects(db, project)?;
    prune_removed_objects(db, project)?;
    for key in candidates(db, project)? {
        ensure_waiting(db, project, &key)?;
    }
    Ok(())
}

/// Clears the waiting list and rebuilds it from the current qualified objects.
pub(crate) fn rebuild(db: &Connection, project: &ProjectId) -> Result<(), ErrorInput> {
    db.execute(
        "DELETE FROM orchestration_queue_entries WHERE project_id=?1 AND state='waiting'",
        [project.as_str()],
    )
    .map_err(ErrorInput::source)?;
    prune_removed_objects(db, project)?;
    for key in candidates(db, project)? {
        ensure_waiting(db, project, &key)?;
    }
    Ok(())
}

/// Consumes a waiting intent when its operation is admitted in the same transaction.
pub(crate) fn consume_admission(
    db: &Connection,
    project: &ProjectId,
    change: &ChangeId,
    initiative: Option<&str>,
) -> Result<(), ErrorInput> {
    match initiative {
        None => delete_waiting(db, project, &QueueKey::change(change.as_str())),
        Some(initiative) => {
            if initiative_has_pending_draft(db, project, initiative, Some(change))? {
                Ok(())
            } else {
                delete_waiting(db, project, &QueueKey::initiative(initiative))
            }
        }
    }
}

pub(crate) fn forget_change(
    db: &Connection,
    project: &ProjectId,
    change: &ChangeId,
) -> Result<(), ErrorInput> {
    let initiative: Option<String> = db
        .query_row(
            "SELECT initiative_id FROM initiative_membership WHERE change_id=?1",
            [change.as_str()],
            |row| row.get(0),
        )
        .optional()
        .map_err(ErrorInput::source)?;
    delete_object(db, project, &QueueKey::change(change.as_str()))?;
    if let Some(initiative) = initiative {
        refresh_initiative(db, project, &initiative)?;
    }
    Ok(())
}

pub(crate) fn forget_initiative(
    db: &Connection,
    project: &ProjectId,
    initiative: &str,
) -> Result<(), ErrorInput> {
    delete_object(db, project, &QueueKey::initiative(initiative))
}

pub(super) fn zone(
    manually_removed: bool,
    waiting_position: Option<u64>,
    members: &[ProjectQueueMember],
) -> QueueZone {
    if manually_removed {
        return QueueZone::Outside;
    }
    if members
        .iter()
        .any(|member| member.group == Some(super::Group::Work))
    {
        return QueueZone::Work;
    }
    if members
        .iter()
        .any(|member| member.group == Some(super::Group::Blocked))
    {
        return QueueZone::Blocked;
    }
    if waiting_position.is_some() {
        return QueueZone::Waiting;
    }
    QueueZone::Outside
}

fn queue_entries(
    db: &Connection,
    project: &ProjectId,
) -> Result<BTreeMap<(QueueObjectKind, String), (u64, bool)>, ErrorInput> {
    let mut statement = db
        .prepare(
            "SELECT object_kind,object_id,position,state FROM orchestration_queue_entries
             WHERE project_id=?1",
        )
        .map_err(ErrorInput::source)?;
    statement
        .query_map([project.as_str()], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, i64>(2)? as u64,
                row.get::<_, String>(3)?,
            ))
        })
        .map_err(ErrorInput::source)?
        .map(|row| {
            let (kind, id, position, state) = row.map_err(ErrorInput::source)?;
            Ok((
                (QueueObjectKind::parse(&kind)?, id),
                (position, state == "removed"),
            ))
        })
        .collect()
}

/// Ordered waiting identities, used to apply one explicit insertion or removal.
pub(super) fn waiting_keys(
    db: &Connection,
    project: &ProjectId,
) -> Result<Vec<QueueKey>, ErrorInput> {
    let mut statement = db
        .prepare(
            "SELECT object_kind,object_id FROM orchestration_queue_entries
             WHERE project_id=?1 AND state='waiting' ORDER BY position ASC",
        )
        .map_err(ErrorInput::source)?;
    statement
        .query_map([project.as_str()], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .map_err(ErrorInput::source)?
        .map(|row| {
            let (kind, id) = row.map_err(ErrorInput::source)?;
            Ok(QueueKey {
                kind: QueueObjectKind::parse(&kind)?,
                id,
            })
        })
        .collect()
}

/// Rewrites the whole saved order so insertion and removal keep one dense sequence.
pub(super) fn write_waiting(
    db: &Connection,
    project: &ProjectId,
    keys: &[QueueKey],
) -> Result<(), ErrorInput> {
    db.execute(
        "DELETE FROM orchestration_queue_entries WHERE project_id=?1 AND state='waiting'",
        [project.as_str()],
    )
    .map_err(ErrorInput::source)?;
    for (index, key) in keys.iter().enumerate() {
        db.execute(
            "INSERT INTO orchestration_queue_entries(project_id,object_kind,object_id,position,state)
             VALUES(?1,?2,?3,?4,'waiting')",
            (
                project.as_str(),
                key.kind.as_str(),
                key.id.as_str(),
                i64::try_from(index + 1).map_err(ErrorInput::source)?,
            ),
        )
        .map_err(ErrorInput::source)?;
    }
    Ok(())
}

pub(super) fn clear_entry(
    db: &Connection,
    project: &ProjectId,
    key: &QueueKey,
) -> Result<(), ErrorInput> {
    db.execute(
        "DELETE FROM orchestration_queue_entries
         WHERE project_id=?1 AND object_kind=?2 AND object_id=?3",
        (project.as_str(), key.kind.as_str(), key.id.as_str()),
    )
    .map_err(ErrorInput::source)?;
    Ok(())
}

/// Member Changes whose manual advance has not settled yet; their objects cannot move.
pub(super) fn pending_advance_changes(
    db: &Connection,
    project: &ProjectId,
) -> Result<BTreeSet<String>, ErrorInput> {
    let mut statement = db
        .prepare(
            "SELECT DISTINCT s.change_id
             FROM orchestration_operations o
             JOIN orchestration_subscriptions s ON s.id=o.subscription_id
             WHERE s.project_id=?1 AND s.active=1
               AND json_extract(o.record_json,'$.state') IN ('recorded','accepted','unknown')
               AND json_extract(o.record_json,'$.basis.manualAdvance')=1",
        )
        .map_err(ErrorInput::source)?;
    statement
        .query_map([project.as_str()], |row| row.get::<_, String>(0))
        .map_err(ErrorInput::source)?
        .collect::<Result<BTreeSet<_>, _>>()
        .map_err(ErrorInput::source)
}

fn occupancy(
    db: &Connection,
    project: &ProjectId,
) -> Result<BTreeMap<String, super::Group>, ErrorInput> {
    let mut statement = db
        .prepare(
            "SELECT change_id,json_extract(record_json,'$.group')
             FROM orchestration_subscriptions
             WHERE project_id=?1 AND active=1
               AND json_extract(record_json,'$.handedOver')=0",
        )
        .map_err(ErrorInput::source)?;
    statement
        .query_map([project.as_str()], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .map_err(ErrorInput::source)?
        .map(|row| {
            let (change, group) = row.map_err(ErrorInput::source)?;
            Ok((change, parse_group(&group)?))
        })
        .collect()
}

/// Reads every active top-level object with exactly one zone assignment.
pub(crate) fn read(
    db: &Connection,
    project: &ProjectId,
) -> Result<Vec<ProjectQueueObject>, ErrorInput> {
    let entries = queue_entries(db, project)?;
    let groups = occupancy(db, project)?;
    let advancing = pending_advance_changes(db, project)?;
    let mut members_by_initiative: BTreeMap<String, Vec<ProjectQueueMember>> = BTreeMap::new();
    let mut initiatives = Vec::new();
    {
        let mut statement = db
            .prepare(
                "SELECT initiative_id,title FROM initiatives WHERE abandoned=0
                 ORDER BY creation_sequence ASC,initiative_id ASC",
            )
            .map_err(ErrorInput::source)?;
        for row in statement
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(ErrorInput::source)?
        {
            initiatives.push(row.map_err(ErrorInput::source)?);
        }
    }
    {
        let mut statement = db
            .prepare(
                "SELECT m.initiative_id,m.change_id,c.stage,c.title
                 FROM initiative_membership m
                 JOIN changes c ON c.id=m.change_id
                 JOIN initiatives i ON i.initiative_id=m.initiative_id AND i.abandoned=0
                 ORDER BY m.initiative_id ASC,m.change_id ASC",
            )
            .map_err(ErrorInput::source)?;
        for row in statement
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                ))
            })
            .map_err(ErrorInput::source)?
        {
            let (initiative, change, stage, title) = row.map_err(ErrorInput::source)?;
            members_by_initiative
                .entry(initiative)
                .or_default()
                .push(ProjectQueueMember {
                    group: groups.get(&change).copied(),
                    change_id: ChangeId::from(change),
                    title: Some(title),
                    stage: parse_stage(&stage)?,
                });
        }
    }
    let mut objects = Vec::new();
    {
        let mut statement = db
            .prepare(&format!(
                "SELECT id,stage,title FROM changes
                 WHERE {PROJECT_OWNER}=?1 AND stage IN ('Draft','Running','Ready')
                   AND NOT EXISTS(
                     SELECT 1 FROM initiative_membership m WHERE m.change_id=changes.id
                   )
                 ORDER BY id ASC"
            ))
            .map_err(ErrorInput::source)?;
        for row in statement
            .query_map([project.as_str()], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                ))
            })
            .map_err(ErrorInput::source)?
        {
            let (id, stage, title) = row.map_err(ErrorInput::source)?;
            let (position, manually_removed) = entries
                .get(&(QueueObjectKind::Change, id.clone()))
                .copied()
                .unwrap_or((0, false));
            let waiting_position = (position > 0).then_some(position);
            let members = vec![ProjectQueueMember {
                group: groups.get(&id).copied(),
                change_id: ChangeId::from(id.clone()),
                title: Some(title.clone()),
                stage: parse_stage(&stage)?,
            }];
            let pending_advance = advancing.contains(id.as_str());
            objects.push(ProjectQueueObject {
                kind: QueueObjectKind::Change,
                id,
                title: Some(title),
                zone: zone(manually_removed, waiting_position, &members),
                waiting_position,
                manually_removed,
                advancing: pending_advance,
                members,
            });
        }
    }
    for (initiative, title) in initiatives {
        let members = members_by_initiative
            .remove(&initiative)
            .unwrap_or_default();
        let (position, manually_removed) = entries
            .get(&(QueueObjectKind::Initiative, initiative.clone()))
            .copied()
            .unwrap_or((0, false));
        let waiting_position = (position > 0).then_some(position);
        let advancing = members
            .iter()
            .any(|member| advancing.contains(member.change_id.as_str()));
        objects.push(ProjectQueueObject {
            kind: QueueObjectKind::Initiative,
            id: initiative,
            title: Some(title),
            zone: zone(manually_removed, waiting_position, &members),
            waiting_position,
            manually_removed,
            advancing,
            members,
        });
    }
    objects.sort_by(|left, right| {
        (
            left.zone,
            left.waiting_position.unwrap_or(u64::MAX),
            left.kind,
            left.id.as_str(),
        )
            .cmp(&(
                right.zone,
                right.waiting_position.unwrap_or(u64::MAX),
                right.kind,
                right.id.as_str(),
            ))
    });
    Ok(objects)
}
