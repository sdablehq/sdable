use super::super::*;
use super::*;
use crate::authority::ChangeRecord;
use rusqlite::OptionalExtension;
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn canonical_member(member: &InitiativeMember) -> InitiativeMember {
    let mut depends_on = member.depends_on.clone();
    depends_on.sort();
    depends_on.dedup();
    InitiativeMember {
        change_id: member.change_id.clone(),
        depends_on,
    }
}

pub(super) fn normalize_members(
    members: &[InitiativeMember],
) -> Result<Vec<InitiativeMember>, ProjectStorageError> {
    let mut normalized = BTreeMap::new();
    for (index, member) in members.iter().enumerate() {
        if member.change_id.trim().is_empty() {
            return Err(fail(reject(
                "An initiative member requires its Change identity",
                "initiative-member-missing",
                &format!("members[{index}].changeId"),
            )));
        }
        let member = canonical_member(member);
        if normalized
            .insert(member.change_id.clone(), member)
            .is_some()
        {
            return Err(fail(reject(
                "The same Change may appear only once in one initiative",
                "initiative-member-duplicate",
                "members",
            )));
        }
    }
    Ok(normalized.into_values().collect())
}

pub(super) fn validate_graph(members: &[InitiativeMember]) -> Result<(), ProjectStorageError> {
    let known = members
        .iter()
        .map(|member| member.change_id.as_str())
        .collect::<BTreeSet<_>>();
    for member in members {
        for dependency in &member.depends_on {
            if dependency == &member.change_id {
                return Err(fail(reject(
                    "An initiative member cannot depend on itself",
                    "initiative-cycle",
                    "members",
                )));
            }
            if !known.contains(dependency.as_str()) {
                return Err(fail(reject(
                    "A direct predecessor is missing from this initiative graph",
                    "initiative-member-missing",
                    "members",
                )));
            }
        }
    }
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Mark {
        Visiting,
        Done,
    }
    fn visit<'a>(
        key: &'a str,
        graph: &BTreeMap<&'a str, &'a InitiativeMember>,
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
                    &format!("Initiative member cycle: {}", cycle.join(" -> ")),
                    "initiative-cycle",
                    "members",
                )));
            }
            None => {}
        }
        marks.insert(key, Mark::Visiting);
        stack.push(key);
        if let Some(member) = graph.get(key) {
            for dependency in &member.depends_on {
                visit(dependency, graph, marks, stack)?;
            }
        }
        stack.pop();
        marks.insert(key, Mark::Done);
        Ok(())
    }
    let graph = members
        .iter()
        .map(|member| (member.change_id.as_str(), member))
        .collect::<BTreeMap<_, _>>();
    let mut marks = BTreeMap::new();
    let mut stack = Vec::new();
    for member in members {
        visit(&member.change_id, &graph, &mut marks, &mut stack)?;
    }
    Ok(())
}

/// A Plan member whose confirmation was admitted under this group command was created by that
/// member's own complete operation, so it does not conflict with an individual confirmation.
fn admitted_by_group(
    db: &Connection,
    plan: &str,
    group_command: &str,
) -> Result<bool, ProjectStorageError> {
    let member_command =
        crate::session::ProjectPlanConfirmation::member_command(group_command, plan);
    db.query_row(
        "SELECT EXISTS(SELECT 1 FROM definition_plan_project_confirmations
         WHERE command_id=?1 AND plan_id=?2)",
        (member_command, plan),
        |row| row.get(0),
    )
    .map_err(fail)
}

