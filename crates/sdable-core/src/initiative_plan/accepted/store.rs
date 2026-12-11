use super::super::*;
use super::*;
use rusqlite::OptionalExtension;
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct InitiativeRow {
    pub(super) initiative_id: String,
    pub(super) creation_sequence: i64,
    pub(super) title: String,
    pub(super) description: String,
    pub(super) status: InitiativeStatus,
    pub(super) source: InitiativeSource,
}

pub(super) fn initiative_for_change(
    db: &Connection,
    change: &str,
) -> Result<Option<String>, ProjectStorageError> {
    db.query_row(
        "SELECT initiative_id FROM initiative_membership WHERE change_id=?1",
        [change],
        |row| row.get(0),
    )
    .optional()
    .map_err(fail)
}

pub(super) fn replace_members(
    db: &Connection,
    initiative: &str,
    members: &[InitiativeMember],
) -> Result<(), ProjectStorageError> {
    db.execute(
        "DELETE FROM initiative_members WHERE initiative_id=?1",
        [initiative],
    )
    .map_err(fail)?;
    let mut statement = db
        .prepare(
            "INSERT INTO initiative_members(initiative_id,change_id,depends_json)
             VALUES(?1,?2,?3)",
        )
        .map_err(fail)?;
    for member in members {
        let depends = serde_json::to_string(&member.depends_on).map_err(fail)?;
        statement
            .execute((initiative, &member.change_id, depends))
            .map_err(fail)?;
    }
    db.execute(
        "DELETE FROM initiative_membership WHERE initiative_id=?1",
        [initiative],
    )
    .map_err(fail)?;
    for member in members {
        db.execute(
            "INSERT INTO initiative_membership(change_id,initiative_id) VALUES(?1,?2)",
            (&member.change_id, initiative),
        )
        .map_err(fail)?;
    }
    Ok(())
}

pub(super) fn replace_mappings(
    db: &Connection,
    initiative: &str,
    draft_members: &[InitiativePlanMember],
    resolved: &BTreeMap<String, String>,
    skip: &BTreeSet<String>,
) -> Result<(), ProjectStorageError> {
    for member in draft_members {
        if skip.contains(member.member.key()) {
            continue;
        }
        let InitiativeMemberRef::Plan {
            plan_id,
            version_id,
        } = &member.member
        else {
            continue;
        };
        let change_id = resolved.get(member.member.key()).ok_or_else(|| {
            fail(reject(
                "The confirmed Plan member has no resolved Change",
                "initiative-member-missing",
                "resolved",
            ))
        })?;
        db.execute(
            "INSERT INTO initiative_member_mappings(initiative_id,plan_id,plan_version_id,change_id)
             VALUES(?1,?2,?3,?4)
             ON CONFLICT(initiative_id,plan_id) DO UPDATE SET
                plan_version_id=excluded.plan_version_id,
                change_id=excluded.change_id",
            (initiative, plan_id, version_id, change_id),
        )
        .map_err(fail)?;
    }
    Ok(())
}

pub(super) fn insert_initiative_version(
    db: &Connection,
    initiative: &str,
    draft_version: &drafts::InitiativePlanVersion,
    members: &[InitiativeMember],
) -> Result<(), ProjectStorageError> {
    let sequence: i64 = db
        .query_row(
            "SELECT coalesce(max(sequence),0)+1 FROM initiative_versions WHERE initiative_id=?1",
            [initiative],
            |row| row.get(0),
        )
        .map_err(fail)?;
    let members_json = serde_json::to_string(members).map_err(fail)?;
    let fingerprint = initiative_fingerprint(
        &draft_version.title,
        &draft_version.description,
        &members_json,
    )?;
    let version_id = format!("initiative-version:{}", uuid::Uuid::new_v4());
    db.execute(
        "INSERT INTO initiative_versions
            (version_id,initiative_id,sequence,title,description,fingerprint,members_json,
             draft_version_id,draft_fingerprint)
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",
        (
            &version_id,
            initiative,
            sequence,
            &draft_version.title,
            &draft_version.description,
            &fingerprint,
            &members_json,
            &draft_version.version_id,
            &draft_version.fingerprint,
        ),
    )
    .map_err(fail)?;
    Ok(())
}

