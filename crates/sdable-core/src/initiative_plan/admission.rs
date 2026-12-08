use super::*;
use rusqlite::OptionalExtension;

/// The summary of the predecessor baseline a member submission was checked against.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InitiativeMemberBasis {
    pub initiative_id: String,
    pub version_id: String,
    pub destination_ref: String,
    pub base_commit: String,
    pub direct_predecessors: Vec<String>,
    pub fingerprint: String,
}

pub struct InitiativeMemberAdmission<'a> {
    pub initiative_plan_id: &'a str,
    pub direct_predecessors: &'a [String],
    pub basis: &'a InitiativeMemberBasis,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InitiativeMemberRegistration {
    pub initiative_plan_id: String,
    pub initiative_plan_version_id: String,
    pub direct_predecessors: Vec<InitiativeMemberRef>,
    pub basis: InitiativeMemberBasis,
}

/// Appends the submitted Plan as a member of the candidate draft version inside the caller's
/// transaction, so the Plan version, member edges and check basis commit together.
pub fn admit_plan_member(
    db: &Connection,
    project: &ProjectId,
    initiative: &str,
    plan_id: &str,
    plan_version_id: &str,
    direct_predecessors: &[String],
    basis: &InitiativeMemberBasis,
) -> Result<drafts::InitiativePlanVersion, ProjectStorageError> {
    if basis.initiative_id != initiative {
        return Err(fail(reject(
            "The member check basis belongs to another initiative draft",
            "initiative-basis-mismatch",
            "basis.initiativeId",
        )));
    }
    let draft = drafts::draft_row(db, initiative)?.ok_or_else(drafts::reject_missing_draft)?;
    if draft.abandoned {
        return Err(drafts::reject_terminal());
    }
    let current = drafts::read_version(db, initiative, None)?.ok_or_else(|| {
        fail(reject(
            "The initiative draft has no candidate version",
            "initiative-version-missing",
            "initiativeId",
        ))
    })?;
    if current.version_id != basis.version_id {
        return Err(fail(reject(
            "The initiative draft changed during member validation. Read the current draft and retry.",
            "initiative-basis-stale",
            "basis.versionId",
        )));
    }
    let mut requests = current
        .members
        .iter()
        .filter(|member| member.member.key() != plan_id)
        .map(member_request)
        .collect::<Result<Vec<_>, _>>()?;
    requests.push(InitiativeMemberRequest {
        member: InitiativeMemberInput::Plan {
            plan_id: plan_id.to_owned(),
            version_id: plan_version_id.to_owned(),
        },
        depends_on: direct_predecessors.to_vec(),
    });
    // Resubmitting a predecessor changes every reachable successor's effective graph, so their
    // old submission basis must not be inherited: the next check derives it from the new refs.
    let stale_successors = descendants(&current.members, plan_id);
    let inherited = current
        .members
        .iter()
        .filter(|member| {
            member.member.key() != plan_id && !stale_successors.contains(member.member.key())
        })
        .filter_map(|member| {
            let key = member.member.key();
            member_basis(db, &current.version_id, key)
                .map(|basis| basis.map(|basis| (key.to_owned(), basis)))
                .transpose()
        })
        .collect::<Result<Vec<_>, _>>()?;
    let members = members::resolve_members(db, project, &requests)?;
    let version = drafts::insert_version(
        db,
        initiative,
        &current.title,
        &current.description,
        &members,
    )?;
    let mut statement = db
        .prepare(
            "INSERT INTO initiative_plan_member_bases(version_id,member_key,basis_json)
             VALUES(?1,?2,?3)",
        )
        .map_err(fail)?;
    for (key, inherited) in inherited {
        let json = serde_json::to_string(&inherited).map_err(fail)?;
        statement
            .execute((&version.version_id, key, json))
            .map_err(fail)?;
    }
    let basis_json = serde_json::to_string(basis).map_err(fail)?;
    statement
        .execute((&version.version_id, plan_id, basis_json))
        .map_err(fail)?;
    Ok(version)
}

