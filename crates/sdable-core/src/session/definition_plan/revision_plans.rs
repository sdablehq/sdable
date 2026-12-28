use super::project_plans::{linked_sessions, plan_abandoned};
use super::*;
use crate::authority::ChangeId;
use crate::authority::definition_revision::DefinitionRevisionProposal;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RevisionPlanContent {
    pub intent: RevisionIntent,
    pub change_id: ChangeId,
    pub locale: String,
    pub proposal: DefinitionRevisionProposal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RevisionIntent {
    Revision,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RevisionPlanVersion {
    pub version_id: String,
    pub plan_id: String,
    pub sequence: i64,
    pub fingerprint: String,
    pub content: RevisionPlanContent,
    pub material_commit: Option<String>,
    pub source_ref: Option<String>,
    pub verified: bool,
}

pub struct RevisionPlanSubmission<'a> {
    pub request_id: &'a str,
    pub request_digest: &'a str,
    pub content: &'a RevisionPlanContent,
    pub material_commit: &'a str,
    pub source_ref: &'a str,
    pub source_session: Option<&'a str>,
    pub source_turn: Option<&'a crate::session::TurnId>,
}

const REVISION_COLUMNS: &str = "v.version_id,v.plan_id,v.sequence,v.fingerprint,v.revision_json,v.material_commit,v.source_ref,v.verified";

fn revision_version(row: &rusqlite::Row<'_>) -> rusqlite::Result<RevisionPlanVersion> {
    let raw: String = row.get(4)?;
    let content = serde_json::from_str(&raw).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(4, rusqlite::types::Type::Text, Box::new(error))
    })?;
    Ok(RevisionPlanVersion {
        version_id: row.get(0)?,
        plan_id: row.get(1)?,
        sequence: row.get(2)?,
        fingerprint: row.get(3)?,
        content,
        material_commit: row.get(5)?,
        source_ref: row.get(6)?,
        verified: row.get(7)?,
    })
}

fn content_fingerprint(content: &RevisionPlanContent) -> Result<String, ProjectStorageError> {
    content.proposal.fingerprint().map_err(fail)
}

fn replay(
    db: &Connection,
    request: &str,
    expected_payload: &str,
) -> Result<Option<RevisionPlanVersion>, ProjectStorageError> {
    let replay = db
        .query_row(
            &format!(
                "SELECT {REVISION_COLUMNS},r.payload_digest FROM definition_plan_project_receipts r
                 JOIN definition_plan_project_versions v USING(version_id)
                 WHERE r.request_id=?1 AND v.intent='revision'"
            ),
            [request],
            |row| Ok((revision_version(row)?, row.get::<_, String>(8)?)),
        )
        .optional()
        .map_err(fail)?;
    match replay {
        Some((version, digest)) if digest == expected_payload => Ok(Some(version)),
        Some(_) => Err(fail(reject_plan(
            "Plan submission identity already binds different content or target",
            "plan-request-mismatch",
        ))),
        None => Ok(None),
    }
}

fn active_revision_plan(
    db: &Connection,
    change: &ChangeId,
) -> Result<Option<String>, ProjectStorageError> {
    db.query_row(
        "SELECT plan_id FROM definition_plan_projects
         WHERE target_change_id=?1 AND abandoned=0
         ORDER BY creation_sequence DESC LIMIT 1",
        [change.as_str()],
        |row| row.get(0),
    )
    .optional()
    .map_err(fail)
}

fn bind_request(
    db: &Connection,
    request: &str,
    digest: &str,
    material: &str,
) -> Result<String, ProjectStorageError> {
    if let Some((stored_digest, stored_material)) = db
        .query_row(
            "SELECT payload_digest,material_commit FROM definition_plan_project_receipts
             WHERE request_id=?1",
            [request],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
        )
        .optional()
        .map_err(fail)?
    {
        return if stored_digest == digest {
            Ok(stored_material)
        } else {
            Err(fail(reject_plan(
                "Plan submission identity already binds different content or target",
                "plan-request-mismatch",
            )))
        };
    }
    db.execute(
        "INSERT INTO definition_plan_project_receipts(request_id,payload_digest,material_commit)
         VALUES(?1,?2,?3)",
        (request, digest, material),
    )
    .map_err(fail)?;
    Ok(material.to_owned())
}

fn latest_sequence(db: &Connection, plan: &str) -> Result<i64, ProjectStorageError> {
    db.query_row(
        "SELECT coalesce(max(sequence),0)+1 FROM definition_plan_project_versions WHERE plan_id=?1",
        [plan],
        |row| row.get(0),
    )
    .map_err(fail)
}

