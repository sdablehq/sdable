use super::*;
use crate::openspec::SchemaBinding;
use crate::session::DefinitionReviewBundle;
use sha2::{Digest, Sha256};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectPlanVersion {
    pub version_id: String,
    pub plan_id: String,
    pub sequence: i64,
    pub fingerprint: String,
    pub review: DefinitionReviewBundle,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub schema_binding: Option<SchemaBinding>,
    pub material_commit: Option<String>,
    pub source_ref: Option<String>,
    pub verified: bool,
}

pub type ProjectPlanInitiativeRequest<'a> = (&'a str, &'a [String]);

#[derive(Debug)]
pub struct ProjectPlanReceipt {
    pub version: ProjectPlanVersion,
    pub initiative_plan_id: Option<String>,
}

pub struct ProjectPlanReplayInput {
    pub target: Option<String>,
    pub review: DefinitionReviewBundle,
    pub initiative: Option<(String, Vec<String>)>,
}

pub struct ProjectPlanSubmission<'a> {
    pub request_id: &'a str,
    pub target: Option<&'a str>,
    pub review: &'a DefinitionReviewBundle,
    pub material_commit: &'a str,
    pub source_ref: &'a str,
    pub source_session: Option<&'a str>,
    pub source_turn: Option<&'a crate::session::TurnId>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectPlanEntry {
    pub version: ProjectPlanVersion,
    pub creation_sequence: i64,
    pub abandoned: bool,
    pub save_admitted: bool,
    pub version_confirmed: bool,
    pub source_anchor: Option<crate::session::SessionSourceAnchor>,
}

pub(super) const COLUMNS: &str = "v.version_id,v.plan_id,v.sequence,v.fingerprint,v.review_json,v.material_commit,v.source_ref,v.verified";

pub(super) const LINKED_LATEST: &str = "FROM definition_plan_session_links l
                 JOIN definition_plan_projects p USING(plan_id)
                 LEFT JOIN definition_plan_project_versions v ON v.version_id=(
                     SELECT recent.version_id FROM definition_plan_project_versions recent
                     WHERE recent.plan_id=p.plan_id
                     ORDER BY recent.sequence DESC LIMIT 1)
                 LEFT JOIN definition_plan_project_receipts r ON r.version_id=v.version_id
                 LEFT JOIN definition_plan_version_sources src ON src.request_id=r.request_id
                 LEFT JOIN turns origin ON origin.id=src.turn_id AND origin.session_id=l.session_id
                 WHERE l.session_id=?1 AND p.target_change_id IS NULL";

pub(super) fn version(row: &rusqlite::Row<'_>) -> rusqlite::Result<ProjectPlanVersion> {
    let raw: String = row.get(4)?;
    let review: DefinitionReviewBundle = serde_json::from_str(&raw).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(4, rusqlite::types::Type::Text, Box::new(error))
    })?;
    Ok(ProjectPlanVersion {
        version_id: row.get(0)?,
        plan_id: row.get(1)?,
        sequence: row.get(2)?,
        fingerprint: row.get(3)?,
        schema_binding: review.schema_binding.clone(),
        review,
        material_commit: row.get(5)?,
        source_ref: row.get(6)?,
        verified: row.get(7)?,
    })
}

fn payload_digest(
    target: Option<&str>,
    review: &DefinitionReviewBundle,
) -> Result<String, ProjectStorageError> {
    let mut review = review.clone();
    review.schema_binding = None;
    let payload = serde_json::to_vec(&(target, &review)).map_err(fail)?;
    Ok(format!("{:x}", Sha256::digest(payload)))
}

struct SubmissionIdentity<'a> {
    digest: String,
    initiative: Option<ProjectPlanInitiativeRequest<'a>>,
    raw_digest: Option<&'a str>,
}

impl<'a> SubmissionIdentity<'a> {
    fn new(
        target: Option<&str>,
        review: &DefinitionReviewBundle,
        initiative: Option<ProjectPlanInitiativeRequest<'a>>,
        raw_digest: Option<&'a str>,
    ) -> Result<Self, ProjectStorageError> {
        Ok(Self {
            digest: payload_digest(target, review)?,
            initiative,
            raw_digest,
        })
    }