/// Returns the basis fingerprint recorded with each submitted member of this exact version.
pub fn member_bases(
    db: &Connection,
    version_id: &str,
) -> Result<std::collections::BTreeMap<String, String>, ProjectStorageError> {
    let stored = db
        .prepare(
            "SELECT member_key,basis_json FROM initiative_plan_member_bases
             WHERE version_id=?1",
        )
        .map_err(fail)?
        .query_map([version_id], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .map_err(fail)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(fail)?;
    stored
        .into_iter()
        .map(|(member, json)| {
            let basis: InitiativeMemberBasis = serde_json::from_str(&json).map_err(fail)?;
            Ok((member, basis.fingerprint))
        })
        .collect()
}

impl InitiativePlanRepository {
    pub fn member_registration(
        &self,
        initiative: &str,
        plan: &str,
        plan_version: &str,
    ) -> Result<InitiativeMemberRegistration, ProjectStorageError> {
        self.with_read(|db| {
            let (version, raw_basis): (String, String) = db
                .query_row(
                    "SELECT v.version_id,b.basis_json
                 FROM initiative_plan_versions v
                 JOIN initiative_plan_members m ON m.version_id=v.version_id
                 JOIN initiative_plan_member_bases b
                     ON b.version_id=m.version_id AND b.member_key=m.member_key
                 WHERE v.initiative_id=?1 AND m.plan_id=?2 AND m.plan_version_id=?3
                 ORDER BY v.sequence LIMIT 1",
                    (initiative, plan, plan_version),
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .map_err(fail)?;
            let basis: InitiativeMemberBasis = serde_json::from_str(&raw_basis).map_err(fail)?;
            let predecessors = drafts::read_version(db, initiative, Some(&basis.version_id))?
                .ok_or_else(drafts::reject_missing_draft)?
                .members
                .into_iter()
                .filter(|member| {
                    basis
                        .direct_predecessors
                        .iter()
                        .any(|key| key == member.member.key())
                })
                .map(|member| member.member)
                .collect();
            Ok(InitiativeMemberRegistration {
                initiative_plan_id: initiative.to_owned(),
                initiative_plan_version_id: version,
                direct_predecessors: predecessors,
                basis,
            })
        })
    }

    pub fn member_bases(
        &self,
        version_id: &str,
    ) -> Result<std::collections::BTreeMap<String, String>, ProjectStorageError> {
        self.with_read(|db| member_bases(db, version_id))
    }
}

pub fn descendants(
    members: &[InitiativePlanMember],
    root: &str,
) -> std::collections::BTreeSet<String> {
    let mut result = std::collections::BTreeSet::new();
    let mut stack = vec![root.to_owned()];
    while let Some(current) = stack.pop() {
        for member in members {
            if member.depends_on.contains(&current) {
                let key = member.member.key().to_owned();
                if result.insert(key.clone()) {
                    stack.push(key);
                }
            }
        }
    }
    result
}

pub fn member_basis(
    db: &Connection,
    version_id: &str,
    member_key: &str,
) -> Result<Option<InitiativeMemberBasis>, ProjectStorageError> {
    let stored: Option<String> = db
        .query_row(
            "SELECT basis_json FROM initiative_plan_member_bases
             WHERE version_id=?1 AND member_key=?2",
            (version_id, member_key),
            |row| row.get(0),
        )
        .optional()
        .map_err(fail)?;
    stored
        .map(|json| serde_json::from_str(&json).map_err(fail))
        .transpose()
}

#[cfg(test)]
mod tests;

fn member_request(
    member: &InitiativePlanMember,
) -> Result<InitiativeMemberRequest, ProjectStorageError> {
    let input = match &member.member {
        InitiativeMemberRef::Plan {
            plan_id,
            version_id,
        } => InitiativeMemberInput::Plan {
            plan_id: plan_id.clone(),
            version_id: version_id.clone(),
        },
        InitiativeMemberRef::Change { change_id, .. } => InitiativeMemberInput::Change {
            change_id: change_id.clone(),
        },
    };
    Ok(InitiativeMemberRequest {
        member: input,
        depends_on: member.depends_on.clone(),
    })
}
