use super::*;
use crate::authority::Stage;
use rusqlite::OptionalExtension;

mod graph;
mod store;

pub(crate) fn unlink_cancelled_member(
    db: &Connection,
    project: &ProjectId,
    change: &str,
) -> Result<(), ProjectStorageError> {
    let Some(initiative) = store::initiative_for_change(db, change)? else {
        return Ok(());
    };
    let mut members = store::read_members(db, &initiative)?;
    members.retain(|member| member.change_id != change);
    for member in &mut members {
        member.depends_on.retain(|dependency| dependency != change);
    }
    store::replace_members(db, &initiative, &members)?;
    crate::orchestration::queue::refresh_initiative(db, project, &initiative)
        .map_err(ProjectStorageError::invalid_input)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InitiativeMember {
    pub change_id: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub depends_on: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InitiativeVersionSummary {
    pub version_id: String,
    pub sequence: i64,
    pub title: String,
    pub fingerprint: String,
    pub member_count: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InitiativeVersion {
    pub version_id: String,
    pub initiative_id: String,
    pub sequence: i64,
    pub title: String,
    pub description: String,
    pub fingerprint: String,
    pub members: Vec<InitiativeMember>,
    pub draft_version_id: String,
    pub draft_fingerprint: String,
}

/// The association a Project plan confirmation can navigate to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InitiativeMembershipLink {
    /// `initiative` after group confirmation, or `draft` while this Plan is a pending member.
    pub kind: String,
    pub initiative_id: String,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version_id: Option<String>,
    pub initiative_plan_id: String,
    pub initiative_plan_version_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InitiativeMemberMapping {
    pub plan_id: String,
    pub plan_version_id: String,
    pub change_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InitiativeSource {
    pub initiative_plan_id: String,
    pub version_id: String,
    pub fingerprint: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Initiative {
    pub initiative_id: String,
    pub creation_sequence: i64,
    pub title: String,
    pub description: String,
    pub abandoned: bool,
    pub source: InitiativeSource,
    pub members: Vec<InitiativeMember>,
    pub versions: Vec<InitiativeVersionSummary>,
    pub current_version: Option<InitiativeVersion>,
    pub mappings: Vec<InitiativeMemberMapping>,
}

pub struct InitiativeDraftCreation<'a> {
    pub member_keys: &'a [String],
    pub observation: &'a crate::authority::DraftGitObservation,
    pub principle_keys: &'a [String],
    pub governance_pin: Option<&'a str>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InitiativeConfirmationMember {
    pub member_key: String,
    pub change_id: String,
}

pub struct InitiativeConfirmation<'a> {
    pub command_id: &'a str,
    pub initiative_plan_id: &'a str,
    pub version_id: &'a str,
    pub fingerprint: &'a str,
    pub resolved: &'a [InitiativeConfirmationMember],
    /// Candidate member keys whose Plan was abandoned and therefore leave the confirmed graph.
    pub skipped: &'a [String],
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InitiativeEditBasis {
    pub title: String,
    pub description: String,
    pub members: Vec<InitiativeMember>,
}

pub struct InitiativeUpdate<'a> {
    pub command_id: &'a str,
    pub initiative_id: &'a str,
    pub title: &'a str,
    pub description: &'a str,
    pub members: &'a [InitiativeMember],
    pub basis: Option<&'a InitiativeEditBasis>,
}

pub struct InitiativeAbandonment<'a> {
    pub command_id: &'a str,
    pub initiative_id: &'a str,
    pub cleanup: Option<&'a [String]>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InitiativeCleanupItem {
    pub change_id: String,
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InitiativeAbandonmentResult {
    pub initiative_id: String,
    pub abandoned: bool,
    pub cleanup_requested: bool,
    pub cleanup: Vec<InitiativeCleanupItem>,
}

pub fn can_cleanup_member(stage: Stage, attempt_admitted: bool) -> bool {
    stage == Stage::Draft && !attempt_admitted
}

fn confirmation_candidate(
    db: &Connection,
    initiative_plan_id: &str,
    version_id: &str,
    fingerprint: &str,
) -> Result<(drafts::DraftRow, InitiativePlanVersion), ProjectStorageError> {
    let draft =
        drafts::draft_row(db, initiative_plan_id)?.ok_or_else(drafts::reject_missing_draft)?;
    review_scope::require_editable_target(db, &draft)?;
    let identity = match &draft.target {
        InitiativePlanTarget::Create => &draft.initiative_id,
        InitiativePlanTarget::Revise { initiative_id } => initiative_id,
    };
    let changed = || {
        fail(reject(
            "The initiative candidate changed. Read its current version before confirming.",
            "initiative-version-mismatch",
            "versionId",
        ))
    };
    let (current_plan, current_version) =
        review_scope::current_version(db, identity)?.ok_or_else(changed)?;
    if current_plan != initiative_plan_id || current_version != version_id {
        return Err(changed());
    }
    let version =
        drafts::read_version(db, initiative_plan_id, Some(version_id))?.ok_or_else(changed)?;
    if version.fingerprint != fingerprint {
        return Err(changed());
    }
    Ok((draft, version))
}

#[path = "accepted/confirmation.rs"]
mod confirmation;
use confirmation::{confirmation_digest, confirmation_receipt, create_member_drafts};

impl InitiativePlanRepository {
    pub fn current_confirmation_candidate(
        &self,
        initiative_plan_id: &str,
        version_id: &str,
        fingerprint: &str,
    ) -> Result<(InitiativePlanTarget, InitiativePlanVersion), ProjectStorageError> {
        self.with_read(|db| {
            confirmation_candidate(db, initiative_plan_id, version_id, fingerprint)
                .map(|(draft, version)| (draft.target, version))
        })
    }

    pub fn confirm_initiative(
        &self,
        input: InitiativeConfirmation<'_>,
    ) -> Result<Initiative, ProjectStorageError> {
        self.confirm(input, None)
    }

    pub fn confirm_initiative_with_drafts(
        &self,
        input: InitiativeConfirmation<'_>,
        creation: InitiativeDraftCreation<'_>,
    ) -> Result<Initiative, ProjectStorageError> {
        self.confirm(input, Some(creation))
    }

    fn confirm(
        &self,
        input: InitiativeConfirmation<'_>,
        creation: Option<InitiativeDraftCreation<'_>>,
    ) -> Result<Initiative, ProjectStorageError> {
        self.with_write(|db| {
            if let Some(stored) = confirmation_receipt(
                db,
                input.command_id,
                input.initiative_plan_id,
                input.version_id,
                input.fingerprint,
            )? {
                if creation.is_none() {
                    let digest = confirmation_digest(&input, input.resolved)?;
                    return store::receipt(db, input.command_id, "confirm", &digest)?
                        .ok_or_else(|| fail("Initiative confirmation receipt disappeared"));
                }
                return Ok(stored);
            }
            let (draft, version) = confirmation_candidate(
                db,
                input.initiative_plan_id,
                input.version_id,
                input.fingerprint,
            )?;
            let target = match &draft.target {
                InitiativePlanTarget::Create => draft.initiative_id.clone(),
                InitiativePlanTarget::Revise { initiative_id } => initiative_id.clone(),
            };
            let skip = input
                .skipped
                .iter()
                .cloned()
                .collect::<std::collections::BTreeSet<_>>();
            let new_members = creation
                .as_ref()
                .map_or(&[][..], |drafts| drafts.member_keys);
            let mut resolved_input = input.resolved.to_vec();
            if let Some(creation) = creation {
                resolved_input.extend(create_member_drafts(
                    db,
                    &self.project,
                    &version,
                    input.command_id,
                    creation,
                )?);
            }
            let digest = confirmation_digest(&input, &resolved_input)?;
            let resolved = graph::resolve_confirmation(
                db,
                &self.project,
                &version.members,
                &resolved_input,
                &target,
                new_members,
                &skip,
            )?;
            let members = graph::accepted_members(&version.members, &resolved, &skip)?;
            graph::validate_graph(&members)?;
            graph::require_membership(db, &target, &members)?;
            let source = InitiativeSource {
                initiative_plan_id: input.initiative_plan_id.to_owned(),
                version_id: version.version_id.clone(),
                fingerprint: version.fingerprint.clone(),
            };
            let source_json = serde_json::to_string(&source).map_err(fail)?;
            let toggled_create = matches!(draft.target, InitiativePlanTarget::Create);
            if toggled_create {
                db.execute(
                    "INSERT INTO initiatives
                        (initiative_id,creation_sequence,title,description,abandoned,source_json)
                     SELECT ?1,coalesce(max(creation_sequence),0)+1,?2,?3,0,?4
                     FROM initiatives",
                    (&target, &version.title, &version.description, &source_json),
                )
                .map_err(fail)?;
            } else {
                db.execute(
                    "UPDATE initiatives SET title=?2,description=?3 WHERE initiative_id=?1",
                    (&target, &version.title, &version.description),
                )
                .map_err(fail)?;
            }
            store::replace_members(db, &target, &members)?;
            crate::orchestration::queue::refresh_initiative(db, &self.project, &target)
                .map_err(fail)?;
            store::replace_mappings(db, &target, &version.members, &resolved, &skip)?;
            store::insert_initiative_version(db, &target, &version, &members)?;
            let initiative = store::read_initiative(db, &target)?;
            let result_json = serde_json::to_string(&initiative).map_err(fail)?;
            store::insert_receipt(
                db,
                input.command_id,
                &target,
                "confirm",
                &digest,
                &result_json,
            )?;
            Ok(initiative)
        })
    }

    pub fn read_initiative(&self, initiative: &str) -> Result<Initiative, ProjectStorageError> {
        self.with_read(|db| store::read_initiative(db, initiative))
    }

    pub fn individual_plan_admission(
        &self,
        plan: &str,
    ) -> Result<Option<Option<String>>, ProjectStorageError> {
        self.with_read(|db| graph::individual_plan_admission(db, plan))
    }

    /// Returns the accepted initiative this Plan already belongs to, or the active draft whose
    /// pending review contains it.
    pub fn membership_for_plan(
        &self,
        plan: &str,
    ) -> Result<Option<InitiativeMembershipLink>, ProjectStorageError> {
        self.with_read(|db| membership_for_plan(db, plan))
    }

    pub fn confirmation_receipt(
        &self,
        command: &str,
        plan: &str,
        version: &str,
        fingerprint: &str,
    ) -> Result<Option<Initiative>, ProjectStorageError> {
        self.with_read(|db| confirmation_receipt(db, command, plan, version, fingerprint))
    }

    pub fn replayed_initiative_command(
        &self,
        command_id: &str,
    ) -> Result<Option<Initiative>, ProjectStorageError> {
        self.with_read(|db| {
            let stored: Option<(String, String)> = db
                .query_row(
                    "SELECT operation,result_json FROM initiative_command_receipts
                     WHERE command_id=?1",
                    [command_id],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .optional()
                .map_err(fail)?;
            match stored {
                Some((operation, result)) if operation == "confirm" => {
                    serde_json::from_str(&result).map(Some).map_err(fail)
                }
                _ => Ok(None),
            }
        })
    }

    pub fn initiative_for_change(
        &self,
        change: &str,
    ) -> Result<Option<String>, ProjectStorageError> {
        self.with_read(|db| store::initiative_for_change(db, change))
    }

    pub fn update_initiative(
        &self,
        input: InitiativeUpdate<'_>,
    ) -> Result<Initiative, ProjectStorageError> {
        let title = validate_title(input.title)?;
        let mut payload = serde_json::json!({
            "kind": "initiative-update",
            "initiativeId": input.initiative_id,
            "title": input.title,
            "description": input.description,
            "members": input.members,
        });
        if let Some(basis) = input.basis {
            payload["basis"] = serde_json::json!({
                "title": basis.title,
                "description": basis.description,
                "members": basis.members,
            });
        }
        let digest = drafts::canonical_payload(&payload)?;
        self.with_write(|db| {
            if let Some(stored) = store::receipt(db, input.command_id, "update", &digest)? {
                return Ok(stored);
            }
            let row = store::initiative_row(db, input.initiative_id)?.ok_or_else(|| {
                fail(reject(
                    "The initiative is unavailable in this Project",
                    "initiative-missing",
                    "initiativeId",
                ))
            })?;
            if row.abandoned {
                return Err(fail(reject(
                    "The initiative is abandoned",
                    "initiative-terminal",
                    "initiativeId",
                )));
            }
            if let Some(basis) = input.basis {
                let members = graph::normalize_members(&basis.members)?;
                let current = store::read_initiative(db, input.initiative_id)?;
                if current.title != basis.title
                    || current.description != basis.description
                    || current.members != members
                {
                    return Err(fail(reject(
                        "The initiative changed after editing began. Review the current graph before saving.",
                        "initiative-edit-conflict",
                        "basis",
                    )));
                }
            }
            let members = graph::normalize_members(input.members)?;
            graph::validate_graph(&members)?;
            graph::resolve_changes(db, &self.project, &members)?;
            graph::require_membership(db, input.initiative_id, &members)?;
            db.execute(
                "UPDATE initiatives SET title=?2,description=?3 WHERE initiative_id=?1",
                (input.initiative_id, title, input.description),
            )
            .map_err(fail)?;
            store::replace_members(db, input.initiative_id, &members)?;
            crate::orchestration::queue::refresh_initiative(db, &self.project, input.initiative_id)
                .map_err(fail)?;
            let initiative = store::read_initiative(db, input.initiative_id)?;
            let result_json = serde_json::to_string(&initiative).map_err(fail)?;
            store::insert_receipt(
                db,
                input.command_id,
                input.initiative_id,
                "update",
                &digest,
                &result_json,
            )?;
            Ok(initiative)
        })
    }

    pub fn resolve_check_candidate(
        &self,
        initiative_id: &str,
        members: &[InitiativeMember],
    ) -> Result<(InitiativeSource, Vec<InitiativePlanMember>), ProjectStorageError> {
        self.with_read(|db| {
            let snapshot = crate::project_storage::read_transaction(db).map_err(fail)?;
            let initiative = store::read_initiative(&snapshot, initiative_id)?;
            if initiative.abandoned {
                return Err(fail(reject(
                    "The initiative is abandoned",
                    "initiative-terminal",
                    "initiativeId",
                )));
            }
            let members = graph::normalize_members(members)?;
            graph::validate_graph(&members)?;
            graph::require_membership(&snapshot, initiative_id, &members)?;
            let request = members
                .into_iter()
                .map(|member| InitiativeMemberRequest {
                    member: InitiativeMemberInput::Change {
                        change_id: member.change_id,
                    },
                    depends_on: member.depends_on,
                })
                .collect::<Vec<_>>();
            let resolved = super::members::resolve_members(&snapshot, &self.project, &request)?;
            snapshot.commit().map_err(fail)?;
            Ok((initiative.source, resolved))
        })
    }

    pub fn abandon_initiative(
        &self,
        input: InitiativeAbandonment<'_>,
    ) -> Result<InitiativeAbandonmentResult, ProjectStorageError> {
        let digest = drafts::canonical_payload(&serde_json::json!({
            "kind": "initiative-abandon",
            "initiativeId": input.initiative_id,
            "cleanup": input.cleanup,
        }))?;
        self.with_write(|db| {
            if let Some(stored) = store::abandonment_receipt(db, input.command_id, &digest)? {
                return Ok(stored);
            }
            let row = store::initiative_row(db, input.initiative_id)?.ok_or_else(|| {
                fail(reject(
                    "The initiative is unavailable in this Project",
                    "initiative-missing",
                    "initiativeId",
                ))
            })?;
            if row.abandoned {
                return Err(fail(reject(
                    "The initiative is abandoned",
                    "initiative-terminal",
                    "initiativeId",
                )));
            }
            db.execute(
                "UPDATE initiatives SET abandoned=1 WHERE initiative_id=?1",
                [input.initiative_id],
            )
            .map_err(fail)?;
            super::readiness::withdraw_automatic_markers(db, &self.project, input.initiative_id)
                .map_err(fail)?;
            crate::orchestration::withdraw_initiative_authorization(
                db,
                &self.project,
                input.initiative_id,
            )
            .map_err(fail)?;
            db.execute(
                "DELETE FROM initiative_membership WHERE initiative_id=?1",
                [input.initiative_id],
            )
            .map_err(fail)?;
            crate::orchestration::queue::forget_initiative(db, &self.project, input.initiative_id)
                .map_err(fail)?;
            let cleanup = match input.cleanup {
                None => Vec::new(),
                Some(list) => graph::cleanup_items(db, list)?,
            };
            let result = InitiativeAbandonmentResult {
                initiative_id: input.initiative_id.to_owned(),
                abandoned: true,
                cleanup_requested: input.cleanup.is_some(),
                cleanup,
            };
            let result_json = serde_json::to_string(&result).map_err(fail)?;
            store::insert_receipt(
                db,
                input.command_id,
                input.initiative_id,
                "abandon",
                &digest,
                &result_json,
            )?;
            Ok(result)
        })
    }

    pub fn record_cleanup_result(
        &self,
        command_id: &str,
        change_id: &str,
        status: &str,
        reason: Option<&str>,
    ) -> Result<InitiativeAbandonmentResult, ProjectStorageError> {
        if !matches!(status, "deleted" | "retained" | "failed") {
            return Err(fail(reject(
                "Unknown initiative cleanup result",
                "initiative-cleanup-status",
                "status",
            )));
        }
        self.with_write(|db| {
            let mut result = store::stored_abandonment(db, command_id)?.ok_or_else(|| {
                fail(reject(
                    "The original initiative abandonment is unavailable",
                    "initiative-abandonment-missing",
                    "commandId",
                ))
            })?;
            let item = result
                .cleanup
                .iter_mut()
                .find(|item| item.change_id == change_id)
                .ok_or_else(|| {
                    fail(reject(
                        "The Change is not part of the confirmed cleanup list",
                        "initiative-cleanup-missing",
                        "changeId",
                    ))
                })?;
            item.status = status.to_owned();
            item.reason = reason.map(str::to_owned);
            let result_json = serde_json::to_string(&result).map_err(fail)?;
            db.execute(
                "UPDATE initiative_command_receipts SET result_json=?2 WHERE command_id=?1",
                (command_id, &result_json),
            )
            .map_err(fail)?;
            Ok(result)
        })
    }

    pub fn read_abandonment(
        &self,
        command_id: &str,
    ) -> Result<Option<InitiativeAbandonmentResult>, ProjectStorageError> {
        self.with_read(|db| store::stored_abandonment(db, command_id))
    }
}

pub(crate) fn read_initiative_in(
    db: &Connection,
    initiative: &str,
) -> Result<Initiative, ProjectStorageError> {
    store::read_initiative(db, initiative)
}

pub(crate) fn membership_for_plan_in(
    db: &Connection,
    plan: &str,
) -> Result<Option<InitiativeMembershipLink>, ProjectStorageError> {
    membership_for_plan(db, plan)
}

fn membership_for_plan(
    db: &Connection,
    plan: &str,
) -> Result<Option<InitiativeMembershipLink>, ProjectStorageError> {
    let accepted = db
        .query_row(
            "SELECT i.initiative_id,i.title,v.version_id,p.initiative_id,p.version_id
             FROM initiative_member_mappings m
             JOIN initiatives i ON i.initiative_id=m.initiative_id AND i.abandoned=0
             JOIN initiative_membership a ON a.initiative_id=m.initiative_id AND a.change_id=m.change_id
             JOIN initiative_versions v ON v.initiative_id=i.initiative_id
             JOIN initiative_plan_versions p ON p.version_id=v.draft_version_id
             WHERE m.plan_id=?1
             ORDER BY i.creation_sequence DESC,v.sequence DESC LIMIT 1",
            [plan],
            |row| {
                Ok(InitiativeMembershipLink {
                    kind: "initiative".to_owned(),
                    initiative_id: row.get(0)?,
                    title: row.get(1)?,
                    version_id: row.get(2)?,
                    initiative_plan_id: row.get(3)?,
                    initiative_plan_version_id: row.get(4)?,
                })
            },
        )
        .optional()
        .map_err(fail)?;
    if accepted.is_some() {
        return Ok(accepted);
    }
    let draft: Option<(String, String, String, String)> = db
        .query_row(
            &format!(
                "WITH identities(identity) AS (
                    SELECT DISTINCT coalesce(d.target_initiative_id,d.initiative_id)
                    FROM initiative_plan_members m
                    JOIN initiative_plan_versions v USING(version_id)
                    JOIN initiative_plan_drafts d USING(initiative_id)
                    WHERE m.plan_id=?1
                ), {}
                SELECT c.identity,c.plan_id,c.title,c.version_id
                FROM current_candidates c
                JOIN initiative_plan_members m ON m.version_id=c.version_id
                JOIN definition_plan_projects p ON p.plan_id=m.plan_id AND p.abandoned=0
                WHERE m.plan_id=?1 ORDER BY c.position DESC LIMIT 1",
                review_scope::CURRENT_CANDIDATES,
            ),
            [plan],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .optional()
        .map_err(fail)?;
    Ok(
        draft.map(|(initiative_id, initiative_plan_id, title, version_id)| {
            InitiativeMembershipLink {
                kind: "draft".to_owned(),
                initiative_plan_id,
                initiative_plan_version_id: version_id.clone(),
                initiative_id,
                title,
                version_id: Some(version_id),
            }
        }),
    )
}

#[cfg(test)]
mod tests;
