use super::*;
use rusqlite::Connection;
use std::collections::BTreeSet;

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
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DefinitionReference {
    pub original: Original,
    pub requirements: Vec<String>,
}

fn invalid(reason: &str) -> AuthorityError {
    AuthorityError::ContentDecode(reason.to_owned())
}

pub fn validate_originals<'a>(
    items: impl IntoIterator<Item = &'a Original>,
) -> Result<(), AuthorityError> {
    let mut seen = BTreeSet::new();
    for item in items {
        if [&item.version, &item.manifest]
            .iter()
            .any(|s| s.trim().is_empty() || s.len() > 1024 || s.contains('\0'))
            || item.space.len() > 1024
            || !seen.insert(&item.version)
            || seen.len() > 64
        {
            return Err(invalid("Invalid or duplicate original version"));
        }
    }
    Ok(())
}

// Command receipts created before references used Debug in their payload basis.
impl std::fmt::Debug for DefinitionDocuments {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut docs = f.debug_struct("DefinitionDocuments");
        docs.field("proposal", &self.proposal)
            .field("specs", &self.specs)
            .field("design", &self.design)
            .field("tasks", &self.tasks)
            .field("contexts", &self.contexts)
            .field("files", &self.files);
        if !self.references.is_empty() {
            docs.field("references", &self.references);
        }
        docs.finish()
    }
}

impl DefinitionDocuments {
    pub fn check_draft_originals(&self, originals: &[Original]) -> Result<(), AuthorityError> {
        if originals.iter().any(|item| {
            !self
                .references
                .iter()
                .any(|r| r.original.version == item.version && r.original.manifest == item.manifest)
        }) {
            return Err(invalid(
                "Link every selected original to a requirement or remove it from the draft first",
            ));
        }
        Ok(())
    }

    pub(crate) fn pin_plan_references(
        &self,
        db: &Connection,
        version: &str,
    ) -> Result<(), AuthorityError> {
        validate_originals(self.references.iter().map(|r| &r.original))?;
        for item in self.references.iter().map(|r| &r.original) {
            crate::experiment::hold_original(
                db,
                &item.space,
                &item.version,
                &item.manifest,
                &format!("plan:{version}"),
            )
            .map_err(|e| invalid(&e.as_error().to_string()).with_cause(e))?;
        }
        Ok(())
    }

    pub fn validate_references<'a>(
        &self,
        requirements: impl IntoIterator<Item = &'a str>,
    ) -> Result<(), AuthorityError> {
        if self.references.is_empty() {
            return Ok(());
        }
        validate_originals(self.references.iter().map(|r| &r.original))?;
        let contents: Vec<_> = requirements.into_iter().collect();
        for reference in &self.references {
            let mut seen = BTreeSet::new();
            if reference.requirements.is_empty() || reference.requirements.len() > 256 {
                return Err(invalid(
                    "Each original needs a requirement in this definition",
                ));
            }
            for text in &reference.requirements {
                if text.trim().is_empty()
                    || !seen.insert(text)
                    || contents.iter().filter(|v| **v == text.as_str()).count() != 1
                {
                    return Err(invalid(
                        "An original must identify an existing requirement by its exact, unique content",
                    ));
                }
            }
        }
        Ok(())
    }
}

impl ChangeRecord {
    pub fn references(&self) -> &[DefinitionReference] {
        self.definition_documents
            .as_ref()
            .map_or(&[], |d| d.references.as_slice())
    }

    pub fn verify_references(&self) -> Result<(), AuthorityError> {
        if let Some(documents) = &self.definition_documents {
            documents.validate_references(
                self.requirements
                    .iter()
                    .filter(|r| r.kind != RequirementKind::Outcome)
                    .map(|r| r.content.as_str()),
            )?;
        }
        Ok(())
    }

    pub fn original_versions(&self, requirement: &RequirementRecord) -> Vec<String> {
        if requirement.kind == RequirementKind::Outcome {
            if let Some(d) = &self.legacy_scope {
                return d
                    .project(&self.id)
                    .iter()
                    .zip(&d.requirements)
                    .find(|(r, _)| r.id == requirement.id)
                    .map(|(_, req)| req.versions.clone())
                    .unwrap_or_default();
            }
            return Vec::new();
        }
        self.references()
            .iter()
            .filter(|r| r.requirements.contains(&requirement.content))
            .map(|r| r.original.version.clone())
            .collect()
    }

    pub fn originals(&self) -> Vec<&Original> {
        let mut items: Vec<_> = self.references().iter().map(|r| &r.original).collect();
        items.extend(self.legacy_scope.iter().flat_map(|d| d.materials.iter()));
        items.extend(&self.draft_originals);
        items
    }

    pub(super) fn pin_originals(&self, db: &Connection) -> Result<(), AuthorityError> {
        let owner = format!("definition:{}", self.id.as_str());
        for item in self.originals() {
            crate::experiment::hold_original(
                db,
                &item.space,
                &item.version,
                &item.manifest,
                &owner,
            )
            .map_err(|e| invalid(&e.as_error().to_string()).with_cause(e))?;
        }
        Ok(())
    }
}