pub(super) fn resolve_confirmation(
    db: &Connection,
    project: &ProjectId,
    members: &[InitiativePlanMember],
    resolved: &[InitiativeConfirmationMember],
    target: &str,
    group_command: &str,
    skip: &BTreeSet<String>,
) -> Result<BTreeMap<String, String>, ProjectStorageError> {
    let mut map = BTreeMap::new();
    for item in resolved {
        if map
            .insert(item.member_key.clone(), item.change_id.clone())
            .is_some()
        {
            return Err(fail(reject(
                "A confirmation target appears more than once",
                "initiative-member-duplicate",
                "resolved",
            )));
        }
    }
    for key in skip {
        let member = members
            .iter()
            .find(|member| member.member.key() == key)
            .ok_or_else(|| {
                fail(reject(
                    "A skipped confirmation member is not in the candidate version",
                    "initiative-member-unknown",
                    "skipped",
                ))
            })?;
        if !matches!(member.member, InitiativeMemberRef::Plan { .. }) {
            return Err(fail(reject(
                "Only a Plan member can leave the confirmed graph as abandoned",
                "initiative-member-unknown",
                "skipped",
            )));
        }
    }
    for member in members {
        let key = member.member.key();
        if skip.contains(key) {
            if map.contains_key(key) {
                return Err(fail(reject(
                    "An abandoned Plan member cannot also resolve to a Change",
                    "initiative-member-unknown",
                    "resolved",
                )));
            }
            continue;
        }
        let change = map.get(key).ok_or_else(|| {
            fail(reject(
                "The confirmed version member has no resolved Change",
                "initiative-member-missing",
                "resolved",
            ))
        })?;
        match &member.member {
            InitiativeMemberRef::Plan { plan_id, .. } => {
                if change.trim().is_empty() {
                    return Err(fail(reject(
                        "A new Plan member requires its created Draft Change",
                        "initiative-member-missing",
                        "resolved",
                    )));
                }
                if !admitted_by_group(db, plan_id, group_command)?
                    && individual_plan_admission(db, plan_id)?.is_some()
                    && !db
                        .query_row(
                            "SELECT EXISTS(SELECT 1 FROM initiative_member_mappings
                         WHERE initiative_id=?1 AND plan_id=?2 AND change_id=?3)",
                            (target, plan_id, change),
                            |row| row.get::<_, bool>(0),
                        )
                        .map_err(fail)?
                {
                    return Err(fail(reject(
                        "This Plan member was already admitted for individual confirmation",
                        "initiative-member-conflict",
                        "resolved",
                    )));
                }
                require_change(db, project, change, None)?;
            }
            InitiativeMemberRef::Change { change_id, .. } => {
                if change != change_id {
                    return Err(fail(reject(
                        "An existing Change member keeps its identity",
                        "initiative-member-identity",
                        "resolved",
                    )));
                }
                require_change(db, project, change, Some(&member.member))?;
            }
        }
    }
    if map.len() != members.len() - skip.len() {
        return Err(fail(reject(
            "The confirmation resolved members outside the candidate version",
            "initiative-member-unknown",
            "resolved",
        )));
    }
    Ok(map)
}

pub(super) fn individual_plan_admission(
    db: &Connection,
    plan: &str,
) -> Result<Option<Option<String>>, ProjectStorageError> {
    db.query_row(
        "SELECT change_id FROM definition_plan_project_confirmations
         WHERE plan_id=?1 ORDER BY change_id IS NULL,rowid LIMIT 1",
        [plan],
        |row| row.get(0),
    )
    .optional()
    .map_err(fail)
}

pub(super) fn require_change(
    db: &Connection,
    project: &ProjectId,
    change_id: &str,
    bound: Option<&InitiativeMemberRef>,
) -> Result<(), ProjectStorageError> {
    let record = crate::authority_storage::read::project_change(db, change_id)
        .map_err(fail)?
        .ok_or_else(|| {
            fail(reject(
                "The referenced Change is unavailable in this Project",
                "initiative-member-missing",
                "members",
            ))
        })?;
    let change: ChangeRecord = serde_json::from_value(record).map_err(fail)?;
    if &change.project_id != project {
        return Err(fail(reject(
            "The referenced Change belongs to another Project",
            "initiative-member-cross-project",
            "members",
        )));
    }
    if let Some(InitiativeMemberRef::Change {
        revision,
        definition_fingerprint,
        frozen_revision,
        frozen_fingerprint,
        definition_edit_revision,
        ..
    }) = bound
    {
        let frozen_rev = change
            .frozen_definition
            .as_ref()
            .map(|definition| definition.revision);
        let frozen_fp = change
            .frozen_definition
            .as_ref()
            .map(|definition| definition.semantic_fingerprint.clone());
        let matches = change.revision == *revision
            && change.definition_fingerprint == *definition_fingerprint
            && frozen_rev == *frozen_revision
            && frozen_fp == *frozen_fingerprint
            && change.definition_edit_revision == *definition_edit_revision;
        if !matches {
            return Err(fail(reject(
                "The referenced Change material changed after the draft bound it",
                "initiative-member-material-changed",
                "members",
            )));
        }
    }
    Ok(())
}

