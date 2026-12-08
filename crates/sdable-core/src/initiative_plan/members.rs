use super::*;
use crate::authority::ChangeRecord;
use sha2::Digest;
use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum InitiativeMemberInput {
    Plan { plan_id: String, version_id: String },
    Change { change_id: String },
}

impl InitiativeMemberInput {
    pub fn key(&self) -> &str {
        match self {
            Self::Plan { plan_id, .. } => plan_id,
            Self::Change { change_id } => change_id,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InitiativeMemberRequest {
    pub member: InitiativeMemberInput,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub depends_on: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum InitiativeMemberRef {
    Plan {
        plan_id: String,
        version_id: String,
    },
    Change {
        change_id: String,
        revision: u64,
        definition_fingerprint: Option<String>,
        frozen_revision: Option<u64>,
        frozen_fingerprint: Option<String>,
        definition_edit_revision: u64,
    },
}

impl InitiativeMemberRef {
    pub fn key(&self) -> &str {
        match self {
            Self::Plan { plan_id, .. } => plan_id,
            Self::Change { change_id, .. } => change_id,
        }
    }

    fn kind(&self) -> &'static str {
        match self {
            Self::Plan { .. } => "plan",
            Self::Change { .. } => "change",
        }
    }

    fn sql(
        &self,
    ) -> Result<
        (
            Option<&str>,
            Option<&str>,
            Option<&str>,
            Option<i64>,
            Option<&str>,
            Option<i64>,
            Option<&str>,
            Option<i64>,
        ),
        ProjectStorageError,
    > {
        match self {
            Self::Plan {
                plan_id,
                version_id,
            } => Ok((
                Some(plan_id.as_str()),
                Some(version_id.as_str()),
                None,
                None,
                None,
                None,
                None,
                None,
            )),
            Self::Change {
                change_id,
                revision,
                definition_fingerprint,
                frozen_revision,
                frozen_fingerprint,
                definition_edit_revision,
            } => Ok((
                None,
                None,
                Some(change_id.as_str()),
                Some(i64::try_from(*revision).map_err(fail)?),
                definition_fingerprint.as_deref(),
                frozen_revision
                    .map(i64::try_from)
                    .transpose()
                    .map_err(fail)?,
                frozen_fingerprint.as_deref(),
                Some(i64::try_from(*definition_edit_revision).map_err(fail)?),
            )),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InitiativePlanMember {
    pub member: InitiativeMemberRef,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub depends_on: Vec<String>,
}

pub(crate) fn member_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<InitiativePlanMember> {
    let kind: String = row.get(1)?;
    let depends: String = row.get(10)?;
    let depends_on: Vec<String> = serde_json::from_str(&depends).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(10, rusqlite::types::Type::Text, Box::new(error))
    })?;
    let member = match kind.as_str() {
        "plan" => InitiativeMemberRef::Plan {
            plan_id: row.get(2)?,
            version_id: row.get(3)?,
        },
        "change" => InitiativeMemberRef::Change {
            change_id: row.get(4)?,
            revision: sql_u64(row, 5)?,
            definition_fingerprint: row.get(6)?,
            frozen_revision: sql_optional_u64(row, 7)?,
            frozen_fingerprint: row.get(8)?,
            definition_edit_revision: sql_u64(row, 9)?,
        },
        other => {
            return Err(rusqlite::Error::FromSqlConversionFailure(
                1,
                rusqlite::types::Type::Text,
                Box::new(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    format!("unknown initiative member kind {other}"),
                )),
            ));
        }
    };
    Ok(InitiativePlanMember { member, depends_on })
}

fn sql_u64(row: &rusqlite::Row<'_>, index: usize) -> rusqlite::Result<u64> {
    let value: i64 = row.get(index)?;
    u64::try_from(value).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(
            index,
            rusqlite::types::Type::Integer,
            Box::new(error),
        )
    })
}

fn sql_optional_u64(row: &rusqlite::Row<'_>, index: usize) -> rusqlite::Result<Option<u64>> {
    let value: Option<i64> = row.get(index)?;
    value
        .map(|item| {
            u64::try_from(item).map_err(|error| {
                rusqlite::Error::FromSqlConversionFailure(
                    index,
                    rusqlite::types::Type::Integer,
                    Box::new(error),
                )
            })
        })
        .transpose()
}

pub(super) fn change_reference(change: &ChangeRecord) -> InitiativeMemberRef {
    InitiativeMemberRef::Change {
        change_id: change.id.as_str().to_owned(),
        revision: change.revision,
        definition_fingerprint: change.definition_fingerprint.clone(),
        frozen_revision: change.frozen_definition.as_ref().map(|item| item.revision),
        frozen_fingerprint: change
            .frozen_definition
            .as_ref()
            .map(|item| item.semantic_fingerprint.clone()),
        definition_edit_revision: change.definition_edit_revision,
    }
}

pub(crate) fn resolve_members(
    db: &Connection,
    project: &ProjectId,
    request: &[InitiativeMemberRequest],
) -> Result<Vec<InitiativePlanMember>, ProjectStorageError> {
    let mut resolved: BTreeMap<String, (InitiativeMemberRef, BTreeSet<String>)> = BTreeMap::new();
    for (index, item) in request.iter().enumerate() {
        let key = item.member.key().to_owned();
        if key.trim().is_empty() {
            return Err(fail(reject(
                "A member reference requires its identity",
                "initiative-member-missing",
                &format!("members[{index}].member"),
            )));
        }
        let member = match &item.member {
            InitiativeMemberInput::Plan {
                plan_id,
                version_id,
            } => {
                if !plan_id.starts_with("plan:") {
                    return Err(fail(reject(
                        "A Plan member requires a Plan identity",
                        "initiative-member-missing",
                        &format!("members[{index}].member.planId"),
                    )));
                }
                let available: bool = db
                    .query_row(
                        "SELECT EXISTS(
                            SELECT 1 FROM definition_plan_project_versions v
                            WHERE v.version_id=?1 AND v.plan_id=?2 AND v.intent='create')",
                        (version_id, plan_id),
                        |row| row.get(0),
                    )
                    .map_err(fail)?;
                if !available {
                    return Err(fail(reject(
                        "The referenced Plan version is unavailable in this Project",
                        "initiative-member-missing",
                        &format!("members[{index}].member"),
                    )));
                }
                InitiativeMemberRef::Plan {
                    plan_id: plan_id.clone(),
                    version_id: version_id.clone(),
                }
            }
            InitiativeMemberInput::Change { change_id } => {
                let record = crate::authority_storage::read::project_change(db, change_id)
                    .map_err(fail)?
                    .ok_or_else(|| {
                        fail(reject(
                            "The referenced Change is unavailable in this Project",
                            "initiative-member-missing",
                            &format!("members[{index}].member"),
                        ))
                    })?;
                let change: ChangeRecord = serde_json::from_value(record).map_err(fail)?;
                if &change.project_id != project {
                    return Err(fail(reject(
                        "The referenced Change belongs to another Project",
                        "initiative-member-cross-project",
                        &format!("members[{index}].member"),
                    )));
                }
                change_reference(&change)
            }
        };
        if member.key() != key {
            return Err(fail(reject(
                "The member key does not match its typed reference",
                "initiative-member-missing",
                &format!("members[{index}].member"),
            )));
        }
        match resolved.entry(key.clone()) {
            Entry::Occupied(_) => {
                return Err(fail(reject(
                    "The same member may appear only once in one candidate version",
                    "initiative-member-duplicate",
                    &format!("members[{index}].member"),
                )));
            }
            Entry::Vacant(entry) => {
                entry.insert((
                    member,
                    item.depends_on.iter().cloned().collect::<BTreeSet<_>>(),
                ));
            }
        }
    }
    for (index, item) in request.iter().enumerate() {
        let key = item.member.key();
        let Some((_, depends)) = resolved.get(key) else {
            continue;
        };
        for dependency in depends {
            if dependency == key {
                return Err(fail(reject(
                    "A member cannot depend on itself",
                    "initiative-cycle",
                    &format!("members[{index}].dependsOn"),
                )));
            }
            if !resolved.contains_key(dependency) {
                return Err(fail(reject(
                    "A direct predecessor is missing from this candidate version",
                    "initiative-member-missing",
                    &format!("members[{index}].dependsOn"),
                )));
            }
        }
    }
    reject_cycles(&resolved)?;
    Ok(resolved
        .into_iter()
        .map(|(_, (member, depends_on))| InitiativePlanMember {
            member,
            depends_on: depends_on.into_iter().collect(),
        })
        .collect())
}