impl DefinitionPlanRepository {
    pub fn first_accepted_revision_with_documents(
        &self,
        change: &ChangeId,
    ) -> Result<Option<RevisionPlanVersion>, ProjectStorageError> {
        self.with_read(|db| {
            db.query_row(
                &format!(
                    "SELECT {REVISION_COLUMNS} FROM definition_plan_project_versions v
                     JOIN definition_plan_projects p ON p.plan_id=v.plan_id
                     JOIN authority_command_receipts a ON a.domain='authority'
                       AND a.command_id=?2 || p.plan_id || ':' || v.version_id || ':accept'
                     WHERE p.target_change_id=?1
                       AND v.intent='revision'
                       AND json_type(v.revision_json,'$.proposal.documents')='object'
                       AND json_type(v.revision_json,'$.proposal.projectionMetadata')='text'
                     ORDER BY a.rowid LIMIT 1"
                ),
                (
                    change.as_str(),
                    crate::authority_storage::AuthorityRepository::definition_plan_decision_prefix(
                        change,
                    ),
                ),
                revision_version,
            )
            .optional()
            .map_err(fail)
        })
    }
    pub fn replay_revision_submission(
        &self,
        request: &str,
        request_digest: &str,
    ) -> Result<Option<RevisionPlanVersion>, ProjectStorageError> {
        self.with_read(|db| replay(db, request, request_digest))
    }

    pub fn publish_revision_submission(
        &self,
        submission: RevisionPlanSubmission<'_>,
        before_commit: impl FnOnce() -> Result<(), crate::error::ErrorInput>,
        mut publish_bound: impl FnMut(&RevisionPlanVersion, &str),
    ) -> Result<RevisionPlanVersion, ProjectStorageError> {
        let digest = submission.request_digest;
        let fingerprint = content_fingerprint(submission.content)?;
        let content_json = serde_json::to_string(submission.content).map_err(fail)?;
        let (version, _) = self.with_write_then(
            |db| {
                if let Some(version) = replay(db, submission.request_id, &digest)? {
                    return Ok((version, Vec::new()));
                }
                require_plan_turn_admission(db, submission.source_session, submission.source_turn)?;
                let bound = bind_request(
                    db,
                    submission.request_id,
                    &digest,
                    submission.material_commit,
                )?;
                if bound != submission.material_commit {
                    return Err(fail(reject_plan(
                        "Plan validation material changed",
                        "plan-material-mismatch",
                    )));
                }
                let plan = match active_revision_plan(db, &submission.content.change_id)? {
                    Some(plan) => plan,
                    None => {
                        let plan = format!("plan:{}", uuid::Uuid::new_v4());
                        db.execute(
                            "INSERT INTO definition_plan_projects
                                (plan_id,creation_sequence,abandoned,save_admitted,target_change_id)
                             SELECT ?1,coalesce(max(creation_sequence),0)+1,0,0,?2
                             FROM definition_plan_projects",
                            (&plan, submission.content.change_id.as_str()),
                        )
                        .map_err(fail)?;
                        plan
                    }
                };
                if plan_abandoned(db, &plan)? {
                    return Err(fail(reject_plan(
                        "Plan is abandoned; create a new plan",
                        "plan-terminal",
                    )));
                }
                let sequence = latest_sequence(db, &plan)?;
                let id = format!("project-plan-version:{}", uuid::Uuid::new_v4());
                if let Some(docs) = &submission.content.proposal.documents { docs.pin_plan_references(db, &id).map_err(fail)?; }
                db.execute(
                    "INSERT INTO definition_plan_project_versions
                        (version_id,plan_id,sequence,review_json,fingerprint,material_commit,source_ref,verified,intent,revision_json)
                     VALUES(?1,?2,?3,'{}',?4,?5,?6,1,'revision',?7)",
                    (
                        &id,
                        &plan,
                        sequence,
                        &fingerprint,
                        submission.material_commit,
                        submission.source_ref,
                        &content_json,
                    ),
                )
                .map_err(fail)?;
                db.execute(
                    "UPDATE definition_plan_project_receipts SET version_id=?1 WHERE request_id=?2",
                    (&id, submission.request_id),
                )
                .map_err(fail)?;
                if let Some(session) = submission.source_session {
                    db.execute(
                        "INSERT INTO definition_plan_session_links(session_id,plan_id)
                         SELECT id,?1 FROM sessions WHERE id=?2
                         ON CONFLICT(session_id,plan_id) DO NOTHING",
                        (&plan, session),
                    )
                    .map_err(fail)?;
                }
                if let (Some(session), Some(turn)) = (submission.source_session, submission.source_turn) {
                    db.execute(
                        "INSERT INTO definition_plan_version_sources(request_id,turn_id)
                         SELECT ?1,id FROM turns WHERE id=?2 AND session_id=?3",
                        (submission.request_id, turn.as_str(), session),
                    )
                    .map_err(fail)?;
                }
                let sessions = linked_sessions(db, &plan)?;
                before_commit().map_err(fail)?;
                Ok((
                    RevisionPlanVersion {
                        version_id: id,
                        plan_id: plan,
                        sequence,
                        fingerprint,
                        content: submission.content.clone(),
                        material_commit: Some(submission.material_commit.into()),
                        source_ref: Some(submission.source_ref.into()),
                        verified: true,
                    },
                    sessions,
                ))
            },
            |(version, sessions)| {
                for session in sessions {
                    publish_bound(version, session);
                }
            },
        )?;
        Ok(version)
    }

