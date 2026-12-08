use super::*;
use crate::session::ProjectPlanConfirmation;

pub(super) fn confirmation_digest(
    input: &InitiativeConfirmation<'_>,
    resolved: &[InitiativeConfirmationMember],
) -> Result<String, ProjectStorageError> {
    drafts::canonical_payload(&serde_json::json!({
        "kind": "initiative-confirm",
        "initiativePlanId": input.initiative_plan_id,
        "versionId": input.version_id,
        "fingerprint": input.fingerprint,
        "resolved": resolved.iter().map(|item| serde_json::json!({
            "memberKey": item.member_key,
            "changeId": item.change_id,
        })).collect::<Vec<_>>(),
        "skipped": input.skipped,
    }))
}

pub(super) fn confirmation_receipt(
    db: &Connection,
    command: &str,
    plan: &str,
    version: &str,
    fingerprint: &str,
) -> Result<Option<Initiative>, ProjectStorageError> {
    let stored: Option<(String, String)> = db
        .query_row(
            "SELECT operation,result_json FROM initiative_command_receipts WHERE command_id=?1",
            [command],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(fail)?;
    let Some((operation, result)) = stored else {
        return Ok(None);
    };
    if operation == "confirm" {
        let initiative: Initiative = serde_json::from_str(&result).map_err(fail)?;
        if initiative.current_version.as_ref().is_some_and(|current|
            current.draft_version_id == version && current.draft_fingerprint == fingerprint
        ) && db.query_row(
            "SELECT EXISTS(SELECT 1 FROM initiative_plan_versions WHERE initiative_id=?1 AND version_id=?2)",
            (plan, version), |row| row.get::<_, bool>(0),
        ).map_err(fail)? {
            return Ok(Some(initiative));
        }
    }
    Err(fail(reject(
        "The command identity already binds a different initiative payload",
        "initiative-request-mismatch",
        "commandId",
    )))
}

pub(super) fn create_member_drafts(
    db: &Connection,
    project: &ProjectId,
    candidate: &InitiativePlanVersion,
    command: &str,
    creation: InitiativeDraftCreation<'_>,
) -> Result<Vec<InitiativeConfirmationMember>, ProjectStorageError> {
    let missing = || {
        fail(reject(
            "A new member requires its exact active Plan",
            "initiative-member-missing",
            "members",
        ))
    };
    creation
        .member_keys
        .iter()
        .map(|key| {
            let member = candidate
                .members
                .iter()
                .find(|member| member.member.key() == *key)
                .ok_or_else(missing)?;
            let InitiativeMemberRef::Plan {
                plan_id,
                version_id,
            } = &member.member
            else {
                return Err(missing());
            };
            let change = ProjectPlanConfirmation::create_member_in(
                db,
                project,
                command,
                plan_id,
                version_id,
                creation.observation,
                creation.principle_keys,
                creation.governance_pin,
            )?;
            Ok(InitiativeConfirmationMember {
                member_key: key.clone(),
                change_id: change.as_str().to_owned(),
            })
        })
        .collect()
}