fn reject_cycles(
    resolved: &BTreeMap<String, (InitiativeMemberRef, BTreeSet<String>)>,
) -> Result<(), ProjectStorageError> {
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Mark {
        Visiting,
        Done,
    }
    fn visit<'a>(
        key: &'a str,
        graph: &'a BTreeMap<String, (InitiativeMemberRef, BTreeSet<String>)>,
        marks: &mut BTreeMap<&'a str, Mark>,
        stack: &mut Vec<&'a str>,
    ) -> Result<(), ProjectStorageError> {
        match marks.get(key) {
            Some(Mark::Done) => return Ok(()),
            Some(Mark::Visiting) => {
                let start = stack.iter().position(|item| *item == key).unwrap_or(0);
                let mut cycle = stack[start..].to_vec();
                cycle.push(key);
                return Err(fail(reject(
                    &format!("Member dependency cycle: {}", cycle.join(" -> ")),
                    "initiative-cycle",
                    "members",
                )));
            }
            None => {}
        }
        marks.insert(key, Mark::Visiting);
        stack.push(key);
        if let Some((_, depends)) = graph.get(key) {
            for dependency in depends {
                visit(dependency, graph, marks, stack)?;
            }
        }
        stack.pop();
        marks.insert(key, Mark::Done);
        Ok(())
    }
    let mut marks = BTreeMap::new();
    let mut stack = Vec::new();
    for key in resolved.keys() {
        visit(key, resolved, &mut marks, &mut stack)?;
    }
    Ok(())
}

