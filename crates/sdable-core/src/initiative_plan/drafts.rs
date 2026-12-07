use super::*;
use rusqlite::OptionalExtension;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

pub struct InitiativePlanCreate<'a> {
    pub request_id: &'a str,
    pub title: &'a str,
    pub description: &'a str,
    pub target: &'a InitiativePlanTarget,
    pub destination_ref: &'a str,
    pub base_commit: &'a str,
    pub members: &'a [InitiativeMemberRequest],
    pub source_session: Option<&'a str>,
}

pub struct InitiativePlanUpdate<'a> {
    pub request_id: &'a str,
    pub initiative_id: &'a str,
    pub title: &'a str,
    pub description: &'a str,
    pub members: &'a [InitiativeMemberRequest],
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InitiativePlanVersionSummary {
    pub version_id: String,
    pub sequence: i64,
    pub title: String,
    pub fingerprint: String,
    pub member_count: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InitiativePlanVersion {
    pub version_id: String,
    pub initiative_id: String,
    pub sequence: i64,
    pub title: String,
    pub description: String,
    pub fingerprint: String,
    pub members: Vec<InitiativePlanMember>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InitiativePlanDraft {
    pub initiative_id: String,
    pub creation_sequence: i64,
    pub abandoned: bool,
    pub target: InitiativePlanTarget,
    pub destination_ref: String,
    pub base_commit: String,
    pub versions: Vec<InitiativePlanVersionSummary>,
    pub current: Option<InitiativePlanVersion>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InitiativePlanDraftSummary {
    pub initiative_id: String,
    pub creation_sequence: i64,
    pub target: InitiativePlanTarget,
    pub destination_ref: String,
    pub base_commit: String,
    pub latest: Option<InitiativePlanVersionSummary>,
    pub source_sessions: Vec<String>,
}

#[derive(Debug, Clone)]
pub(crate) struct DraftRow {
    pub initiative_id: String,
    pub creation_sequence: i64,
    pub abandoned: bool,
    pub target: InitiativePlanTarget,
    pub destination_ref: String,
    pub base_commit: String,
}

pub(crate) fn draft_row(
    db: &Connection,
    initiative: &str,
) -> Result<Option<DraftRow>, ProjectStorageError> {
    db.query_row(
        "SELECT initiative_id,creation_sequence,abandoned,target_kind,target_initiative_id,
                destination_ref,base_commit
         FROM initiative_plan_drafts WHERE initiative_id=?1",
        [initiative],
        |row| {
            let kind: String = row.get(3)?;
            let target = match kind.as_str() {
                "create" => InitiativePlanTarget::Create,
                "revise" => InitiativePlanTarget::Revise {
                    initiative_id: row.get::<_, Option<String>>(4)?.ok_or_else(|| {
                        rusqlite::Error::FromSqlConversionFailure(
                            4,
                            rusqlite::types::Type::Text,
                            Box::new(std::io::Error::new(
                                std::io::ErrorKind::InvalidData,
                                "revision draft without its initiative",
                            )),
                        )
                    })?,
                },
                other => {
                    return Err(rusqlite::Error::FromSqlConversionFailure(
                        3,
                        rusqlite::types::Type::Text,
                        Box::new(std::io::Error::new(
                            std::io::ErrorKind::InvalidData,
                            format!("unknown initiative target {other}"),
                        )),
                    ));
                }
            };
            Ok(DraftRow {
                initiative_id: row.get(0)?,
                creation_sequence: row.get(1)?,
                abandoned: row.get(2)?,
                target,
                destination_ref: row.get(5)?,
                base_commit: row.get(6)?,
            })
        },
    )
    .optional()
    .map_err(fail)
}

pub(crate) fn version_summaries(
    db: &Connection,
    initiative: &str,
) -> Result<Vec<InitiativePlanVersionSummary>, ProjectStorageError> {
    db.prepare(
        "SELECT v.version_id,v.sequence,v.title,v.fingerprint,
                (SELECT count(*) FROM initiative_plan_members m WHERE m.version_id=v.version_id)
         FROM initiative_plan_versions v WHERE v.initiative_id=?1 ORDER BY v.sequence",
    )
    .map_err(fail)?
    .query_map([initiative], |row| {
        Ok(InitiativePlanVersionSummary {
            version_id: row.get(0)?,
            sequence: row.get(1)?,
            title: row.get(2)?,
            fingerprint: row.get(3)?,
            member_count: row.get(4)?,
        })
    })
    .map_err(fail)?
    .collect::<rusqlite::Result<Vec<_>>>()
    .map_err(fail)
}

pub(crate) fn read_version(
    db: &Connection,
    initiative: &str,
    version_id: Option<&str>,
) -> Result<Option<InitiativePlanVersion>, ProjectStorageError> {
    let row = match version_id {
        Some(version_id) => db
            .query_row(
                "SELECT version_id,initiative_id,sequence,title,description,fingerprint
                 FROM initiative_plan_versions WHERE initiative_id=?1 AND version_id=?2",
                (initiative, version_id),
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, i64>(2)?,
                        row.get::<_, String>(3)?,
                        row.get::<_, String>(4)?,
                        row.get::<_, String>(5)?,
                    ))
                },
            )
            .optional(),
        None => db
            .query_row(
                "SELECT version_id,initiative_id,sequence,title,description,fingerprint
                 FROM initiative_plan_versions WHERE initiative_id=?1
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
                    ))
                },
            )
            .optional(),
    }
    .map_err(fail)?;
    let Some((stored_version_id, initiative_id, sequence, title, description, fingerprint)) = row
    else {
        return Ok(None);
    };
    let members = version_members(db, &stored_version_id)?;
    Ok(Some(InitiativePlanVersion {
        version_id: stored_version_id,
        initiative_id,
        sequence,
        title,
        description,
        fingerprint,
        members,
    }))
}

