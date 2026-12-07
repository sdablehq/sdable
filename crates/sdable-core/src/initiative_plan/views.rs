use super::*;
use crate::authority::ChangeRecord;
use rusqlite::OptionalExtension;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InitiativePlanMemberMaterial {
    pub member: InitiativeMemberRef,
    pub depends_on: Vec<String>,
    pub title: Option<String>,
    pub description: Option<String>,
    pub review: Option<serde_json::Value>,
    pub change_stage: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InitiativePlanVersionMaterial {
    pub version_id: String,
    pub sequence: i64,
    pub title: String,
    pub description: String,
    pub fingerprint: String,
    pub members: Vec<InitiativePlanMemberMaterial>,
    pub check: Option<InitiativeCheckResult>,
    pub confirmed: bool,
    pub can_confirm: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InitiativePlanProposalMaterial {
    pub initiative_id: String,
    pub versions: Vec<InitiativePlanVersionMaterial>,
    pub target: InitiativePlanTarget,
    pub destination_ref: String,
    pub base_commit: String,
    pub confirmed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InitiativeChangeMaterial {
    pub change_id: String,
    pub depends_on: Vec<String>,
    pub title: Option<String>,
    pub description: Option<String>,
    pub stage: Option<String>,
    pub can_cleanup: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InitiativeMaterial {
    pub initiative_id: String,
    pub title: String,
    pub description: String,
    pub abandoned: bool,
    pub ready: bool,
    pub can_set_prepared: bool,
    pub source: InitiativeSource,
    pub members: Vec<InitiativeChangeMaterial>,
    pub versions: Vec<InitiativeVersionSummary>,
    pub current_version: Option<InitiativeVersion>,
    pub mappings: Vec<InitiativeMemberMapping>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InitiativePlanSessionMaterials {
    pub proposals: Vec<InitiativePlanProposalMaterial>,
    pub initiatives: Vec<InitiativeMaterial>,
}

pub(crate) fn record_view_source(
    db: &Connection,
    request_id: &str,
    initiative_id: &str,
    version_id: &str,
    turn_id: &str,
) -> Result<(), ProjectStorageError> {
    db.execute(
        "INSERT INTO initiative_plan_view_sources(request_id,initiative_id,version_id,turn_id)
         SELECT ?1,?2,?3,id FROM turns WHERE id=?4
         ON CONFLICT(request_id) DO NOTHING",
        (request_id, initiative_id, version_id, turn_id),
    )
    .map_err(fail)?;
    db.execute(
        "INSERT INTO initiative_plan_session_links(session_id,initiative_id)
         SELECT session_id,?2 FROM turns WHERE id=?1
         ON CONFLICT(session_id,initiative_id) DO NOTHING",
        (turn_id, initiative_id),
    )
    .map_err(fail)?;
    Ok(())
}

pub(crate) fn link_session(
    db: &Connection,
    initiative_id: &str,
    session_id: &str,
) -> Result<(), ProjectStorageError> {
    db.execute(
        "INSERT INTO initiative_plan_session_links(session_id,initiative_id)
         SELECT id,?1 FROM sessions WHERE id=?2
         ON CONFLICT(session_id,initiative_id) DO NOTHING",
        (initiative_id, session_id),
    )
    .map_err(fail)?;
    Ok(())
}

fn member_material(
    db: &Connection,
    member: &InitiativePlanMember,
) -> Result<InitiativePlanMemberMaterial, ProjectStorageError> {
    let (title, description, review, change_stage) = match &member.member {
        InitiativeMemberRef::Plan { version_id, .. } => {
            let raw: Option<String> = db
                .query_row(
                    "SELECT review_json FROM definition_plan_project_versions
                     WHERE version_id=?1",
                    [version_id],
                    |row| row.get(0),
                )
                .optional()
                .map_err(fail)?;
            let review: Option<serde_json::Value> = raw
                .map(|raw| serde_json::from_str(&raw))
                .transpose()
                .map_err(fail)?;
            let title = review
                .as_ref()
                .and_then(|review| review.get("title"))
                .and_then(|title| title.as_str())
                .map(str::to_owned);
            let description = review
                .as_ref()
                .and_then(|review| review.get("description"))
                .and_then(|description| description.as_str())
                .map(str::to_owned);
            (title, description, review, None)
        }
        InitiativeMemberRef::Change { change_id, .. } => {
            let record: Option<ChangeRecord> =
                crate::authority_storage::read::project_change(db, change_id)
                    .map_err(fail)?
                    .map(serde_json::from_value)
                    .transpose()
                    .map_err(fail)?;
            let title = record.as_ref().map(|record| record.title.clone());
            let description = record.as_ref().map(|record| record.description.clone());
            let stage = record
                .as_ref()
                .map(|record| serde_json::to_value(&record.stage))
                .transpose()
                .map_err(fail)?
                .and_then(|stage| stage.as_str().map(str::to_owned));
            (title, description, None, stage)
        }
    };
    Ok(InitiativePlanMemberMaterial {
        member: member.member.clone(),
        depends_on: member.depends_on.clone(),
        title,
        description,
        review,
        change_stage,
    })
}

fn change_material(
    db: &Connection,
    change_id: &str,
    depends_on: Vec<String>,
) -> Result<InitiativeChangeMaterial, ProjectStorageError> {
    let record: Option<ChangeRecord> =
        crate::authority_storage::read::project_change(db, change_id)
            .map_err(fail)?
            .map(serde_json::from_value)
            .transpose()
            .map_err(fail)?;
    Ok(InitiativeChangeMaterial {
        change_id: change_id.to_owned(),
        depends_on,
        title: record.as_ref().map(|record| record.title.clone()),
        description: record.as_ref().map(|record| record.description.clone()),
        can_cleanup: record
            .as_ref()
            .is_some_and(|change| can_cleanup_member(change.stage, change.attempt_id.is_some())),
        stage: record
            .as_ref()
            .map(|record| serde_json::to_value(&record.stage))
            .transpose()
            .map_err(fail)?
            .and_then(|stage| stage.as_str().map(str::to_owned)),
    })
}

fn initiative_material(
    db: &Connection,
    initiative_id: &str,
) -> Result<InitiativeMaterial, ProjectStorageError> {
    let initiative = super::accepted::read_initiative_in(db, initiative_id)?;
    let readiness = super::readiness::members(db, initiative_id).map_err(fail)?;
    let members = initiative
        .members
        .iter()
        .map(|member| change_material(db, &member.change_id, member.depends_on.clone()))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(InitiativeMaterial {
        initiative_id: initiative.initiative_id,
        title: initiative.title,
        description: initiative.description,
        abandoned: initiative.abandoned,
        ready: super::readiness::ready(&readiness),
        can_set_prepared: readiness.iter().any(|member| member.editable),
        source: initiative.source,
        members,
        versions: initiative.versions,
        current_version: initiative.current_version,
        mappings: initiative.mappings,
    })
}

fn confirmed_version(db: &Connection, version_id: &str) -> Result<bool, ProjectStorageError> {
    db.query_row(
        "SELECT EXISTS(SELECT 1 FROM initiative_versions WHERE draft_version_id=?1)",
        [version_id],
        |row| row.get(0),
    )
    .map_err(fail)
}

fn confirmed(db: &Connection, initiative: &str) -> Result<bool, ProjectStorageError> {
    db.query_row(
        "SELECT EXISTS(SELECT 1 FROM initiatives WHERE initiative_id=?1 AND abandoned=0)",
        [initiative],
        |row| row.get(0),
    )
    .map_err(fail)
}

impl InitiativePlanRepository {
    pub fn session_draft_versions(
        &self,
        session: &str,
    ) -> Result<Vec<InitiativePlanVersion>, ProjectStorageError> {
        self.with_read(|db| {
            let mut statement = db
                .prepare(
                    "SELECT d.initiative_id FROM initiative_plan_session_links l
                     JOIN initiative_plan_drafts d USING(initiative_id)
                     WHERE l.session_id=?1 AND d.abandoned=0
                     ORDER BY d.creation_sequence",
                )
                .map_err(fail)?;
            let ids = statement
                .query_map([session], |row| row.get::<_, String>(0))
                .map_err(fail)?;
            let mut versions = Vec::new();
            for id in ids {
                if let Some(version) = drafts::read_version(db, &id.map_err(fail)?, None)? {
                    versions.push(version);
                }
            }
            Ok(versions)
        })
    }

    pub fn record_view_source(
        &self,
        request_id: &str,
        initiative_id: &str,
        version_id: &str,
        turn_id: &str,
    ) -> Result<(), ProjectStorageError> {
        self.with_write(|db| record_view_source(db, request_id, initiative_id, version_id, turn_id))
    }

    pub fn link_session(
        &self,
        initiative_id: &str,
        session_id: &str,
    ) -> Result<(), ProjectStorageError> {
        self.with_write(|db| link_session(db, initiative_id, session_id))
    }

    pub fn read_initiative_material(
        &self,
        id: &str,
    ) -> Result<InitiativeMaterial, ProjectStorageError> {
        self.with_read(|db| {
            let snapshot = crate::project_storage::read_transaction(db).map_err(fail)?;
            let material = initiative_material(&snapshot, id)?;
            snapshot.commit().map_err(fail)?;
            Ok(material)
        })
    }

    pub fn session_materials(
        &self,
        session: &str,
    ) -> Result<InitiativePlanSessionMaterials, ProjectStorageError> {
        self.with_read(|db| {
            let drafts = db
                .prepare(
                    "WITH readable(initiative_id) AS (
                         SELECT initiative_id FROM initiative_plan_session_links WHERE session_id=?1
                         UNION
                         SELECT v.initiative_id FROM definition_plan_session_links l
                         JOIN initiative_plan_members m ON m.plan_id=l.plan_id
                         JOIN initiative_plan_versions v ON v.version_id=m.version_id
                         WHERE l.session_id=?1
                     )
                     SELECT d.initiative_id,d.target_kind,d.target_initiative_id,
                            d.destination_ref,d.base_commit
                     FROM readable JOIN initiative_plan_drafts d USING(initiative_id)
                     WHERE d.abandoned=0
                     ORDER BY d.creation_sequence",
                )
                .map_err(fail)?
                .query_map([session], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, Option<String>>(2)?,
                        row.get::<_, String>(3)?,
                        row.get::<_, String>(4)?,
                    ))
                })
                .map_err(fail)?
                .collect::<rusqlite::Result<Vec<_>>>()
                .map_err(fail)?;
            let mut proposals = Vec::with_capacity(drafts.len());
            let mut initiatives = Vec::new();
            let mut seen = std::collections::BTreeSet::new();
            for (initiative_id, kind, target_id, destination_ref, base_commit) in drafts {
                let target = match kind.as_str() {
                    "create" => InitiativePlanTarget::Create,
                    "revise" => InitiativePlanTarget::Revise {
                        initiative_id: target_id.ok_or_else(|| {
                            fail("A revision draft is missing its initiative identity")
                        })?,
                    },
                    other => {
                        return Err(fail(reject(
                            &format!("Unknown initiative target {other}"),
                            "initiative-target-missing",
                            "target",
                        )));
                    }
                };
                let summaries = drafts::version_summaries(db, &initiative_id)?;
                let latest = summaries.last().map(|summary| summary.version_id.clone());
                let confirmed_target = match &target {
                    InitiativePlanTarget::Create => initiative_id.as_str(),
                    InitiativePlanTarget::Revise { initiative_id } => initiative_id.as_str(),
                };
                let is_confirmed = confirmed(db, confirmed_target)?;
                if is_confirmed && seen.insert(confirmed_target.to_owned()) {
                    initiatives.push(initiative_material(db, confirmed_target)?);
                }
                let mut versions = Vec::with_capacity(summaries.len());
                for summary in &summaries {
                    let Some(version) =
                        drafts::read_version(db, &initiative_id, Some(&summary.version_id))?
                    else {
                        continue;
                    };
                    let members = version
                        .members
                        .iter()
                        .map(|member| member_material(db, member))
                        .collect::<Result<Vec<_>, _>>()?;
                    let check = checks::check_for_version(db, &initiative_id, &version.version_id)?;
                    let version_confirmed = confirmed_version(db, &version.version_id)?;
                    let can_confirm = !version_confirmed
                        && latest.as_deref() == Some(version.version_id.as_str())
                        && !version.members.is_empty()
                        && check.as_ref().is_some_and(|check| check.status == "passed");
                    versions.push(InitiativePlanVersionMaterial {
                        version_id: version.version_id,
                        sequence: version.sequence,
                        title: version.title,
                        description: version.description,
                        fingerprint: version.fingerprint,
                        members,
                        check,
                        confirmed: version_confirmed,
                        can_confirm,
                    });
                }
                let confirmed = versions.last().is_some_and(|version| version.confirmed);
                proposals.push(InitiativePlanProposalMaterial {
                    initiative_id,
                    versions,
                    target,
                    destination_ref,
                    base_commit,
                    confirmed,
                });
            }
            Ok(InitiativePlanSessionMaterials {
                proposals,
                initiatives,
            })
        })
    }
}