    fn verify(
        &self,
        digest: &str,
        initiative: Option<&str>,
    ) -> Result<Option<String>, ProjectStorageError> {
        let stored = recorded_initiative(initiative)?;
        let recorded = stored
            .as_ref()
            .map(|(id, predecessors)| (id.as_str(), predecessors.as_slice()));
        if self.digest != digest || self.initiative != recorded {
            return Err(request_mismatch());
        }
        Ok(stored.map(|(id, _)| id))
    }

    fn verify_raw(&self, recorded: Option<&str>) -> Result<(), ProjectStorageError> {
        if recorded.is_some() && self.raw_digest != recorded {
            return Err(request_mismatch());
        }
        Ok(())
    }
}

fn request_mismatch() -> ProjectStorageError {
    fail(reject_plan(
        "Plan submission identity already binds different content, target or initiative parameters",
        "plan-request-mismatch",
    ))
}

fn recorded_initiative(
    value: Option<&str>,
) -> Result<Option<(String, Vec<String>)>, ProjectStorageError> {
    let Some(value) = value else {
        return Err(fail(reject_plan(
            "The original initiative parameters were not recorded; submit a new request",
            "plan-request-unverifiable",
        )));
    };
    serde_json::from_str(value).map_err(fail)
}

struct RecordedSubmission {
    version: ProjectPlanVersion,
    digest: String,
    initiative: Option<String>,
    raw_digest: Option<String>,
}

impl RecordedSubmission {
    fn replay(
        self,
        identity: &SubmissionIdentity<'_>,
    ) -> Result<ProjectPlanReceipt, ProjectStorageError> {
        identity.verify_raw(self.raw_digest.as_deref())?;
        let initiative_plan_id = identity.verify(&self.digest, self.initiative.as_deref())?;
        Ok(ProjectPlanReceipt {
            version: self.version,
            initiative_plan_id,
        })
    }
}

fn recorded_submission(
    db: &Connection,
    request: &str,
) -> Result<Option<RecordedSubmission>, ProjectStorageError> {
    db.query_row(
        &format!(
            "SELECT {COLUMNS},r.payload_digest,r.initiative_request,r.raw_payload_digest
                  FROM definition_plan_project_receipts r
                  JOIN definition_plan_project_versions v USING(version_id)
                  WHERE r.request_id=?1 AND v.intent='create'"
        ),
        [request],
        |row| {
            Ok(RecordedSubmission {
                version: version(row)?,
                digest: row.get(8)?,
                initiative: row.get(9)?,
                raw_digest: row.get(10)?,
            })
        },
    )
    .optional()
    .map_err(fail)
}

fn replay(
    db: &Connection,
    request: &str,
    identity: &SubmissionIdentity<'_>,
) -> Result<Option<ProjectPlanReceipt>, ProjectStorageError> {
    recorded_submission(db, request)?
        .map(|stored| stored.replay(identity))
        .transpose()
}

fn request_basis(
    db: &Connection,
    request: &str,
    identity: &SubmissionIdentity<'_>,
) -> Result<Option<String>, ProjectStorageError> {
    let recorded = db.query_row(
        "SELECT payload_digest,material_commit,initiative_request,raw_payload_digest FROM definition_plan_project_receipts WHERE request_id=?1",
        [request],
        |row| Ok((row.get::<_,String>(0)?, row.get::<_,String>(1)?, row.get::<_,Option<String>>(2)?, row.get::<_,Option<String>>(3)?)),
    ).optional().map_err(fail)?;
    recorded
        .map(|(digest, material, initiative, raw_digest)| {
            identity.verify_raw(raw_digest.as_deref())?;
            identity.verify(&digest, initiative.as_deref())?;
            Ok(material)
        })
        .transpose()
}

fn bind_request(
    db: &Connection,
    request: &str,
    identity: &SubmissionIdentity<'_>,
    proposed_material: &str,
) -> Result<String, ProjectStorageError> {
    if let Some(stored) = request_basis(db, request, identity)? {
        return Ok(stored);
    }
    let initiative = serde_json::to_string(&identity.initiative).map_err(fail)?;
    db.execute(
        "INSERT INTO definition_plan_project_receipts(request_id,payload_digest,material_commit,initiative_request,raw_payload_digest)
         VALUES(?1,?2,?3,?4,?5)",
        (request, &identity.digest, proposed_material, initiative, identity.raw_digest),
    )
    .map_err(fail)?;
    Ok(proposed_material.to_owned())
}

