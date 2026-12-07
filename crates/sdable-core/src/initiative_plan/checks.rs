use super::*;
use rusqlite::OptionalExtension;

pub const CANVAS_CHECK_PREFIX: &str = "initiative-canvas:";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InitiativeCheckMemberResult {
    pub member_key: String,
    pub basis_fingerprint: String,
    pub status: String,
    pub reused: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub diagnostics: Vec<serde_json::Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InitiativeCheckProgress {
    pub total: i64,
    pub passed: i64,
    pub conflict: i64,
    pub not_executed: i64,
    pub reused: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InitiativeCheckResult {
    pub check_id: String,
    pub initiative_id: String,
    pub version_id: String,
    pub target_commit: String,
    pub destination_ref: String,
    pub workflow: String,
    pub fingerprint: String,
    pub status: String,
    pub members: Vec<InitiativeCheckMemberResult>,
    pub progress: InitiativeCheckProgress,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub diagnostics: Vec<serde_json::Value>,
}

pub struct InitiativeCheckRecord<'a> {
    pub initiative_id: &'a str,
    pub version_id: &'a str,
    pub target_commit: &'a str,
    pub destination_ref: &'a str,
    pub workflow: &'a str,
    pub fingerprint: &'a str,
    pub status: &'a str,
    pub members: &'a [InitiativeCheckMemberResult],
    pub diagnostics: &'a [serde_json::Value],
}

impl InitiativePlanRepository {
    pub fn find_check(
        &self,
        initiative: &str,
        fingerprint: &str,
    ) -> Result<Option<InitiativeCheckResult>, ProjectStorageError> {
        self.with_read(|db| {
            let check_id: Option<String> = db
                .query_row(
                    "SELECT check_id FROM initiative_checks
                     WHERE initiative_id=?1 AND fingerprint=?2",
                    (initiative, fingerprint),
                    |row| row.get(0),
                )
                .optional()
                .map_err(fail)?;
            check_id
                .map(|check_id| read_check(db, &check_id))
                .transpose()
        })
    }

    pub fn read_check(&self, check_id: &str) -> Result<InitiativeCheckResult, ProjectStorageError> {
        self.with_read(|db| read_check(db, check_id))
    }

    pub fn latest_check(
        &self,
        initiative: &str,
    ) -> Result<Option<InitiativeCheckResult>, ProjectStorageError> {
        self.with_read(|db| {
            let check_id: Option<String> = db
                .query_row(
                    "SELECT check_id FROM initiative_checks
                     WHERE initiative_id=?1 AND fingerprint NOT GLOB ?2
                     ORDER BY creation_sequence DESC LIMIT 1",
                    (initiative, format!("{CANVAS_CHECK_PREFIX}*")),
                    |row| row.get(0),
                )
                .optional()
                .map_err(fail)?;
            check_id
                .map(|check_id| read_check(db, &check_id))
                .transpose()
        })
    }

    pub fn record_check(
        &self,
        record: InitiativeCheckRecord<'_>,
    ) -> Result<InitiativeCheckResult, ProjectStorageError> {
        if !matches!(record.status, "passed" | "conflict") {
            return Err(fail(reject(
                "An initiative check result is passed or in conflict",
                "initiative-check-status",
                "status",
            )));
        }
        for member in record.members {
            if !matches!(
                member.status.as_str(),
                "passed" | "conflict" | "notExecuted"
            ) {
                return Err(fail(reject(
                    "An initiative member check is passed, in conflict or not executed",
                    "initiative-check-status",
                    "members",
                )));
            }
        }
        self.with_write(|db| {
            if let Some(check_id) = db
                .query_row(
                    "SELECT check_id FROM initiative_checks
                     WHERE initiative_id=?1 AND fingerprint=?2",
                    (record.initiative_id, record.fingerprint),
                    |row| row.get::<_, String>(0),
                )
                .optional()
                .map_err(fail)?
            {
                return read_check(db, &check_id);
            }
            let progress = progress(record.members);
            let diagnostics_json = serde_json::to_string(record.diagnostics).map_err(fail)?;
            let progress_json = serde_json::to_string(&progress).map_err(fail)?;
            let check_id = format!("initiative-check:{}", uuid::Uuid::new_v4());
            db.execute(
                "INSERT INTO initiative_checks
                    (check_id,initiative_id,version_id,target_commit,destination_ref,workflow,
                     fingerprint,status,diagnostics_json,progress_json,creation_sequence)
                 SELECT ?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,coalesce(max(creation_sequence),0)+1
                 FROM initiative_checks",
                (
                    &check_id,
                    record.initiative_id,
                    record.version_id,
                    record.target_commit,
                    record.destination_ref,
                    record.workflow,
                    record.fingerprint,
                    record.status,
                    &diagnostics_json,
                    &progress_json,
                ),
            )
            .map_err(fail)?;
            let mut statement = db
                .prepare(
                    "INSERT INTO initiative_check_members
                        (check_id,initiative_id,member_key,basis_fingerprint,status,reused,
                         diagnostics_json)
                     VALUES(?1,?2,?3,?4,?5,?6,?7)",
                )
                .map_err(fail)?;
            for member in record.members {
                let member_diagnostics =
                    serde_json::to_string(&member.diagnostics).map_err(fail)?;
                statement
                    .execute((
                        &check_id,
                        record.initiative_id,
                        &member.member_key,
                        &member.basis_fingerprint,
                        &member.status,
                        member.reused,
                        member_diagnostics,
                    ))
                    .map_err(fail)?;
            }
            read_check(db, &check_id)
        })
    }

    pub fn matching_member_basis(
        &self,
        initiative: &str,
        basis_fingerprint: &str,
    ) -> Result<Option<InitiativeCheckMemberResult>, ProjectStorageError> {
        self.with_read(|db| {
            db.query_row(
                "SELECT m.member_key,m.basis_fingerprint,m.status,m.reused,m.diagnostics_json
                 FROM initiative_check_members m
                 JOIN initiative_checks c ON c.check_id=m.check_id
                 WHERE m.initiative_id=?1 AND m.basis_fingerprint=?2
                   AND m.status = 'passed'
                 ORDER BY c.creation_sequence DESC LIMIT 1",
                (initiative, basis_fingerprint),
                member_row,
            )
            .optional()
            .map_err(fail)
        })
    }
}

fn member_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<InitiativeCheckMemberResult> {
    let diagnostics_json: String = row.get(4)?;
    let diagnostics: Vec<serde_json::Value> =
        serde_json::from_str(&diagnostics_json).map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(
                4,
                rusqlite::types::Type::Text,
                Box::new(error),
            )
        })?;
    Ok(InitiativeCheckMemberResult {
        member_key: row.get(0)?,
        basis_fingerprint: row.get(1)?,
        status: row.get(2)?,
        reused: row.get(3)?,
        diagnostics,
    })
}

