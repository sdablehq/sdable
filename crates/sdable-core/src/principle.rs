pub mod migration;
use crate::ProjectId;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
#[cfg(test)]
use std::fs;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PrincipleRecord {
    pub key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub legacy_key: Option<String>,
    pub title: String,
    pub content: String,
    pub scope: PrincipleScope,
    pub application: PrincipleApplication,
    pub revision: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum PrincipleScope {
    Global,
    Project {
        #[serde(rename = "projectId")]
        project_id: ProjectId,
    },
}

impl PrincipleScope {
    pub fn applies_to(&self, project_id: &ProjectId) -> bool {
        match self {
            Self::Global => true,
            Self::Project { project_id: owner } => owner == project_id,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PrincipleApplication {
    Base,
    #[default]
    Optional,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PrincipleStore {
    principles: Vec<PrincipleRecord>,
}

impl PrincipleRecord {
    pub fn matches_key(&self, key: &str) -> bool {
        self.key == key || self.legacy_key.as_deref() == Some(key)
    }
}

const ALPHABET: &[u8; 64] = b"0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ-_";

fn valid_key(key: &str) -> bool {
    key.strip_prefix("principle:")
        .is_some_and(|id| id.len() == 16 && id.bytes().all(|b| ALPHABET.contains(&b)))
}

fn fresh_key() -> Result<String, crate::error::ErrorInput> {
    use ring::rand::{SecureRandom, SystemRandom};
    let mut bytes = [0; 16];
    SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| "Principle random identity unavailable")?;
    let id: String = bytes
        .into_iter()
        .map(|b| ALPHABET[(b & 63) as usize] as char)
        .collect();
    Ok(format!("principle:{id}"))
}

impl PrincipleStore {
    pub const APPLICATION_INITIAL_TITLE: &'static str = "ELI5";
    pub const APPLICATION_INITIAL_CONTENT: &'static str =
        "Talk to me ELI5 by default and go deeper if I ask.";

    pub fn application_initial() -> Result<Self, crate::error::ErrorInput> {
        let mut store = Self::default();
        store.create(
            PrincipleScope::Global,
            PrincipleApplication::Base,
            Self::APPLICATION_INITIAL_TITLE.into(),
            Self::APPLICATION_INITIAL_CONTENT.into(),
        )?;
        Ok(store)
    }

    pub fn global_storage_identity() -> crate::configuration_storage::ConfigurationIdentity {
        crate::configuration_storage::ConfigurationIdentity::application("app.principles")
    }

    pub fn storage_identity(
        project: &ProjectId,
    ) -> crate::configuration_storage::ConfigurationIdentity {
        crate::configuration_storage::ConfigurationIdentity::project(
            "project.principles",
            project.as_str(),
        )
    }

    pub fn validate_application_storage(&self) -> Result<(), String> {
        self.validate_current()?;
        if self
            .principles
            .iter()
            .any(|record| record.scope != PrincipleScope::Global)
        {
            return Err("Application Principles contain Project-owned data".into());
        }
        Ok(())
    }

    pub fn records(&self) -> &[PrincipleRecord] {
        &self.principles
    }
    pub fn validate_project_owner(&self, project: &ProjectId) -> Result<(), String> {
        if self.principles.iter().any(|record| {
            record.scope
                != (PrincipleScope::Project {
                    project_id: project.clone(),
                })
        }) {
            return Err("Project Principles include another ownership scope".into());
        }
        Ok(())
    }
    pub fn scoped_snapshot(&self, scope: &PrincipleScope) -> Self {
        let mut result = self.clone();
        result.principles.retain(|record| &record.scope == scope);
        result
    }
    pub fn effective_snapshot(
        global: &Self,
        local: &Self,
        project: &ProjectId,
    ) -> Result<Self, String> {
        if global
            .principles
            .iter()
            .any(|record| record.scope != PrincipleScope::Global)
        {
            return Err("Global Principles include Project-owned data".into());
        }
        local.validate_project_owner(project)?;
        let mut result = global.clone();
        for record in &local.principles {
            if result
                .principles
                .iter()
                .any(|prior| prior.key == record.key)
            {
                return Err("Principle identity collides across ownership scopes".into());
            }
            result.principles.push(record.clone());
        }
        result.validate_current()?;
        Ok(result)
    }

    pub fn compare_exchange_record(
        &mut self,
        before: Option<&PrincipleRecord>,
        after: Option<&PrincipleRecord>,
    ) -> Result<bool, String> {
        let key = before
            .or(after)
            .ok_or("Principle transfer has no record")?
            .key
            .as_str();
        if before.zip(after).is_some_and(|(a, b)| a.key != b.key) {
            return Err("Principle identity changed during transfer".into());
        }
        let position = self.principles.iter().position(|record| record.key == key);
        let current = position.map(|index| &self.principles[index]);
        if current == after {
            return Ok(false);
        }
        if current != before {
            return Err("Principle changed before its scope transfer completed".into());
        }
        match (position, after) {
            (Some(index), Some(record)) => self.principles[index] = record.clone(),
            (Some(index), None) => {
                self.principles.remove(index);
            }
            (None, Some(record)) => self.principles.push(record.clone()),
            (None, None) => {}
        }
        Ok(true)
    }

    pub fn validate_current(&self) -> Result<(), String> {
        self.validate_records(false)
    }

    fn validate_records(&self, legacy: bool) -> Result<(), String> {
        let mut identities = std::collections::BTreeSet::new();
        for record in &self.principles {
            if record.key.trim().is_empty()
                || (!legacy && !valid_key(&record.key))
                || record
                    .legacy_key
                    .as_ref()
                    .is_some_and(|key| legacy || key.trim().is_empty() || !identities.insert(key))
                || !identities.insert(&record.key)
                || record.title.trim().is_empty()
                || record.content.trim().is_empty()
                || record.revision == 0
                || matches!(&record.scope, PrincipleScope::Project { project_id } if project_id.as_str().is_empty())
            {
                return Err("Invalid current Principle identity, content, scope or revision; explicit offline conversion may be required".into());
            }
        }
        Ok(())
    }
    pub fn applicable_to(&self, project_id: &ProjectId) -> Vec<PrincipleRecord> {
        self.principles
            .iter()
            .filter(|principle| principle.scope.applies_to(project_id))
            .cloned()
            .collect()
    }

    pub fn selected_optional_keys(
        &self,
        project_id: &ProjectId,
        requested_keys: &[String],
    ) -> Result<Vec<String>, String> {
        let applicable = self.applicable_to(project_id);
        let mut selected = Vec::new();
        for key in requested_keys {
            let principle = applicable
                .iter()
                .find(|principle| principle.matches_key(key))
                .ok_or_else(|| format!("selected Principle is missing: {key}"))?;
            if principle.application == PrincipleApplication::Optional
                && !selected.contains(&principle.key)
            {
                selected.push(principle.key.clone());
            }
        }
        Ok(selected)
    }

    pub fn effective_for_project(
        &self,
        project_id: &ProjectId,
        selected_optional_keys: &[String],
    ) -> Result<Vec<PrincipleRecord>, String> {
        let selected_optional_keys =
            self.selected_optional_keys(project_id, selected_optional_keys)?;
        Ok(self
            .applicable_to(project_id)
            .into_iter()
            .filter(|principle| {
                principle.application == PrincipleApplication::Base
                    || selected_optional_keys.contains(&principle.key)
            })
            .collect())
    }

    pub fn create(
        &mut self,
        scope: PrincipleScope,
        application: PrincipleApplication,
        title: String,
        content: String,
    ) -> Result<PrincipleRecord, crate::error::ErrorInput> {
        let title = normalized_title(title)?;
        let content = normalized_content(content)?;
        let key = fresh_key()?;
        if self
            .principles
            .iter()
            .any(|record| record.matches_key(&key))
        {
            return Err("Principle random identity collision".into());
        }
        let principle = PrincipleRecord {
            key,
            legacy_key: None,
            title,
            content,
            scope,
            application,
            revision: 1,
        };
        self.principles.push(principle.clone());
        Ok(principle)
    }

    pub fn update(
        &mut self,
        project_id: &ProjectId,
        key: &str,
        expected_revision: u64,
        scope: PrincipleScope,
        application: PrincipleApplication,
        title: String,
        content: String,
    ) -> Result<PrincipleRecord, crate::error::ErrorInput> {
        let title = normalized_title(title)?;
        let content = normalized_content(content)?;
        let principle = self
            .principles
            .iter_mut()
            .find(|principle| principle.scope.applies_to(project_id) && principle.key == key)
            .ok_or_else(|| principle_rejection(format!("Principle is not registered: {key}")))?;
        if principle.revision != expected_revision {
            return Err(principle_rejection(format!(
                "stale Principle revision: expected {expected_revision}, actual {}",
                principle.revision
            )));
        }
        let next_revision = principle
            .revision
            .checked_add(1)
            .ok_or("Principle revision exhausted")?;
        principle.title = title;
        principle.content = content;
        principle.scope = scope;
        principle.application = application;
        principle.revision = next_revision;
        Ok(principle.clone())
    }

    pub fn delete(
        &mut self,
        project_id: &ProjectId,
        key: &str,
        expected_revision: u64,
    ) -> Result<PrincipleRecord, crate::error::ErrorInput> {
        let index = self
            .principles
            .iter()
            .position(|principle| principle.scope.applies_to(project_id) && principle.key == key)
            .ok_or_else(|| principle_rejection(format!("Principle is not registered: {key}")))?;
        if self.principles[index].revision != expected_revision {
            return Err(principle_rejection(format!(
                "stale Principle revision: expected {expected_revision}, actual {}",
                self.principles[index].revision
            )));
        }
        Ok(self.principles.remove(index))
    }
}

pub fn basis_fingerprint(open_spec_fingerprint: &str, principles: &[PrincipleRecord]) -> String {
    if principles.is_empty() {
        return open_spec_fingerprint.to_string();
    }
    let mut basis = principles.to_vec();
    for record in &mut basis {
        if let Some(original) = record.legacy_key.take() {
            record.key = original;
        }
    }
    let bytes = serde_json::to_vec(&(open_spec_fingerprint, basis))
        .expect("Principle basis is serializable");
    let mut digest = Sha256::new();
    digest.update(bytes);
    format!("sha256:{:x}", digest.finalize())
}

fn normalized_content(content: String) -> Result<String, crate::error::ErrorInput> {
    let content = content.trim().to_string();
    if content.is_empty() {
        return Err(principle_rejection("Principle content cannot be empty"));
    }
    Ok(content)
}

fn normalized_title(title: String) -> Result<String, crate::error::ErrorInput> {
    let title = title.trim().to_string();
    if title.is_empty() {
        return Err(principle_rejection("Principle title cannot be empty"));
    }
    Ok(title)
}

#[cfg(test)]
mod tests;

fn principle_rejection(message: impl Into<String>) -> crate::error::ErrorInput {
    crate::error::ErrorInput::source(crate::error::OperationRejection {
        message: message.into(),
        data: None,
        source: None,
    })
}