pub(super) fn plan_abandoned(db: &Connection, plan: &str) -> Result<bool, ProjectStorageError> {
    db.query_row(
        "SELECT abandoned FROM definition_plan_projects WHERE plan_id=?1",
        [plan],
        |row| row.get(0),
    )
    .optional()
    .map_err(fail)?
    .ok_or_else(|| {
        fail(reject_plan(
            "Plan is unavailable in this Project",
            "plan-target-mismatch",
        ))
    })
}

pub(super) fn linked_sessions(
    db: &Connection,
    plan: &str,
) -> Result<Vec<String>, ProjectStorageError> {
    db.prepare(
        "SELECT session_id FROM definition_plan_session_links WHERE plan_id=?1 ORDER BY session_id",
    )
    .map_err(fail)?
    .query_map([plan], |row| row.get(0))
    .map_err(fail)?
    .collect::<rusqlite::Result<_>>()
    .map_err(fail)
}

impl DefinitionPlanRepository {
    pub fn replay_project_submission(
        &self,
        request: &str,
        target: Option<&str>,
        review: &DefinitionReviewBundle,
        initiative: Option<ProjectPlanInitiativeRequest<'_>>,
    ) -> Result<Option<ProjectPlanReceipt>, ProjectStorageError> {
        let identity = SubmissionIdentity::new(target, review, initiative, None)?;
        self.with_read(|db| replay(db, request, &identity))
    }

    pub fn replay_project_tool_submission(
        &self,
        request: &str,
        raw_digest: &str,
        check_shape: impl FnOnce(&ProjectPlanVersion) -> Result<(), crate::error::ErrorInput>,
        legacy_input: impl FnOnce() -> Result<ProjectPlanReplayInput, crate::error::ErrorInput>,
    ) -> Result<Option<ProjectPlanReceipt>, crate::error::ErrorInput> {
        use crate::error::ErrorInput;
        let Some(stored) = self
            .with_read(|db| recorded_submission(db, request))
            .map_err(ErrorInput::source)?
        else {
            return Ok(None);
        };
        let Some(original) = &stored.raw_digest else {
            let input = legacy_input()?;
            let initiative = input
                .initiative
                .as_ref()
                .map(|(id, predecessors)| (id.as_str(), predecessors.as_slice()));
            let identity =
                SubmissionIdentity::new(input.target.as_deref(), &input.review, initiative, None)
                    .map_err(ErrorInput::source)?;
            return stored
                .replay(&identity)
                .map(Some)
                .map_err(ErrorInput::source);
        };
        if original != raw_digest {
            check_shape(&stored.version)?;
            return Err(ErrorInput::source(request_mismatch()));
        }
        let initiative =
            recorded_initiative(stored.initiative.as_deref()).map_err(ErrorInput::source)?;
        Ok(Some(ProjectPlanReceipt {
            version: stored.version,
            initiative_plan_id: initiative.map(|(id, _)| id),
        }))
    }

    pub fn project_submission_basis(
        &self,
        request: &str,
        target: Option<&str>,
        review: &DefinitionReviewBundle,
        initiative: Option<ProjectPlanInitiativeRequest<'_>>,
        raw_digest: Option<&str>,
    ) -> Result<Option<String>, ProjectStorageError> {
        let identity = SubmissionIdentity::new(target, review, initiative, raw_digest)?;
        self.with_read(|db| request_basis(db, request, &identity))
    }

    pub fn reserve_project_submission(
        &self,
        request: &str,
        target: Option<&str>,
        review: &DefinitionReviewBundle,
        initiative: Option<ProjectPlanInitiativeRequest<'_>>,
        raw_digest: Option<&str>,
        material: &str,
    ) -> Result<String, ProjectStorageError> {
        let identity = SubmissionIdentity::new(target, review, initiative, raw_digest)?;
        self.with_write(|db| bind_request(db, request, &identity, material))
    }