    pub fn revision_plan_versions(
        &self,
        plan: &str,
    ) -> Result<(bool, Vec<RevisionPlanVersion>), ProjectStorageError> {
        self.with_read(|db| {
            let snapshot = crate::project_storage::read_transaction(db).map_err(fail)?;
            let terminal = plan_abandoned(&snapshot, plan)?;
            let versions = snapshot
                .prepare(&format!(
                    "SELECT {REVISION_COLUMNS} FROM definition_plan_project_versions v
                     WHERE v.plan_id=?1 AND v.intent='revision' ORDER BY v.sequence"
                ))
                .map_err(fail)?
                .query_map([plan], revision_version)
                .map_err(fail)?
                .collect::<rusqlite::Result<Vec<_>>>()
                .map_err(fail)?;
            snapshot.commit().map_err(fail)?;
            Ok((terminal, versions))
        })
    }

    pub fn revision_plans_for_change(
        &self,
        change: &ChangeId,
    ) -> Result<Vec<String>, ProjectStorageError> {
        self.with_read(|db| {
            db.prepare(
                "SELECT plan_id FROM definition_plan_projects
                 WHERE target_change_id=?1 ORDER BY creation_sequence",
            )
            .map_err(fail)?
            .query_map([change.as_str()], |row| row.get(0))
            .map_err(fail)?
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(fail)
        })
    }

    pub fn latest_revision_plan_version(
        &self,
        change: &ChangeId,
    ) -> Result<Option<RevisionPlanVersion>, ProjectStorageError> {
        self.with_read(|db| {
            db.query_row(
                &format!(
                    "SELECT {REVISION_COLUMNS} FROM definition_plan_project_versions v
                     JOIN definition_plan_projects p USING(plan_id)
                     WHERE p.target_change_id=?1 AND p.abandoned=0 AND v.intent='revision'
                     ORDER BY p.creation_sequence DESC,v.sequence DESC LIMIT 1"
                ),
                [change.as_str()],
                revision_version,
            )
            .optional()
            .map_err(fail)
        })
    }

    pub fn revision_plan_version(
        &self,
        plan: &str,
        version_id: &str,
    ) -> Result<Option<RevisionPlanVersion>, ProjectStorageError> {
        self.with_read(|db| {
            db.query_row(
                &format!(
                    "SELECT {REVISION_COLUMNS} FROM definition_plan_project_versions v
                     WHERE v.plan_id=?1 AND v.version_id=?2 AND v.intent='revision'"
                ),
                (plan, version_id),
                revision_version,
            )
            .optional()
            .map_err(fail)
        })
    }

    pub fn revision_version_at_sequence(
        &self,
        change: &ChangeId,
        sequence: i64,
    ) -> Result<Option<RevisionPlanVersion>, ProjectStorageError> {
        self.with_read(|db| {
            db.query_row(
                &format!(
                    "SELECT {REVISION_COLUMNS} FROM definition_plan_project_versions v
                     JOIN definition_plan_projects p USING(plan_id)
                     WHERE p.target_change_id=?1 AND v.sequence=?2 AND v.intent='revision'
                     ORDER BY p.creation_sequence DESC LIMIT 1"
                ),
                (change.as_str(), sequence),
                revision_version,
            )
            .optional()
            .map_err(fail)
        })
    }

