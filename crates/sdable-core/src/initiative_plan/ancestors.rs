use super::*;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InitiativePlanAncestors {
    pub initiative_id: String,
    pub version_id: String,
    pub destination_ref: String,
    pub base_commit: String,
    pub direct_predecessors: Vec<String>,
    pub members: Vec<InitiativePlanMember>,
}

pub(crate) fn resolve_ancestors(
    initiative: &str,
    version: &drafts::InitiativePlanVersion,
    destination_ref: &str,
    base_commit: &str,
    direct_predecessors: &[String],
) -> Result<InitiativePlanAncestors, ProjectStorageError> {
    let by_key = members::traversal_members(&version.members);
    let mut requested = BTreeSet::new();
    for (index, key) in direct_predecessors.iter().enumerate() {
        if !by_key.contains_key(key) {
            return Err(fail(reject(
                "A requested direct predecessor is not a member of the current candidate version",
                "initiative-member-missing",
                &format!("directPredecessors[{index}]"),
            )));
        }
        requested.insert(key.clone());
    }
    let mut order = Vec::new();
    let mut done = BTreeSet::new();
    let mut stack = Vec::new();
    let mut visiting = BTreeSet::new();
    for key in &requested {
        collect(
            key,
            &by_key,
            &mut visiting,
            &mut done,
            &mut stack,
            &mut order,
        )?;
    }
    let ordered = order
        .into_iter()
        .map(|key| {
            by_key
                .get(&key)
                .map(|member| (*member).clone())
                .ok_or_else(|| {
                    fail(reject(
                        "The reachable member graph changed while reading it",
                        "initiative-member-missing",
                        "members",
                    ))
                })
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(InitiativePlanAncestors {
        initiative_id: initiative.to_owned(),
        version_id: version.version_id.clone(),
        destination_ref: destination_ref.to_owned(),
        base_commit: base_commit.to_owned(),
        direct_predecessors: direct_predecessors.to_vec(),
        members: ordered,
    })
}

fn collect(
    key: &str,
    by_key: &BTreeMap<String, &InitiativePlanMember>,
    visiting: &mut BTreeSet<String>,
    done: &mut BTreeSet<String>,
    stack: &mut Vec<String>,
    order: &mut Vec<String>,
) -> Result<(), ProjectStorageError> {
    if done.contains(key) {
        return Ok(());
    }
    if !visiting.insert(key.to_owned()) {
        let start = stack.iter().position(|item| item == key).unwrap_or(0);
        let mut cycle = stack[start..].to_vec();
        cycle.push(key.to_owned());
        return Err(fail(reject(
            &format!("Member dependency cycle: {}", cycle.join(" -> ")),
            "initiative-cycle",
            "members",
        )));
    }
    stack.push(key.to_owned());
    if let Some(member) = by_key.get(key) {
        let mut depends: Vec<_> = member.depends_on.clone();
        depends.sort();
        for dependency in depends {
            if !by_key.contains_key(&dependency) {
                return Err(fail(reject(
                    "A direct predecessor is missing from the candidate version",
                    "initiative-member-missing",
                    "members",
                )));
            }
            collect(&dependency, by_key, visiting, done, stack, order)?;
        }
    }
    stack.pop();
    visiting.remove(key);
    done.insert(key.to_owned());
    order.push(key.to_owned());
    Ok(())
}