fn progress(members: &[InitiativeCheckMemberResult]) -> InitiativeCheckProgress {
    InitiativeCheckProgress {
        total: members.len() as i64,
        passed: members
            .iter()
            .filter(|member| member.status == "passed")
            .count() as i64,
        conflict: members
            .iter()
            .filter(|member| member.status == "conflict")
            .count() as i64,
        not_executed: members
            .iter()
            .filter(|member| member.status == "notExecuted")
            .count() as i64,
        reused: members.iter().filter(|member| member.reused).count() as i64,
    }
}

pub(crate) fn check_for_version(
    db: &Connection,
    initiative: &str,
    version_id: &str,
) -> Result<Option<InitiativeCheckResult>, ProjectStorageError> {
    let check_id: Option<String> = db
        .query_row(
            "SELECT check_id FROM initiative_checks
             WHERE initiative_id=?1 AND version_id=?2 AND fingerprint NOT GLOB ?3
             ORDER BY creation_sequence DESC LIMIT 1",
            (initiative, version_id, format!("{CANVAS_CHECK_PREFIX}*")),
            |row| row.get(0),
        )
        .optional()
        .map_err(fail)?;
    check_id
        .map(|check_id| read_check(db, &check_id))
        .transpose()
}

fn read_check(
    db: &Connection,
    check_id: &str,
) -> Result<InitiativeCheckResult, ProjectStorageError> {
    let row = db
        .query_row(
            "SELECT check_id,initiative_id,version_id,target_commit,destination_ref,workflow,
                    fingerprint,status,diagnostics_json,progress_json
             FROM initiative_checks WHERE check_id=?1",
            [check_id],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, String>(6)?,
                    row.get::<_, String>(7)?,
                    row.get::<_, String>(8)?,
                    row.get::<_, String>(9)?,
                ))
            },
        )
        .optional()
        .map_err(fail)?
        .ok_or_else(|| {
            fail(reject(
                "The initiative check result is unavailable",
                "initiative-check-missing",
                "checkId",
            ))
        })?;
    let diagnostics: Vec<serde_json::Value> = serde_json::from_str(&row.8).map_err(fail)?;
    let progress: InitiativeCheckProgress = serde_json::from_str(&row.9).map_err(fail)?;
    let members = db
        .prepare(
            "SELECT member_key,basis_fingerprint,status,reused,diagnostics_json
             FROM initiative_check_members WHERE check_id=?1 ORDER BY member_key",
        )
        .map_err(fail)?
        .query_map([check_id], member_row)
        .map_err(fail)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(fail)?;
    Ok(InitiativeCheckResult {
        check_id: row.0,
        initiative_id: row.1,
        version_id: row.2,
        target_commit: row.3,
        destination_ref: row.4,
        workflow: row.5,
        fingerprint: row.6,
        status: row.7,
        members,
        progress,
        diagnostics,
    })
}

#[cfg(test)]
mod tests;