    pub fn publish_project_submission(
        &self,
        submission: ProjectPlanSubmission<'_>,
        before_commit: impl FnOnce() -> Result<(), crate::error::ErrorInput>,
        publish_bound: impl FnMut(&ProjectPlanVersion, &str),
    ) -> Result<ProjectPlanVersion, ProjectStorageError> {
        self.publish_project_submission_with_initiative(
            submission,
            None,
            None,
            before_commit,
            publish_bound,
        )
    }

    pub fn publish_project_submission_with_initiative(
        &self,
        submission: ProjectPlanSubmission<'_>,
        admission: Option<crate::initiative_plan::InitiativeMemberAdmission<'_>>,
        raw_digest: Option<&str>,
        before_commit: impl FnOnce() -> Result<(), crate::error::ErrorInput>,
        mut publish_bound: impl FnMut(&ProjectPlanVersion, &str),
    ) -> Result<ProjectPlanVersion, ProjectStorageError> {
        let initiative = admission
            .as_ref()
            .map(|item| (item.initiative_plan_id, item.direct_predecessors));
        let identity =
            SubmissionIdentity::new(submission.target, submission.review, initiative, raw_digest)?;
        let review_json = serde_json::to_string(submission.review).map_err(fail)?;
        let fingerprint = format!(
            "definition-review:{:x}",
            Sha256::digest(review_json.as_bytes())
        );
        let (version, _) = self.with_write_then(|db| {
            if let Some(receipt) = replay(db, submission.request_id, &identity)? {
                return Ok((receipt.version, Vec::new()));
            }
            require_plan_turn_admission(db, submission.source_session, submission.source_turn)?;
            let bound_material = bind_request(db, submission.request_id, &identity, submission.material_commit)?;
            if bound_material != submission.material_commit {
                return Err(fail(reject_plan("Plan validation material changed", "plan-material-mismatch")));
            }
            let (plan, sequence) = if let Some(target) = submission.target {
                if plan_abandoned(db, target)? {
                    return Err(fail(reject_plan("Plan is abandoned; create a new plan", "plan-terminal")));
                }
                let sequence = db.query_row(
                    "SELECT coalesce(max(sequence),0)+1 FROM definition_plan_project_versions WHERE plan_id=?1",
                    [target],
                    |row| row.get(0),
                ).map_err(fail)?;
                (target.to_owned(), sequence)
            } else {
                let plan = format!("plan:{}", uuid::Uuid::new_v4());
                db.execute("INSERT INTO definition_plan_projects
                            (plan_id,creation_sequence,abandoned,save_admitted,target_change_id)
                            SELECT ?1,coalesce(max(creation_sequence),0)+1,0,0,NULL
                            FROM definition_plan_projects", [&plan]).map_err(fail)?;
                (plan, 1)
            };
            let id = format!("project-plan-version:{}", uuid::Uuid::new_v4());
            submission.review.documents.pin_plan_references(db, &id).map_err(fail)?;
            db.execute(
                "INSERT INTO definition_plan_project_versions
                    (version_id,plan_id,sequence,review_json,fingerprint,material_commit,source_ref,verified,intent)
                 VALUES(?1,?2,?3,?4,?5,?6,?7,1,'create')",
                (&id,&plan,sequence,&review_json,&fingerprint,submission.material_commit,submission.source_ref),
            ).map_err(fail)?;
            db.execute(
                "UPDATE definition_plan_project_receipts SET version_id=?1,
                    raw_payload_digest=coalesce(raw_payload_digest,?3) WHERE request_id=?2",
                (&id,submission.request_id,raw_digest),
            ).map_err(fail)?;
            if let Some(session) = submission.source_session {
                db.execute(
                    "INSERT INTO definition_plan_session_links(session_id,plan_id)
                     SELECT id,?1 FROM sessions WHERE id=?2
                     ON CONFLICT(session_id,plan_id) DO NOTHING",
                    (&plan,session),
                ).map_err(fail)?;
            }
            if let (Some(session), Some(turn)) = (submission.source_session, submission.source_turn) {
                db.execute("INSERT INTO definition_plan_version_sources(request_id,turn_id)
                    SELECT ?1,id FROM turns WHERE id=?2 AND session_id=?3",
                    (submission.request_id,turn.as_str(),session)).map_err(fail)?;
            }
            if let Some(admission) = admission {
                crate::initiative_plan::admit_plan_member(
                    db,
                    &self.project,
                    admission.initiative_plan_id,
                    &plan,
                    &id,
                    admission.direct_predecessors,
                    admission.basis,
                )?;
            }
            let sessions = linked_sessions(db, &plan)?;
            before_commit().map_err(fail)?;
            Ok((ProjectPlanVersion {
                version_id: id,
                plan_id: plan,
                sequence,
                fingerprint,
                schema_binding: submission.review.schema_binding.clone(),
                review: submission.review.clone(),
                material_commit: Some(submission.material_commit.into()),
                source_ref: Some(submission.source_ref.into()),
                verified: true,
            }, sessions))
        }, |(version, sessions)| {
            for session in sessions {
                publish_bound(version, session);
            }
        })?;
        Ok(version)
    }

    pub fn project_plan_versions(
        &self,
        plan: &str,
    ) -> Result<(bool, Vec<ProjectPlanVersion>), ProjectStorageError> {
        self.with_read(|db| {
            let snapshot = crate::project_storage::read_transaction(db).map_err(fail)?;
            let terminal = plan_abandoned(&snapshot, plan)?;
            let versions = snapshot.prepare(&format!(
                "SELECT {COLUMNS} FROM definition_plan_project_versions v WHERE v.plan_id=?1 AND v.intent='create' ORDER BY v.sequence"
            )).map_err(fail)?
                .query_map([plan], version).map_err(fail)?
                .collect::<rusqlite::Result<Vec<_>>>().map_err(fail)?;
            snapshot.commit().map_err(fail)?;
            Ok((terminal, versions))
        })
    }

    pub fn latest_project_plan_version(
        &self,
        plan: &str,
    ) -> Result<Option<ProjectPlanVersion>, ProjectStorageError> {
        self.with_read(|db| {
            db.query_row(
                &format!(
                    "SELECT {COLUMNS} FROM definition_plan_project_versions v
                     WHERE v.plan_id=?1 AND v.intent='create'
                     ORDER BY v.sequence DESC LIMIT 1"
                ),
                [plan],
                version,
            )
            .optional()
            .map_err(fail)
        })
    }

    pub fn project_plan_linked_sessions(&self) -> Result<Vec<String>, ProjectStorageError> {
        self.with_read(|db| {
            db.prepare(
                "SELECT DISTINCT session_id FROM definition_plan_session_links ORDER BY session_id",
            )
            .map_err(fail)?
            .query_map([], |row| row.get(0))
            .map_err(fail)?
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(fail)
        })
    }

    pub fn require_create_intent_project_plan(
        &self,
        plan: &str,
    ) -> Result<(), ProjectStorageError> {
        self.with_read(|db| {
            let target: Option<String> = db
                .query_row(
                    "SELECT target_change_id FROM definition_plan_projects WHERE plan_id=?1",
                    [plan],
                    |row| row.get(0),
                )
                .optional()
                .map_err(fail)?
                .ok_or_else(|| {
                    fail(reject_plan(
                        "Plan is unavailable in this Project",
                        "plan-target-mismatch",
                    ))
                })?;
            if target.is_some() {
                return Err(fail(reject_plan(
                    "This plan belongs to an existing Change and accepts revision submissions only",
                    "plan-target-mismatch",
                )));
            }
            Ok(())
        })
    }

    pub fn has_linked_project_plan(&self, session: &str) -> Result<bool, ProjectStorageError> {
        self.with_read(|db| {
            db.query_row(
                "SELECT EXISTS(SELECT 1 FROM definition_plan_session_links l
                 JOIN definition_plan_projects p USING(plan_id)
                 WHERE l.session_id=?1 AND p.abandoned=0 AND p.target_change_id IS NULL)",
                [session],
                |row| row.get(0),
            )
            .map_err(fail)
        })
    }

