use super::*;
use rusqlite::Connection;
use std::collections::BTreeSet;

/// A change may use the same original as another change, with its own commitments.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DeliveryDefinition {
    pub plan: String,
    #[serde(default)]
    pub requirements: Vec<Commitment>,
    #[serde(default)]
    pub materials: Vec<Original>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision: Option<SpecRevision>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Commitment {
    pub key: String,
    pub content: String,
    #[serde(default)]
    pub scenarios: Vec<String>,
    #[serde(default)]
    pub versions: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Original {
    /// Optional historical locator. A publication is identified by version and manifest.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub space: String,
    pub version: String,
    pub manifest: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum SpecRevision {
    Proposed {
        text: String,
    },
    Markdown {
        path: String,
        original: String,
        text: String,
    },
}

fn invalid(msg: &str) -> AuthorityError {
    AuthorityError::ContentDecode(msg.to_owned())
}

fn text(value: &str) -> bool {
    !value.trim().is_empty() && !value.contains('\0')
}

pub fn valid_markdown_path(path: &str) -> bool {
    path.len() <= 2048
        && path.to_lowercase().ends_with(".md")
        && !path.contains(['\\', ':', '\0'])
        && !path.chars().any(char::is_control)
        && !path
            .split('/')
            .any(|v| v.is_empty() || v == "." || v == ".." || v.eq_ignore_ascii_case(".git"))
}

impl DeliveryDefinition {
    pub fn fingerprint(&self) -> String {
        stable_id(
            "delivery",
            &serde_json::to_string(self).expect("Delivery definition is serializable"),
        )
    }

    pub fn validate(&self) -> Result<(), AuthorityError> {
        if !text(&self.plan)
            || self.requirements.len() > 256
            || self.materials.len() > 64
            || serde_json::to_vec(self).map_or(true, |bytes| bytes.len() > 2 * 1024 * 1024)
        {
            return Err(invalid("Invalid or excessive delivery definition"));
        }
        let mut originals = BTreeSet::new();
        for m in &self.materials {
            if !text(&m.version)
                || (!m.space.is_empty() && !text(&m.space))
                || !text(&m.manifest)
                || !originals.insert(&m.version)
            {
                return Err(invalid("Missing or duplicate material version"));
            }
        }
        let mut keys = BTreeSet::new();
        for r in &self.requirements {
            if r.key.is_empty()
                || r.key.len() > 128
                || !r
                    .key
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_:.".contains(&b))
                || !keys.insert(&r.key)
                || !text(&r.content)
                || r.scenarios.iter().any(|s| !text(s))
            {
                return Err(invalid(
                    "Each commitment needs its own stable key and observable outcome",
                ));
            }
            let mut seen = BTreeSet::new();
            if r.versions
                .iter()
                .any(|v| !originals.contains(v) || !seen.insert(v))
            {
                return Err(invalid(
                    "Commitment references an unknown or repeated original",
                ));
            }
        }
        if self.materials.iter().any(|m| {
            !self
                .requirements
                .iter()
                .any(|r| r.versions.contains(&m.version))
        }) {
            return Err(invalid(
                "Define this change's scope for each referenced original",
            ));
        }
        if let Some(revision) = &self.revision {
            let body = match revision {
                SpecRevision::Proposed { text } => text,
                SpecRevision::Markdown {
                    path,
                    original,
                    text: body,
                } => {
                    if !valid_markdown_path(path) || !text(original) {
                        return Err(invalid("Expected a tracked project Markdown document"));
                    }
                    body
                }
            };
            if !text(body) {
                return Err(invalid("A specification revision needs copyable text"));
            }
        }
        Ok(())
    }

    pub fn project(&self, id: &ChangeId) -> Vec<RequirementRecord> {
        self.requirements
            .iter()
            .map(|r| {
                let mut refs = self
                    .materials
                    .iter()
                    .filter(|m| r.versions.contains(&m.version))
                    .collect::<Vec<_>>();
                refs.sort_by_key(|m| &m.version);
                let basis = serde_json::to_string(&(&r.content, &r.scenarios, refs))
                    .expect("serializable commitment");
                RequirementRecord {
                    id: RequirementId::from(stable_id(
                        "requirement",
                        &format!("{}|outcome|{}", id.as_str(), r.key),
                    )),
                    change_id: id.clone(),
                    kind: RequirementKind::Outcome,
                    spec: String::new(),
                    operation: RequirementOperation::Added,
                    content: r.content.clone(),
                    scenarios: r.scenarios.clone(),
                    content_fingerprint: stable_id("requirement-content", &basis),
                }
            })
            .collect()
    }

    pub(super) fn pin(&self, db: &Connection, id: &ChangeId) -> Result<(), AuthorityError> {
        for original in &self.materials {
            crate::experiment::hold_original(
                db,
                &original.space,
                &original.version,
                &original.manifest,
                &format!("definition:{}", id.as_str()),
            )
            .map_err(|e| invalid(&e.as_error().to_string()).with_cause(e))?;
        }
        Ok(())
    }
}

impl ChangeRecord {
    pub fn verify_delivery(&self) -> Result<(), AuthorityError> {
        if let Some(d) = &self.delivery {
            d.validate()?;
            let current: Vec<_> = self
                .requirements
                .iter()
                .filter(|r| r.kind == RequirementKind::Outcome)
                .cloned()
                .collect();
            if current != d.project(&self.id) {
                return Err(invalid(
                    "Delivery requirements differ from the confirmed scope",
                ));
            }
        } else if self
            .requirements
            .iter()
            .any(|r| r.kind == RequirementKind::Outcome)
        {
            return Err(invalid("Missing delivery definition"));
        }
        Ok(())
    }
}