pub(super) fn initiative_fingerprint(
    title: &str,
    description: &str,
    members_json: &str,
) -> Result<String, ProjectStorageError> {
    let members: serde_json::Value = serde_json::from_str(members_json).map_err(fail)?;
    let payload = serde_json::to_vec(&serde_json::json!({
        "title": title,
        "description": description,
        "members": members,
    }))
    .map_err(fail)?;
    use sha2::Digest;
    Ok(format!("initiative:{:x}", sha2::Sha256::digest(payload)))
}

pub(super) fn initiative_row(
    db: &Connection,
    initiative: &str,
) -> Result<Option<InitiativeRow>, ProjectStorageError> {
    db.query_row(
        "SELECT initiative_id,creation_sequence,title,description,status,source_json
         FROM initiatives WHERE initiative_id=?1",
        [initiative],
        |row| {
            let source_json: String = row.get(5)?;
            let source: InitiativeSource = serde_json::from_str(&source_json).map_err(|error| {
                rusqlite::Error::FromSqlConversionFailure(
                    5,
                    rusqlite::types::Type::Text,
                    Box::new(error),
                )
            })?;
            let status_value: String = row.get(4)?;
            let status: InitiativeStatus = serde_json::from_value(serde_json::Value::String(
                status_value,
            ))
            .map_err(|error| {
                rusqlite::Error::FromSqlConversionFailure(
                    4,
                    rusqlite::types::Type::Text,
                    Box::new(error),
                )
            })?;
            Ok(InitiativeRow {
                initiative_id: row.get(0)?,
                creation_sequence: row.get(1)?,
                title: row.get(2)?,
                description: row.get(3)?,
                status,
                source,
            })
        },
    )
    .optional()
    .map_err(fail)
}

pub(super) fn read_members(
    db: &Connection,
    initiative: &str,
) -> Result<Vec<InitiativeMember>, ProjectStorageError> {
    db.prepare(
        "SELECT change_id,depends_json FROM initiative_members
         WHERE initiative_id=?1 ORDER BY change_id",
    )
    .map_err(fail)?
    .query_map([initiative], |row| {
        let depends_json: String = row.get(1)?;
        let depends_on: Vec<String> = serde_json::from_str(&depends_json).map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(
                1,
                rusqlite::types::Type::Text,
                Box::new(error),
            )
        })?;
        Ok(InitiativeMember {
            change_id: row.get(0)?,
            depends_on,
        })
    })
    .map_err(fail)?
    .collect::<rusqlite::Result<Vec<_>>>()
    .map_err(fail)
}

pub(super) fn read_initiative(
    db: &Connection,
    initiative: &str,
) -> Result<Initiative, ProjectStorageError> {
    let row = initiative_row(db, initiative)?.ok_or_else(|| {
        fail(reject(
            "The initiative is unavailable in this Project",
            "initiative-missing",
            "initiativeId",
        ))
    })?;
    let members = read_members(db, initiative)?;
    let versions = db
        .prepare(
            "SELECT version_id,sequence,title,fingerprint,members_json
             FROM initiative_versions WHERE initiative_id=?1 ORDER BY sequence",
        )
        .map_err(fail)?
        .query_map([initiative], |row| {
            let members_json: String = row.get(4)?;
            let members: Vec<InitiativeMember> =
                serde_json::from_str(&members_json).map_err(|error| {
                    rusqlite::Error::FromSqlConversionFailure(
                        4,
                        rusqlite::types::Type::Text,
                        Box::new(error),
                    )
                })?;
            Ok(InitiativeVersionSummary {
                version_id: row.get(0)?,
                sequence: row.get(1)?,
                title: row.get(2)?,
                fingerprint: row.get(3)?,
                member_count: members.len() as i64,
            })
        })
        .map_err(fail)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(fail)?;
    let current_version = read_latest_version(db, initiative)?;
    let mappings = db
        .prepare(
            "SELECT plan_id,plan_version_id,change_id FROM initiative_member_mappings
             WHERE initiative_id=?1 ORDER BY plan_id",
        )
        .map_err(fail)?
        .query_map([initiative], |row| {
            Ok(InitiativeMemberMapping {
                plan_id: row.get(0)?,
                plan_version_id: row.get(1)?,
                change_id: row.get(2)?,
            })
        })
        .map_err(fail)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(fail)?;
    Ok(Initiative {
        initiative_id: row.initiative_id,
        creation_sequence: row.creation_sequence,
        title: row.title,
        description: row.description,
        status: row.status,
        source: row.source,
        members,
        versions,
        current_version,
        mappings,
    })
}

