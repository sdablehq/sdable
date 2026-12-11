use super::*;
use crate::authority::ChangeRecord;
use rusqlite::OptionalExtension;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InitiativeReviewEntry {
    pub initiative_id: String,
    pub initiative_plan_id: String,
    pub version_id: String,
    pub title: String,
    pub complete: bool,
}

pub(crate) fn review_entries(
    db: &Connection,
    session: &str,
) -> Result<Vec<InitiativeReviewEntry>, ProjectStorageError> {
    use super::review_scope::CURRENT_CANDIDATES;
    db.prepare(&format!(
        "WITH identities(identity) AS (
            SELECT coalesce(d.target_initiative_id,d.initiative_id)
            FROM initiative_plan_session_links l
            JOIN initiative_plan_drafts d USING(initiative_id)
            WHERE l.session_id=?1
            UNION
            SELECT coalesce(d.target_initiative_id,d.initiative_id)
            FROM definition_plan_session_links l
            JOIN initiative_plan_members m ON m.plan_id=l.plan_id
            JOIN initiative_plan_versions v ON v.version_id=m.version_id
            JOIN initiative_plan_drafts d ON d.initiative_id=v.initiative_id
            WHERE l.session_id=?1
            UNION
            SELECT m.initiative_id FROM definition_plan_session_links l
            JOIN initiative_member_mappings m USING(plan_id)
            JOIN initiative_membership a USING(initiative_id,change_id)
            WHERE l.session_id=?1
        ), {CURRENT_CANDIDATES},
        source_links(identity) AS (
            SELECT coalesce(d.target_initiative_id,d.initiative_id)
            FROM initiative_plan_session_links l
            JOIN initiative_plan_drafts d USING(initiative_id)
            WHERE l.session_id=?1 AND (d.abandoned=0 OR EXISTS(
                SELECT 1 FROM initiative_versions av
                JOIN initiative_plan_versions v ON v.version_id=av.draft_version_id
                WHERE v.initiative_id=d.initiative_id
            ))
        ), member_links(identity) AS (
            SELECT m.initiative_id FROM initiative_member_mappings m
            JOIN initiative_membership a USING(initiative_id,change_id)
            JOIN definition_plan_session_links l USING(plan_id)
            WHERE l.session_id=?1
        ), visible_pending AS (
            SELECT c.* FROM current_candidates c
            WHERE EXISTS(SELECT 1 FROM source_links l WHERE l.identity=c.identity)
            OR EXISTS(SELECT 1 FROM member_links l WHERE l.identity=c.identity)
            OR EXISTS(
                SELECT 1 FROM initiative_plan_members m
                JOIN definition_plan_session_links l ON l.plan_id=m.plan_id
                JOIN definition_plan_projects p ON p.plan_id=l.plan_id AND p.abandoned=0
                WHERE m.version_id=c.version_id AND l.session_id=?1
            )
        )
        , pending_delivery AS (
            SELECT a.identity,v.initiative_id AS plan_id,v.version_id
            FROM established a
            JOIN initiative_versions av ON av.version_id=a.version_id
            JOIN initiative_plan_versions v ON v.version_id=av.draft_version_id
            WHERE EXISTS (
                SELECT 1 FROM initiative_command_receipts r
                JOIN initiative_plan_members m ON m.version_id=v.version_id
                JOIN definition_plan_project_confirmations pc ON pc.version_id=m.plan_version_id
                    AND pc.command_id='initiative-plan-save:' || r.command_id || ':' || m.plan_id
                WHERE r.initiative_id=a.identity AND r.operation='confirm'
                  AND NOT EXISTS (
                      SELECT 1 FROM authority_command_receipts saved WHERE saved.domain='authority'
                      AND saved.command_id='materialize-definition:' || pc.action_execution_id
                  )
            )
        )
        SELECT identity,plan_id,version_id,title,0,position FROM visible_pending
        UNION ALL
        SELECT a.identity,coalesce(p.plan_id,a.identity),coalesce(p.version_id,a.version_id),
               a.title,p.identity IS NULL,a.position FROM established a
        LEFT JOIN pending_delivery p USING(identity)
        WHERE a.status='Active' AND NOT EXISTS(SELECT 1 FROM visible_pending p WHERE p.identity=a.identity)
          AND (EXISTS(SELECT 1 FROM source_links l WHERE l.identity=a.identity)
               OR EXISTS(SELECT 1 FROM member_links l WHERE l.identity=a.identity))
        ORDER BY position"
    ))
        .map_err(fail)?
        .query_map([session], |row| {
            Ok(InitiativeReviewEntry {
                initiative_id: row.get(0)?,
                initiative_plan_id: row.get(1)?,
                version_id: row.get(2)?,
                title: row.get(3)?,
                complete: row.get(4)?,
            })
        })
        .map_err(fail)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(fail)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InitiativePlanMemberMaterial {
    pub member: InitiativeMemberRef,
    pub depends_on: Vec<String>,
    pub title: Option<String>,
    pub description: Option<String>,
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
pub struct EmptyInitiativeSummary {
    pub initiative_id: String,
    pub number: i64,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InitiativeMaterial {
    pub initiative_id: String,
    pub title: String,
    pub description: String,
    pub status: InitiativeStatus,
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
    let (title, description, change_stage) = match &member.member {
        InitiativeMemberRef::Plan {
            plan_id,
            version_id,
        } => {
            let (title, description) = db
                .query_row(
                    "SELECT json_extract(review_json,'$.title'),json_extract(review_json,'$.description')
                     FROM definition_plan_project_versions WHERE plan_id=?1 AND version_id=?2",
                    (plan_id, version_id),
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .optional()
                .map_err(fail)?
                .unwrap_or_default();
            (title, description, None)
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
            (title, description, stage)
        }
    };
    Ok(InitiativePlanMemberMaterial {
        member: member.member.clone(),
        depends_on: member.depends_on.clone(),
        title,
        description,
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

const EMPTY_INITIATIVE_LIMIT: i64 = 100;

fn empty_initiatives(
    db: &Connection,
    limit: i64,
) -> Result<Vec<EmptyInitiativeSummary>, ProjectStorageError> {
    db.prepare(
        "SELECT i.initiative_id,i.creation_sequence,i.title
         FROM initiatives i
         WHERE i.status='Active' AND NOT EXISTS(
             SELECT 1 FROM initiative_membership m WHERE m.initiative_id=i.initiative_id)
         ORDER BY i.creation_sequence LIMIT ?1",
    )
    .map_err(fail)?
    .query_map([limit], |row| {
        Ok(EmptyInitiativeSummary {
            initiative_id: row.get(0)?,
            number: row.get(1)?,
            title: row.get(2)?,
        })
    })
    .map_err(fail)?
    .collect::<rusqlite::Result<Vec<_>>>()
    .map_err(fail)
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
        status: initiative.status,
        ready: super::readiness::ready(&readiness),
        can_set_prepared: readiness.iter().any(|member| member.editable),
        source: initiative.source,
        members,
        versions: initiative.versions,
        current_version: initiative.current_version,
        mappings: initiative.mappings,
    })
}

fn established_proposal(
    db: &Connection,
    initiative: &InitiativeMaterial,
) -> Result<Option<InitiativePlanProposalMaterial>, ProjectStorageError> {
    let Some(version) = &initiative.current_version else {
        return Ok(None);
    };
    let source: String = db
        .query_row(
            "SELECT initiative_id FROM initiative_plan_versions WHERE version_id=?1",
            [&version.draft_version_id],
            |row| row.get(0),
        )
        .map_err(fail)?;
    let draft = drafts::draft_row(db, &source)?.ok_or_else(drafts::reject_missing_draft)?;
    let mappings = initiative
        .mappings
        .iter()
        .map(|mapping| (mapping.change_id.as_str(), mapping))
        .collect::<std::collections::HashMap<_, _>>();
    let mut members = Vec::new();
    for change in &initiative.members {
        let depends_on = change
            .depends_on
            .iter()
            .map(|dependency| {
                mappings
                    .get(dependency.as_str())
                    .map_or(dependency, |mapping| &mapping.plan_id)
                    .clone()
            })
            .collect();
        if let Some(mapping) = mappings.get(change.change_id.as_str()) {
            let mut plan = member_material(
                db,
                &InitiativePlanMember {
                    member: InitiativeMemberRef::Plan {
                        plan_id: mapping.plan_id.clone(),
                        version_id: mapping.plan_version_id.clone(),
                    },
                    depends_on,
                },
            )?;
            plan.change_stage.clone_from(&change.stage);
            members.push(plan);
        } else {
            let record = crate::authority_storage::read::project_change(db, &change.change_id)
                .map_err(fail)?
                .ok_or_else(|| fail("The active initiative Change is unavailable"))?;
            let record: ChangeRecord = serde_json::from_value(record).map_err(fail)?;
            members.push(InitiativePlanMemberMaterial {
                member: members::change_reference(&record),
                depends_on,
                title: change.title.clone(),
                description: change.description.clone(),
                change_stage: change.stage.clone(),
            });
        }
    }
    Ok(Some(InitiativePlanProposalMaterial {
        initiative_id: initiative.initiative_id.clone(),
        versions: vec![InitiativePlanVersionMaterial {
            version_id: version.version_id.clone(),
            sequence: version.sequence,
            title: initiative.title.clone(),
            description: initiative.description.clone(),
            fingerprint: version.fingerprint.clone(),
            members,
            check: checks::check_for_version(db, &source, &version.draft_version_id)?,
            confirmed: true,
            can_confirm: false,
        }],
        target: draft.target,
        destination_ref: draft.destination_ref,
        base_commit: draft.base_commit,
        confirmed: true,
    }))
}

fn confirmed(db: &Connection, initiative: &str) -> Result<bool, ProjectStorageError> {
    db.query_row(
        "SELECT EXISTS(SELECT 1 FROM initiatives WHERE initiative_id=?1 AND status='Active')",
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

    pub fn empty_initiatives(&self) -> Result<Vec<EmptyInitiativeSummary>, ProjectStorageError> {
        self.with_read(|db| empty_initiatives(db, EMPTY_INITIATIVE_LIMIT))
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
            let snapshot = crate::project_storage::read_transaction(db).map_err(fail)?;
            let db = &snapshot;
            let entries = review_entries(db, session)?;
            let mut proposals = Vec::with_capacity(entries.len());
            let mut initiatives = Vec::new();
            for entry in entries {
                let mut retry_delivery = false;
                if confirmed(db, &entry.initiative_id)? {
                    let initiative = initiative_material(db, &entry.initiative_id)?;
                    retry_delivery = initiative
                        .current_version
                        .as_ref()
                        .is_some_and(|v| v.draft_version_id == entry.version_id);
                    if !retry_delivery
                        && let Some(proposal) = established_proposal(db, &initiative)?
                    {
                        proposals.push(proposal);
                    }
                    initiatives.push(initiative);
                }
                if entry.complete {
                    continue;
                }
                let initiative_id = entry.initiative_plan_id;
                let draft = drafts::draft_row(db, &initiative_id)?
                    .ok_or_else(drafts::reject_missing_draft)?;
                let mut versions = Vec::new();
                if let Some(version) =
                    drafts::read_version(db, &initiative_id, Some(&entry.version_id))?
                {
                    let members = version
                        .members
                        .iter()
                        .map(|member| member_material(db, member))
                        .collect::<Result<Vec<_>, _>>()?;
                    let check = checks::check_for_version(db, &initiative_id, &version.version_id)?;
                    let can_confirm = !version.members.is_empty()
                        && check.as_ref().is_some_and(|check| check.status == "passed");
                    versions.push(InitiativePlanVersionMaterial {
                        version_id: version.version_id,
                        sequence: version.sequence,
                        title: version.title,
                        description: version.description,
                        fingerprint: version.fingerprint,
                        members,
                        check,
                        confirmed: retry_delivery,
                        can_confirm,
                    });
                }
                proposals.push(InitiativePlanProposalMaterial {
                    initiative_id,
                    versions,
                    target: draft.target,
                    destination_ref: draft.destination_ref,
                    base_commit: draft.base_commit,
                    confirmed: false,
                });
            }
            snapshot.commit().map_err(fail)?;
            Ok(InitiativePlanSessionMaterials {
                proposals,
                initiatives,
            })
        })
    }
}