pub(crate) fn insert_members(
    db: &Connection,
    version_id: &str,
    members: &[InitiativePlanMember],
) -> Result<(), ProjectStorageError> {
    let mut statement = db
        .prepare(
            "INSERT INTO initiative_plan_members
                (version_id,member_key,member_kind,plan_id,plan_version_id,change_id,
                 change_revision,definition_fingerprint,frozen_revision,frozen_fingerprint,
                 definition_edit_revision,depends_json)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)",
        )
        .map_err(fail)?;
    for member in members {
        let (
            plan_id,
            plan_version,
            change_id,
            revision,
            fingerprint,
            frozen_revision,
            frozen_fingerprint,
            edit_revision,
        ) = member.member.sql()?;
        let depends = serde_json::to_string(&member.depends_on).map_err(fail)?;
        statement
            .execute((
                version_id,
                member.member.key(),
                member.member.kind(),
                plan_id,
                plan_version,
                change_id,
                revision,
                fingerprint,
                frozen_revision,
                frozen_fingerprint,
                edit_revision,
                depends,
            ))
            .map_err(fail)?;
    }
    Ok(())
}

pub(crate) fn fingerprint(
    title: &str,
    description: &str,
    members: &[InitiativePlanMember],
) -> Result<String, ProjectStorageError> {
    let normalized = members
        .iter()
        .map(|member| serde_json::to_value(member).map_err(fail))
        .collect::<Result<Vec<_>, _>>()?;
    let payload = serde_json::to_vec(&serde_json::json!({
        "title": title,
        "description": description,
        "members": normalized,
    }))
    .map_err(fail)?;
    Ok(format!(
        "initiative-plan:{:x}",
        sha2::Sha256::digest(payload)
    ))
}

pub(crate) fn traversal_members(
    members: &[InitiativePlanMember],
) -> BTreeMap<String, &InitiativePlanMember> {
    members
        .iter()
        .map(|member| (member.member.key().to_owned(), member))
        .collect()
}
