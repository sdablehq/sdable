use super::queue::{self, QueueKey, clear_entry, write_waiting};
use super::{ProjectQueueObject, QueueAnchor, QueueMoveTarget, QueueObjectKind, QueueZone};
use crate::{ProjectId, error::ErrorInput};
use rusqlite::Connection;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum QueueMoveOutcome {
    Updated,
    AnchorMissing,
}

fn object<'a>(
    objects: &'a [ProjectQueueObject],
    kind: QueueObjectKind,
    id: &str,
) -> Result<&'a ProjectQueueObject, ErrorInput> {
    objects
        .iter()
        .find(|object| object.kind == kind && object.id == id)
        .ok_or_else(|| {
            ErrorInput::message("Only an active top-level orchestration object can move")
        })
}

/// Applies one explicit drag or keyboard move that only changes waiting membership.
pub(crate) fn move_object(
    db: &Connection,
    project: &ProjectId,
    kind: QueueObjectKind,
    id: &str,
    target: QueueMoveTarget,
    anchor: Option<&QueueAnchor>,
) -> Result<QueueMoveOutcome, ErrorInput> {
    let objects = queue::read(db, project)?;
    let current = object(&objects, kind, id)?;
    if current.advancing {
        return Err(ErrorInput::message(
            "The object's advance has not settled; its position cannot change",
        ));
    }
    let key = QueueKey {
        kind,
        id: id.to_owned(),
    };
    match (current.zone, target) {
        (QueueZone::Outside | QueueZone::Waiting, QueueMoveTarget::Waiting) => {
            let mut keys = queue::waiting_keys(db, project)?;
            keys.retain(|waiting| waiting != &key);
            let index = match anchor {
                None => keys.len(),
                Some(anchor) => match keys
                    .iter()
                    .position(|waiting| waiting.kind == anchor.kind && waiting.id == anchor.id)
                {
                    Some(index) => index,
                    None => return Ok(QueueMoveOutcome::AnchorMissing),
                },
            };
            keys.insert(index, key.clone());
            clear_entry(db, project, &key)?;
            write_waiting(db, project, &keys)?;
            Ok(QueueMoveOutcome::Updated)
        }
        (QueueZone::Waiting | QueueZone::Work | QueueZone::Blocked, QueueMoveTarget::Outside) => {
            to_outside(db, project, &key)?;
            Ok(QueueMoveOutcome::Updated)
        }
        (_, QueueMoveTarget::Work) => Err(ErrorInput::message(
            "Moving into work is admitted as an advance request",
        )),
        _ => Err(ErrorInput::message("Unsupported project queue move")),
    }
}

/// Includes the object at the tail waiting position and clears its manual exclusion.
pub(crate) fn include(
    db: &Connection,
    project: &ProjectId,
    key: &QueueKey,
) -> Result<(), ErrorInput> {
    if queue::waiting_exists(db, project, key)? {
        return clear_removed(db, project, key);
    }
    let mut keys = queue::waiting_keys(db, project)?;
    keys.retain(|waiting| waiting != key);
    keys.push(key.clone());
    clear_entry(db, project, key)?;
    write_waiting(db, project, &keys)
}

pub(crate) fn to_outside(
    db: &Connection,
    project: &ProjectId,
    key: &QueueKey,
) -> Result<(), ErrorInput> {
    clear_entry(db, project, key)?;
    db.execute(
        "INSERT INTO orchestration_queue_entries(project_id,object_kind,object_id,position,state)
         VALUES(?1,?2,?3,0,'removed')",
        (project.as_str(), key.kind.as_str(), key.id.as_str()),
    )
    .map_err(ErrorInput::source)?;
    Ok(())
}

fn clear_removed(db: &Connection, project: &ProjectId, key: &QueueKey) -> Result<(), ErrorInput> {
    db.execute(
        "DELETE FROM orchestration_queue_entries
         WHERE project_id=?1 AND object_kind=?2 AND object_id=?3 AND state='removed'",
        (project.as_str(), key.kind.as_str(), key.id.as_str()),
    )
    .map_err(ErrorInput::source)?;
    Ok(())
}