pub(crate) fn insert_version(
    db: &Connection,
    initiative: &str,
    title: &str,
    description: &str,
    members: &[InitiativePlanMember],
) -> Result<InitiativePlanVersion, ProjectStorageError> {
    let sequence = db
        .query_row(
            "SELECT coalesce(max(sequence),0)+1 FROM initiative_plan_versions WHERE initiative_id=?1",
            [initiative],
            |row| row.get(0),
        )
        .map_err(fail)?;
    let fingerprint = members::fingerprint(title, description, members)?;
    let version_id = format!("initiative-plan-version:{}", uuid::Uuid::new_v4());
    db.execute(
        "INSERT INTO initiative_plan_versions
            (version_id,initiative_id,sequence,title,description,fingerprint)
         VALUES(?1,?2,?3,?4,?5,?6)",
        (
            &version_id,
            initiative,
            sequence,
            title,
            description,
            &fingerprint,
        ),
    )
    .map_err(fail)?;
    members::insert_members(db, &version_id, members)?;
    Ok(InitiativePlanVersion {
        version_id,
        initiative_id: initiative.to_owned(),
        sequence,
        title: title.to_owned(),
        description: description.to_owned(),
        fingerprint,
        members: members.to_vec(),
    })
}

pub(crate) fn canonical_payload<T: Serialize>(value: &T) -> Result<String, ProjectStorageError> {
    let bytes = serde_json::to_vec(value).map_err(fail)?;
    Ok(format!("{:x}", Sha256::digest(bytes)))
}

pub(crate) fn canonical_members(members: &[InitiativeMemberRequest]) -> Vec<serde_json::Value> {
    let mut normalized: BTreeMap<&str, serde_json::Value> = BTreeMap::new();
    for member in members {
        let mut depends = member.depends_on.clone();
        depends.sort();
        normalized.insert(
            member.member.key(),
            serde_json::json!({"member": member.member, "dependsOn": depends}),
        );
    }
    normalized.into_values().collect()
}

pub(crate) fn reject_terminal() -> ProjectStorageError {
    fail(reject(
        "The initiative draft is abandoned; create a new draft",
        "initiative-terminal",
        "initiativeId",
    ))
}

pub(crate) fn reject_missing_draft() -> ProjectStorageError {
    fail(reject(
        "The initiative draft is unavailable in this Project",
        "initiative-plan-missing",
        "initiativeId",
    ))
}