    pub fn eligible_revision_plan_version(
        &self,
        change: &ChangeId,
        plan: &str,
        version_id: &str,
        fingerprint: &str,
    ) -> Result<Option<RevisionPlanVersion>, ProjectStorageError> {
        self.with_read(|db| {
            let snapshot = crate::project_storage::read_transaction(db).map_err(fail)?;
            let abandoned = plan_abandoned(&snapshot, plan)?;
            let result = snapshot
                .query_row(
                    &format!(
                        "SELECT {REVISION_COLUMNS},
                                v.sequence=(SELECT max(sequence) FROM definition_plan_project_versions WHERE plan_id=?1)
                                AND NOT EXISTS(SELECT 1 FROM definition_plan_revision_decisions d WHERE d.version_id=?2)
                         FROM definition_plan_project_versions v
                         JOIN definition_plan_projects p USING(plan_id)
                         WHERE v.plan_id=?1 AND v.version_id=?2 AND v.intent='revision'
                           AND p.target_change_id=?3 AND v.fingerprint=?4 AND v.verified=1"
                    ),
                    (plan, version_id, change.as_str(), fingerprint),
                    |row| Ok((revision_version(row)?, row.get::<_, bool>(8)?)),
                )
                .optional()
                .map_err(fail)?
                .ok_or_else(|| {
                    fail(reject_plan(
                        "The plan, version and fingerprint do not identify a verified proposal",
                        "plan-version-mismatch",
                    ))
                })?;
            snapshot.commit().map_err(fail)?;
            Ok((result.1 && !abandoned).then_some(result.0))
        })
    }

    pub fn revision_plan_decision(
        &self,
        version_id: &str,
    ) -> Result<Option<(String, Option<String>)>, ProjectStorageError> {
        self.with_read(|db| {
            db.query_row(
                "SELECT action,result_json FROM definition_plan_revision_decisions WHERE version_id=?1",
                [version_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(fail)
        })
    }

    pub fn record_revision_plan_decision(
        &self,
        command: &str,
        plan: &str,
        version_id: &str,
        action: &str,
        result_json: Option<&str>,
        mut publish_changed: impl FnMut(&str),
    ) -> Result<(), ProjectStorageError> {
        self.with_write_then(
            |db| {
                if let Some((stored, _)) = db
                    .query_row(
                        "SELECT action,result_json FROM definition_plan_revision_decisions WHERE version_id=?1",
                        [version_id],
                        |row| Ok((row.get::<_, String>(0)?, row.get::<_, Option<String>>(1)?)),
                    )
                    .optional()
                    .map_err(fail)?
                {
                    return if stored == action {
                        Ok(Vec::new())
                    } else {
                        Err(fail(reject_plan(
                            "The proposal already has a different decision",
                            "plan-version-mismatch",
                        )))
                    };
                }
                db.execute(
                    "INSERT INTO definition_plan_revision_decisions(command_id,plan_id,version_id,action,result_json)
                     VALUES(?1,?2,?3,?4,?5)",
                    (command, plan, version_id, action, result_json),
                )
                .map_err(fail)?;
                linked_sessions(db, plan)
            },
            |sessions| {
                for session in sessions {
                    publish_changed(session);
                }
            },
        )?;
        Ok(())
    }

    pub fn has_undecided_revision_plan(
        &self,
        change: &ChangeId,
    ) -> Result<Option<RevisionPlanVersion>, ProjectStorageError> {
        self.with_read(|db| {
            db.query_row(
                &format!(
                    "SELECT {REVISION_COLUMNS} FROM definition_plan_project_versions v
                     JOIN definition_plan_projects p USING(plan_id)
                     WHERE p.target_change_id=?1 AND p.abandoned=0 AND v.intent='revision'
                       AND v.sequence=(SELECT max(x.sequence) FROM definition_plan_project_versions x WHERE x.plan_id=p.plan_id)
                       AND NOT EXISTS(SELECT 1 FROM definition_plan_revision_decisions d WHERE d.version_id=v.version_id)
                     ORDER BY p.creation_sequence DESC LIMIT 1"
                ),
                [change.as_str()],
                revision_version,
            )
            .optional()
            .map_err(fail)
        })
    }

    pub fn revision_plan_sessions(&self, plan: &str) -> Result<Vec<String>, ProjectStorageError> {
        self.with_read(|db| linked_sessions(db, plan))
    }
}

#[cfg(test)]
mod tests;