pub(super) fn resolve_changes(
    db: &Connection,
    project: &ProjectId,
    members: &[InitiativeMember],
) -> Result<(), ProjectStorageError> {
    for member in members {
        require_change(db, project, &member.change_id, None)?;
    }
    Ok(())
}

pub(super) fn accepted_members(
    draft_members: &[InitiativePlanMember],
    resolved: &BTreeMap<String, String>,
    skip: &BTreeSet<String>,
) -> Result<Vec<InitiativeMember>, ProjectStorageError> {
    let mut members = Vec::with_capacity(draft_members.len());
    for member in draft_members {
        if skip.contains(member.member.key()) {
            continue;
        }
        let change_id = resolved.get(member.member.key()).cloned().ok_or_else(|| {
            fail(reject(
                "The confirmed version member has no resolved Change",
                "initiative-member-missing",
                "resolved",
            ))
        })?;
        let mut depends_on = member
            .depends_on
            .iter()
            .filter(|key| !skip.contains(*key))
            .map(|key| {
                resolved.get(key).cloned().ok_or_else(|| {
                    fail(reject(
                        "A direct predecessor has no resolved Change",
                        "initiative-member-missing",
                        "resolved",
                    ))
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        depends_on.sort();
        depends_on.dedup();
        members.push(InitiativeMember {
            change_id,
            depends_on,
        });
    }
    members.sort_by(|left, right| left.change_id.cmp(&right.change_id));
    Ok(members)
}

pub(super) fn require_membership(
    db: &Connection,
    initiative: &str,
    members: &[InitiativeMember],
) -> Result<(), ProjectStorageError> {
    for member in members {
        let owner: Option<String> = db
            .query_row(
                "SELECT initiative_id FROM initiative_membership WHERE change_id=?1",
                [&member.change_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(fail)?;
        if let Some(owner) = owner
            && owner != initiative
        {
            return Err(membership_conflict(&owner, &member.change_id));
        }
    }
    Ok(())
}

pub(super) fn membership_conflict(existing: &str, change: &str) -> ProjectStorageError {
    fail(crate::error::ErrorInput::source(
        crate::error::OperationRejection {
            message: format!("Change {change} already belongs to active initiative {existing}"),
            data: Some(serde_json::json!({
                "reason": "initiative-member-conflict",
                "existingInitiativeId": existing,
                "changeId": change,
                "issues": [{
                    "path": "members",
                    "message": "This Change already belongs to an active initiative",
                }],
            })),
            source: None,
        },
    ))
}

pub(super) fn cleanup_items(
    db: &Connection,
    candidates: &[String],
) -> Result<Vec<InitiativeCleanupItem>, ProjectStorageError> {
    let mut seen = BTreeSet::new();
    let mut items = Vec::new();
    for change_id in candidates {
        if !seen.insert(change_id.clone()) {
            return Err(fail(reject(
                "The cleanup list contains the same Change twice",
                "initiative-cleanup-duplicate",
                "cleanup",
            )));
        }
        let record = crate::authority_storage::read::project_change(db, change_id).map_err(fail)?;
        let Some(record) = record else {
            items.push(InitiativeCleanupItem {
                change_id: change_id.clone(),
                status: "retained".to_owned(),
                reason: Some("The Change is unavailable in this Project".to_owned()),
            });
            continue;
        };
        let change: ChangeRecord = serde_json::from_value(record).map_err(fail)?;
        let eligible = can_cleanup_member(change.stage, change.attempt_id.is_some());
        items.push(InitiativeCleanupItem {
            change_id: change_id.clone(),
            status: if eligible { "pending" } else { "retained" }.to_owned(),
            reason: (!eligible).then(|| "The Change is already started".to_owned()),
        });
    }
    Ok(items)
}