pub(super) fn read_latest_version(
    db: &Connection,
    initiative: &str,
) -> Result<Option<InitiativeVersion>, ProjectStorageError> {
    let row = db
        .query_row(
            "SELECT version_id,initiative_id,sequence,title,description,fingerprint,members_json,
                    draft_version_id,draft_fingerprint
             FROM initiative_versions WHERE initiative_id=?1
             ORDER BY sequence DESC LIMIT 1",
            [initiative],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, i64>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, String>(6)?,
                    row.get::<_, String>(7)?,
                    row.get::<_, String>(8)?,
                ))
            },
        )
        .optional()
        .map_err(fail)?;
    let Some((
        version_id,
        initiative_id,
        sequence,
        title,
        description,
        fingerprint,
        members_json,
        draft_version_id,
        draft_fingerprint,
    )) = row
    else {
        return Ok(None);
    };
    let members: Vec<InitiativeMember> = serde_json::from_str(&members_json).map_err(fail)?;
    Ok(Some(InitiativeVersion {
        version_id,
        initiative_id,
        sequence,
        title,
        description,
        fingerprint,
        members,
        draft_version_id,
        draft_fingerprint,
    }))
}

pub(super) fn receipt(
    db: &Connection,
    command_id: &str,
    operation: &str,
    expected_digest: &str,
) -> Result<Option<Initiative>, ProjectStorageError> {
    let stored = db
        .query_row(
            "SELECT operation,payload_digest,result_json FROM initiative_command_receipts
             WHERE command_id=?1",
            [command_id],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                ))
            },
        )
        .optional()
        .map_err(fail)?;
    let Some((stored_operation, digest, result_json)) = stored else {
        return Ok(None);
    };
    if stored_operation != operation || digest != expected_digest {
        return Err(fail(reject(
            "The command identity already binds a different initiative payload",
            "initiative-request-mismatch",
            "commandId",
        )));
    }
    serde_json::from_str(&result_json).map(Some).map_err(fail)
}

pub(super) fn abandonment_receipt(
    db: &Connection,
    command_id: &str,
    expected_digest: &str,
) -> Result<Option<InitiativeAbandonmentResult>, ProjectStorageError> {
    let stored = db
        .query_row(
            "SELECT operation,payload_digest,result_json FROM initiative_command_receipts
             WHERE command_id=?1",
            [command_id],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                ))
            },
        )
        .optional()
        .map_err(fail)?;
    let Some((operation, digest, result_json)) = stored else {
        return Ok(None);
    };
    if operation != "abandon" || digest != expected_digest {
        return Err(fail(reject(
            "The command identity already binds a different initiative payload",
            "initiative-request-mismatch",
            "commandId",
        )));
    }
    serde_json::from_str(&result_json).map(Some).map_err(fail)
}

pub(super) fn stored_abandonment(
    db: &Connection,
    command_id: &str,
) -> Result<Option<InitiativeAbandonmentResult>, ProjectStorageError> {
    let stored: Option<(String, String)> = db
        .query_row(
            "SELECT operation,result_json FROM initiative_command_receipts WHERE command_id=?1",
            [command_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(fail)?;
    let Some((operation, result_json)) = stored else {
        return Ok(None);
    };
    if operation != "abandon" {
        return Err(fail(reject(
            "The command identity does not refer to an initiative abandonment",
            "initiative-request-mismatch",
            "commandId",
        )));
    }
    serde_json::from_str(&result_json).map(Some).map_err(fail)
}

pub(super) fn insert_receipt(
    db: &Connection,
    command_id: &str,
    initiative: &str,
    operation: &str,
    digest: &str,
    result_json: &str,
) -> Result<(), ProjectStorageError> {
    db.execute(
        "INSERT INTO initiative_command_receipts
            (command_id,initiative_id,operation,payload_digest,result_json)
         VALUES(?1,?2,?3,?4,?5)",
        (command_id, initiative, operation, digest, result_json),
    )
    .map_err(fail)?;
    Ok(())
}
