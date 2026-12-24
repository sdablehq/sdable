use super::project_plans::{COLUMNS, plan_abandoned, version};
use super::*;
use crate::{
    authority::ChangeId, initiative_plan::InitiativeMembershipLink,
    session::DefinitionConfirmationBasis,
};

#[derive(Debug)]
pub enum ProjectPlanConfirmationRoute<T> {
    Individual(T),
    Initiative(InitiativeMembershipLink),
    Unavailable,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectPlanConfirmation {
    pub command_id: String,
    pub version: ProjectPlanVersion,
    pub action_execution_id: crate::action::ActionExecutionId,
    pub change_id: Option<ChangeId>,
    pub last_error: Option<serde_json::Value>,
}

impl ProjectPlanConfirmation {
    pub fn creation_command(&self) -> crate::authority::CommandId {
        creation_command(&self.command_id)
    }

    pub fn action_id(&self) -> crate::action::ActionExecutionId {
        self.action_execution_id.clone()
    }

    pub fn basis(&self) -> Result<DefinitionConfirmationBasis, ProjectStorageError> {
        let material = self.version.material_commit.clone().ok_or_else(|| {
            fail(reject_plan(
                "Plan material is unavailable",
                "plan-material-unavailable",
            ))
        })?;
        Ok(DefinitionConfirmationBasis {
            change_revision: 0,
            workspace_head: material,
        })
    }
}

pub(super) fn creation_command(command: &str) -> crate::authority::CommandId {
    format!("create-project-plan:{command}").into()
}

fn confirmation(
    db: &Connection,
    command: &str,
) -> Result<Option<ProjectPlanConfirmation>, ProjectStorageError> {
    db.query_row(
        &format!(
            "SELECT {COLUMNS},c.command_id,c.change_id,c.error_json,c.action_execution_id
                  FROM definition_plan_project_confirmations c
                  JOIN definition_plan_project_versions v USING(version_id)
                  WHERE c.command_id=?1"
        ),
        [command],
        decode_confirmation,
    )
    .optional()
    .map_err(fail)
}

fn decode_confirmation(row: &rusqlite::Row<'_>) -> rusqlite::Result<ProjectPlanConfirmation> {
    Ok(ProjectPlanConfirmation {
        version: version(row)?,
        command_id: row.get(8)?,
        action_execution_id: row.get::<_, String>(11)?.into(),
        change_id: row.get::<_, Option<String>>(9)?.map(ChangeId::from),
        last_error: row
            .get::<_, Option<String>>(10)?
            .map(|raw| {
                serde_json::from_str(&raw).map_err(|error| {
                    rusqlite::Error::FromSqlConversionFailure(
                        10,
                        rusqlite::types::Type::Text,
                        Box::new(error),
                    )
                })
            })
            .transpose()?,
    })
}

fn replay(
    db: &Connection,
    plan: &str,
    version_id: &str,
    fingerprint: &str,
    command: &str,
) -> Result<Option<ProjectPlanConfirmation>, ProjectStorageError> {
    let saved = confirmation(db, command)?;
    if saved.as_ref().is_some_and(|saved| {
        saved.version.plan_id != plan
            || saved.version.version_id != version_id
            || saved.version.fingerprint != fingerprint
    }) {
        return Err(fail(reject_plan(
            "Plan confirmation does not match the admitted version",
            "plan-version-mismatch",
        )));
    }
    Ok(saved)
}

fn confirmation_route(
    db: &Connection,
    plan: &str,
    version_id: &str,
    fingerprint: &str,
) -> Result<ProjectPlanConfirmationRoute<ProjectPlanVersion>, ProjectStorageError> {
    let abandoned = plan_abandoned(db, plan)?;
    let (exact, available) = db.query_row(
        &format!(
            "SELECT {COLUMNS},
                    v.sequence=(SELECT max(sequence) FROM definition_plan_project_versions WHERE plan_id=?1)
                    AND NOT EXISTS(SELECT 1 FROM definition_plan_project_confirmations WHERE version_id=?2)
             FROM definition_plan_project_versions v
             WHERE v.version_id=?2 AND v.plan_id=?1 AND v.intent='create' AND v.fingerprint=?3 AND v.verified=1"
        ),
        (plan, version_id, fingerprint),
        |row| Ok((version(row)?, row.get::<_, bool>(8)?)),
    )
    .optional()
    .map_err(fail)?
    .ok_or_else(|| fail(reject_plan(
        "The plan, version and fingerprint do not identify a verified proposal",
        "plan-version-mismatch",
    )))?;
    if !available || abandoned {
        return Ok(ProjectPlanConfirmationRoute::Unavailable);
    }
    Ok(
        match crate::initiative_plan::membership_for_plan_in(db, plan)? {
            Some(link) => ProjectPlanConfirmationRoute::Initiative(link),
            None => ProjectPlanConfirmationRoute::Individual(exact),
        },
    )
}

fn bind_target(
    db: &Connection,
    command: &str,
    change: &ChangeId,
) -> Result<(), ProjectStorageError> {
    let affected = db
        .execute(
            "UPDATE definition_plan_project_confirmations SET change_id=?1
                 WHERE command_id=?2 AND (change_id IS NULL OR change_id=?1)",
            (change.as_str(), command),
        )
        .map_err(fail)?;
    if affected != 1 {
        return Err(fail(reject_plan(
            "Plan confirmation target mismatch",
            "plan-target-mismatch",
        )));
    }
    Ok(())
}

fn record_confirmation(
    db: &Connection,
    command: &str,
    confirmed: ProjectPlanVersion,
) -> Result<ProjectPlanConfirmation, ProjectStorageError> {
    let action_execution_id: crate::action::ActionExecutionId =
        format!("project-plan-save:{command}").into();
    db.execute(
        "INSERT INTO definition_plan_project_confirmations
         (command_id,plan_id,version_id,action_execution_id) VALUES(?1,?2,?3,?4)",
        (
            command,
            &confirmed.plan_id,
            &confirmed.version_id,
            action_execution_id.as_str(),
        ),
    )
    .map_err(fail)?;
    db.execute(
        "UPDATE definition_plan_projects SET save_admitted=1 WHERE plan_id=?1",
        [&confirmed.plan_id],
    )
    .map_err(fail)?;
    Ok(ProjectPlanConfirmation {
        command_id: command.into(),
        version: confirmed,
        action_execution_id,
        change_id: None,
        last_error: None,
    })
}

impl ProjectPlanConfirmation {
    fn create_target_in(
        &self,
        db: &Connection,
        project: &ProjectId,
        observation: &crate::authority::DraftGitObservation,
        principles: &[String],
        pin: Option<&str>,
    ) -> Result<crate::authority::ChangeRecord, ProjectStorageError> {
        let review = &self.version.review;
        let title = review
            .title
            .as_deref()
            .filter(|title| !title.trim().is_empty())
            .ok_or_else(|| fail("Project plan title is missing"))?;
        let source_session = db
            .query_row(
                "SELECT t.session_id FROM definition_plan_project_receipts r
             JOIN definition_plan_version_sources v ON v.request_id=r.request_id
             JOIN turns t ON t.id=v.turn_id WHERE r.version_id=?1",
                [&self.version.version_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(fail)?;
        crate::authority::create_observed_draft_in(
            db,
            project,
            self.creation_command(),
            crate::authority::CreateChangeInput {
                source_session,
                title: title.to_owned(),
                description: review.description.clone(),
                draft_originals: review
                    .documents
                    .references
                    .iter()
                    .map(|r| r.original.clone())
                    .collect(),
                legacy_scope: review.legacy_scope.clone(),
                pending_workflow: !review.is_legacy_standalone(),
                destination_ref: Some(observation.ref_name.clone()),
                principle_keys: principles.to_vec(),
                ..Default::default()
            },
            observation,
            pin,
        )
        .map_err(fail)
    }

    pub fn create_target(
        &self,
        authority: &mut crate::authority_storage::AuthorityRepository,
        project: &ProjectId,
        observation: &crate::authority::DraftGitObservation,
        pin: Option<&str>,
    ) -> Result<crate::authority::ChangeRecord, ProjectStorageError> {
        let tx = authority
            .begin_project_write(project, crate::project_storage::BeginWritePolicy::ORDINARY)
            .map_err(fail)?;
        let target = self.create_target_in(&tx, project, observation, &[], pin)?;
        tx.commit().map_err(fail)?;
        Ok(target)
    }

    pub fn member_command(group_command: &str, plan: &str) -> String {
        format!("initiative-plan-save:{group_command}:{plan}")
    }
}

fn admit_exact_member(
    db: &Connection,
    plan: &str,
    version_id: &str,
    fingerprint: &str,
    command: &str,
) -> Result<ProjectPlanConfirmation, ProjectStorageError> {
    if let Some(saved) = replay(db, plan, version_id, fingerprint, command)? {
        return Ok(saved);
    }
    let exact = db
        .query_row(
            &format!(
                "SELECT {COLUMNS} FROM definition_plan_project_versions v
                JOIN definition_plan_projects p ON p.plan_id=v.plan_id
                WHERE v.plan_id=?1 AND v.version_id=?2 AND v.intent='create' AND v.verified=1
                  AND v.fingerprint=?3 AND p.abandoned=0 AND p.save_admitted=0"
            ),
            (plan, version_id, fingerprint),
            version,
        )
        .optional()
        .map_err(fail)?
        .ok_or_else(|| {
            fail(reject_plan(
                "The exact member Plan is no longer available for confirmation",
                "initiative-member-conflict",
            ))
        })?;
    record_confirmation(db, command, exact)
}

impl DefinitionPlanRepository {
    pub fn replay_project_plan_confirmation(
        &self,
        plan: &str,
        version_id: &str,
        fingerprint: &str,
        command: &str,
    ) -> Result<Option<ProjectPlanConfirmation>, ProjectStorageError> {
        self.with_read(|db| replay(db, plan, version_id, fingerprint, command))
    }

    pub fn project_plan_confirmation_route(
        &self,
        plan: &str,
        version_id: &str,
        fingerprint: &str,
    ) -> Result<ProjectPlanConfirmationRoute<ProjectPlanVersion>, ProjectStorageError> {
        self.with_read(|db| {
            let snapshot = crate::project_storage::read_transaction(db).map_err(fail)?;
            let result = confirmation_route(&snapshot, plan, version_id, fingerprint)?;
            snapshot.commit().map_err(fail)?;
            Ok(result)
        })
    }

    pub fn admit_project_plan_confirmation(
        &self,
        plan: &str,
        version_id: &str,
        fingerprint: &str,
        command: &str,
    ) -> Result<ProjectPlanConfirmationRoute<ProjectPlanConfirmation>, ProjectStorageError> {
        self.with_write(|db| {
            if let Some(saved) = replay(db, plan, version_id, fingerprint, command)? {
                return Ok(ProjectPlanConfirmationRoute::Individual(saved));
            }
            let confirmed = match confirmation_route(db, plan, version_id, fingerprint)? {
                ProjectPlanConfirmationRoute::Individual(confirmed) => confirmed,
                ProjectPlanConfirmationRoute::Initiative(link) => {
                    return Ok(ProjectPlanConfirmationRoute::Initiative(link));
                }
                ProjectPlanConfirmationRoute::Unavailable => {
                    return Ok(ProjectPlanConfirmationRoute::Unavailable);
                }
            };
            Ok(ProjectPlanConfirmationRoute::Individual(
                record_confirmation(db, command, confirmed)?,
            ))
        })
    }

    pub fn admit_initiative_member_confirmation(
        &self,
        plan: &str,
        version_id: &str,
        fingerprint: &str,
        command: &str,
    ) -> Result<ProjectPlanConfirmation, ProjectStorageError> {
        self.with_write(|db| admit_exact_member(db, plan, version_id, fingerprint, command))
    }

    pub fn project_plan_confirmation(
        &self,
        command: &str,
    ) -> Result<Option<ProjectPlanConfirmation>, ProjectStorageError> {
        self.with_read(|db| confirmation(db, command))
    }

    pub fn project_plan_confirmation_for_change(
        &self,
        change: &ChangeId,
    ) -> Result<Option<ProjectPlanConfirmation>, ProjectStorageError> {
        self.with_read(|db| {
            db.query_row(
                &format!(
                    "SELECT {COLUMNS},c.command_id,c.change_id,c.error_json,c.action_execution_id
                     FROM definition_plan_project_confirmations c
                     JOIN definition_plan_project_versions v USING(version_id)
                     WHERE c.change_id=?1"
                ),
                [change.as_str()],
                decode_confirmation,
            )
            .optional()
            .map_err(fail)
        })
    }

    pub fn confirmations_for_project_plan(
        &self,
        plan: &str,
    ) -> Result<Vec<ProjectPlanConfirmation>, ProjectStorageError> {
        self.with_read(|db| {
            db.prepare(&format!(
                "SELECT {COLUMNS},c.command_id,c.change_id,c.error_json,c.action_execution_id
                 FROM definition_plan_project_confirmations c
                 JOIN definition_plan_project_versions v USING(version_id)
                 WHERE c.plan_id=?1 ORDER BY v.sequence,c.command_id"
            ))
            .map_err(fail)?
            .query_map([plan], decode_confirmation)
            .map_err(fail)?
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(fail)
        })
    }

    pub fn bind_project_plan_confirmation_target(
        &self,
        command: &str,
        change: &ChangeId,
    ) -> Result<(), ProjectStorageError> {
        self.with_write(|db| bind_target(db, command, change))
    }

    pub fn record_project_plan_confirmation_error(
        &self,
        command: &str,
        error: Option<&crate::error::ScopedError>,
    ) -> Result<(), ProjectStorageError> {
        let raw = error.map(|e| {
            serde_json::json!({
                "code": e.code, "message": e.technical_detail, "data": e.diagnostic_data()
            })
            .to_string()
        });
        self.with_write(|db| {
            db.execute("UPDATE definition_plan_project_confirmations SET error_json=?1 WHERE command_id=?2",
                (raw,command)).map_err(fail)?;
            Ok(())
        })
    }
}