    pub fn linked_project_plans(
        &self,
        session: &str,
    ) -> Result<Vec<ProjectPlanEntry>, ProjectStorageError> {
        self.with_read(|db| {
            let mut statement = db
                .prepare(&format!(
                    "SELECT {COLUMNS},p.creation_sequence,p.abandoned,p.save_admitted,
                            EXISTS(SELECT 1 FROM definition_plan_project_confirmations c
                                   WHERE c.version_id=v.version_id),
                            CASE WHEN origin.id IS NOT NULL THEN src.anchor_json END
                 {LINKED_LATEST} AND v.version_id IS NOT NULL
                 ORDER BY p.creation_sequence"
                ))
                .map_err(fail)?;
            statement
                .query_map([session], |row| {
                    Ok(ProjectPlanEntry {
                        version: version(row)?,
                        creation_sequence: row.get(8)?,
                        abandoned: row.get(9)?,
                        save_admitted: row.get(10)?,
                        version_confirmed: row.get(11)?,
                        source_anchor: row
                            .get::<_, Option<String>>(12)?
                            .map(|raw| {
                                serde_json::from_str(&raw).map_err(|error| {
                                    rusqlite::Error::FromSqlConversionFailure(
                                        12,
                                        rusqlite::types::Type::Text,
                                        Box::new(error),
                                    )
                                })
                            })
                            .transpose()?,
                    })
                })
                .map_err(fail)?
                .collect::<rusqlite::Result<Vec<_>>>()
                .map_err(fail)
        })
    }

