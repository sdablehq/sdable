use super::*;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InitiativeBaselineContext {
    pub context: String,
    pub content: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InitiativeBaselineSpec {
    pub capability: String,
    pub content: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InitiativeBaselineMember {
    pub member: InitiativeMemberRef,
    pub applied: bool,
    pub contexts: Vec<String>,
    pub capabilities: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InitiativePlanBaseline {
    pub initiative_id: String,
    pub version_id: String,
    pub destination_ref: String,
    pub base_commit: String,
    pub direct_predecessors: Vec<String>,
    pub members: Vec<InitiativeBaselineMember>,
    pub contexts: Vec<InitiativeBaselineContext>,
    pub specs: Vec<InitiativeBaselineSpec>,
    pub fingerprint: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InitiativeBaselineConflict {
    pub stage: String,
    pub target_kind: String,
    pub target: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub capability: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub requirement: Option<String>,
    pub branches: Vec<InitiativeMemberRef>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BaselineSpec {
    pub raw: String,
    pub header: String,
    pub requirements: Vec<(String, String)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BaselineSnapshot {
    pub contexts: BTreeMap<String, String>,
    pub specs: BTreeMap<String, BaselineSpec>,
}

impl BaselineSnapshot {
    pub fn from_material(
        contexts: BTreeMap<String, String>,
        specs: BTreeMap<String, String>,
    ) -> Result<Self, String> {
        let specs = specs
            .into_iter()
            .map(|(capability, raw)| Ok((capability, BaselineSpec::parse(raw)?)))
            .collect::<Result<_, String>>()?;
        Ok(Self { contexts, specs })
    }
}

impl BaselineSpec {
    pub fn parse(raw: String) -> Result<Self, String> {
        let mut starts = Vec::new();
        let mut offset = 0;
        for line in raw.split_inclusive('\n') {
            if let Some(title) = line.strip_prefix("### Requirement:") {
                starts.push((offset, title.trim().to_owned()));
            }
            offset += line.len();
        }
        if starts.is_empty() {
            return Ok(Self {
                header: raw.clone(),
                raw,
                requirements: Vec::new(),
            });
        }
        let header = raw[..starts[0].0].to_owned();
        let mut requirements = Vec::new();
        let mut seen = BTreeSet::new();
        for (index, (start, title)) in starts.iter().enumerate() {
            if !seen.insert(title.clone()) {
                return Err(format!("Spec Requirement is duplicated: {title}"));
            }
            let end = starts
                .get(index + 1)
                .map(|(next, _)| *next)
                .unwrap_or(raw.len());
            requirements.push((title.clone(), raw[*start..end].to_owned()));
        }
        Ok(Self {
            raw,
            header,
            requirements,
        })
    }

    fn material(&self) -> BTreeMap<&str, &str> {
        self.requirements
            .iter()
            .map(|(title, section)| (title.as_str(), section.as_str()))
            .collect()
    }

    fn rebuilt(&self, header: String, requirements: Vec<(String, String)>) -> Self {
        let mut raw = header.clone();
        for (_, section) in &requirements {
            raw.push_str(section);
        }
        Self {
            raw,
            header,
            requirements,
        }
    }
}

#[derive(Debug, Clone)]
pub struct BaselineGraph {
    members: BTreeMap<String, InitiativePlanMember>,
}

impl BaselineGraph {
    pub fn new(members: &[InitiativePlanMember]) -> Self {
        Self {
            members: members
                .iter()
                .map(|member| (member.member.key().to_owned(), member.clone()))
                .collect(),
        }
    }

    pub fn member(&self, key: &str) -> Option<&InitiativePlanMember> {
        self.members.get(key)
    }

    pub fn ancestors(&self, key: &str) -> BTreeSet<String> {
        let mut seen = BTreeSet::new();
        let mut stack = vec![key.to_owned()];
        while let Some(current) = stack.pop() {
            if let Some(member) = self.members.get(&current) {
                for dependency in &member.depends_on {
                    if seen.insert(dependency.clone()) {
                        stack.push(dependency.clone());
                    }
                }
            }
        }
        seen.remove(key);
        seen
    }

    pub fn maximal(&self, keys: &[String]) -> Vec<String> {
        let unique = keys
            .iter()
            .filter(|key| self.members.contains_key(*key))
            .cloned()
            .collect::<BTreeSet<_>>();
        let mut result = Vec::new();
        for key in &unique {
            let dominated = unique
                .iter()
                .any(|other| other != key && self.ancestors(other).contains(key));
            if !dominated {
                result.push(key.clone());
            }
        }
        result
    }

    pub fn common_ancestors(&self, keys: &[String]) -> Vec<String> {
        let mut iter = keys.iter();
        let Some(first) = iter.next() else {
            return Vec::new();
        };
        let mut common = self.ancestors(first);
        for key in iter {
            let ancestors = self.ancestors(key);
            common = common.intersection(&ancestors).cloned().collect();
        }
        self.maximal(&common.into_iter().collect::<Vec<_>>())
    }
}

fn conflict(
    target_kind: &str,
    target: String,
    capability: Option<String>,
    requirement: Option<String>,
    left: &[InitiativeMemberRef],
    right: &[InitiativeMemberRef],
) -> InitiativeBaselineConflict {
    let mut branches = Vec::new();
    let mut seen = BTreeSet::new();
    for member in left.iter().chain(right.iter()) {
        if seen.insert(member.key().to_owned()) {
            branches.push(member.clone());
        }
    }
    InitiativeBaselineConflict {
        stage: "merge".to_owned(),
        target_kind: target_kind.to_owned(),
        target,
        capability,
        requirement,
        branches,
    }
}

fn choose<T: Clone + PartialEq>(base: &T, left: &T, right: &T) -> Option<T> {
    if left == right {
        Some(left.clone())
    } else if left == base {
        Some(right.clone())
    } else if right == base {
        Some(left.clone())
    } else {
        None
    }
}

pub fn merge_snapshots(
    base: &BaselineSnapshot,
    left: &BaselineSnapshot,
    right: &BaselineSnapshot,
    left_branches: &[InitiativeMemberRef],
    right_branches: &[InitiativeMemberRef],
) -> Result<BaselineSnapshot, Vec<InitiativeBaselineConflict>> {
    let mut conflicts = Vec::new();
    let mut contexts = BTreeMap::new();
    let ids = base
        .contexts
        .keys()
        .chain(left.contexts.keys())
        .chain(right.contexts.keys())
        .cloned()
        .collect::<BTreeSet<_>>();
    for id in ids {
        let base_value = base.contexts.get(&id);
        let left_value = left.contexts.get(&id);
        let right_value = right.contexts.get(&id);
        match choose(&base_value, &left_value, &right_value) {
            Some(Some(content)) => {
                contexts.insert(id, content.clone());
            }
            Some(None) => {}
            None => conflicts.push(conflict(
                "context",
                id.clone(),
                None,
                None,
                left_branches,
                right_branches,
            )),
        }
    }
    let mut specs = BTreeMap::new();
    let capabilities = base
        .specs
        .keys()
        .chain(left.specs.keys())
        .chain(right.specs.keys())
        .cloned()
        .collect::<BTreeSet<_>>();
    for capability in capabilities {
        let base_value = base.specs.get(&capability);
        let left_value = left.specs.get(&capability);
        let right_value = right.specs.get(&capability);
        match choose(&base_value, &left_value, &right_value) {
            Some(Some(spec)) => {
                specs.insert(capability, spec.clone());
            }
            Some(None) => {}
            None => match (left_value, right_value) {
                (Some(left_spec), Some(right_spec)) => {
                    match merge_spec(
                        &capability,
                        base_value,
                        left_spec,
                        right_spec,
                        left_branches,
                        right_branches,
                    ) {
                        Ok(spec) => {
                            specs.insert(capability, spec);
                        }
                        Err(mut found) => conflicts.append(&mut found),
                    }
                }
                _ => conflicts.push(conflict(
                    "capability",
                    capability.clone(),
                    Some(capability.clone()),
                    None,
                    left_branches,
                    right_branches,
                )),
            },
        }
    }
    if conflicts.is_empty() {
        Ok(BaselineSnapshot { contexts, specs })
    } else {
        Err(conflicts)
    }
}

fn merge_spec(
    capability: &str,
    base: Option<&BaselineSpec>,
    left: &BaselineSpec,
    right: &BaselineSpec,
    left_branches: &[InitiativeMemberRef],
    right_branches: &[InitiativeMemberRef],
) -> Result<BaselineSpec, Vec<InitiativeBaselineConflict>> {
    let base_header = base.map(|spec| spec.header.as_str());
    let header = if left.header == right.header {
        left.header.clone()
    } else if base_header == Some(left.header.as_str()) {
        right.header.clone()
    } else if base_header == Some(right.header.as_str()) {
        left.header.clone()
    } else {
        return Err(vec![conflict(
            "capability",
            capability.to_owned(),
            Some(capability.to_owned()),
            None,
            left_branches,
            right_branches,
        )]);
    };
    let base_requirements = base.map(BaselineSpec::material).unwrap_or_default();
    let left_requirements = left.material();
    let right_requirements = right.material();
    let mut order = base
        .map(|spec| {
            spec.requirements
                .iter()
                .map(|(title, _)| title.clone())
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let added = left_requirements
        .keys()
        .chain(right_requirements.keys())
        .filter(|title| !base_requirements.contains_key(*title))
        .map(|title| (*title).to_owned())
        .collect::<BTreeSet<_>>();
    order.append(&mut added.into_iter().collect());
    let mut conflicts = Vec::new();
    let mut requirements = Vec::new();
    for title in order {
        let base_value = base_requirements.get(title.as_str()).copied();
        let left_value = left_requirements.get(title.as_str()).copied();
        let right_value = right_requirements.get(title.as_str()).copied();
        match choose(&base_value, &left_value, &right_value) {
            Some(Some(section)) => {
                requirements.push((title, section.to_owned()));
            }
            Some(None) => {}
            None => conflicts.push(conflict(
                "requirement",
                format!("{capability}/{title}"),
                Some(capability.to_owned()),
                Some(title),
                left_branches,
                right_branches,
            )),
        }
    }
    if conflicts.is_empty() {
        Ok(left.rebuilt(header, requirements))
    } else {
        Err(conflicts)
    }
}

pub fn baseline_fingerprint(
    contexts: &[InitiativeBaselineContext],
    specs: &[InitiativeBaselineSpec],
) -> Result<String, ProjectStorageError> {
    let payload = serde_json::to_vec(&serde_json::json!({
        "contexts": contexts,
        "specs": specs,
    }))
    .map_err(fail)?;
    Ok(format!("sha256:{:x}", Sha256::digest(payload)))
}