    pub fn project_plan_version(
        &self,
        version_id: &str,
    ) -> Result<Option<ProjectPlanVersion>, ProjectStorageError> {
        self.with_read(|db| {
            db.query_row(
                &format!(
                    "SELECT {COLUMNS} FROM definition_plan_project_versions v WHERE v.version_id=?1 AND v.intent='create'"
                ),
                [version_id],
                version,
            )
            .optional()
            .map_err(fail)
        })
    }

    pub fn project_plan_is_abandoned(&self, plan: &str) -> Result<bool, ProjectStorageError> {
        self.with_read(|db| plan_abandoned(db, plan))
    }

    pub fn require_editable_project_plan(&self, plan: &str) -> Result<(), ProjectStorageError> {
        self.with_read(|db| {
            if plan_abandoned(db, plan)? {
                return Err(fail(reject_plan(
                    "Plan is abandoned; create a new plan",
                    "plan-terminal",
                )));
            }
            Ok(())
        })
    }

    pub fn project_plan_sessions(&self, plan: &str) -> Result<Vec<String>, ProjectStorageError> {
        self.with_read(|db| linked_sessions(db, plan))
    }

    pub fn abandon_project_plan(
        &self,
        plan: &str,
        mut publish_changed: impl FnMut(&str),
    ) -> Result<(), ProjectStorageError> {
        self.with_write_then(|db| {
            let target: Option<String> = db
                .query_row(
                    "SELECT target_change_id FROM definition_plan_projects WHERE plan_id=?1",
                    [plan],
                    |row| row.get(0),
                )
                .optional()
                .map_err(fail)?
                .ok_or_else(|| {
                    fail(reject_plan(
                        "Plan is unavailable in this Project",
                        "plan-target-mismatch",
                    ))
                })?;
            if target.is_some() {
                return Err(fail(reject_plan(
                    "Revision plans are withdrawn through their exact decision",
                    "plan-terminal",
                )));
            }
            let affected = db.execute(
                "UPDATE definition_plan_projects SET abandoned=1 WHERE plan_id=?1 AND save_admitted=0 AND abandoned=0",
                [plan],
            ).map_err(fail)?;
            if affected != 1 {
                let already_abandoned = db.query_row(
                    "SELECT EXISTS(SELECT 1 FROM definition_plan_projects WHERE plan_id=?1 AND abandoned=1 AND save_admitted=0)",
                    [plan],
                    |row| row.get::<_, bool>(0),
                ).map_err(fail)?;
                if already_abandoned {
                    return Ok(Vec::new());
                }
                return Err(fail(reject_plan("This plan cannot be abandoned", "plan-terminal")));
            }
            linked_sessions(db, plan)
        }, |sessions| {
            for session in sessions {
                publish_changed(session);
            }
        })?;
        Ok(())
    }
}

#[cfg(test)]
mod publication_tests;
#[cfg(test)]
mod tests;
