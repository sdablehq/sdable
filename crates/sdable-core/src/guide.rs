
use crate::{
    ProjectId,
    authority::{ChangeId, RequirementId},
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
#[cfg(test)]
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GuideStatus {
    Draft,
    Accepted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GuideSource {
    HumanGuided,
    AgentDiscovered,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GuideRecord {
    pub id: String,
    pub project_id: ProjectId,
    pub revision: u64,
    pub status: GuideStatus,
    pub title: String,
    pub body: String,
    pub source: GuideSource,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub created_change_id: Option<ChangeId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accepted_at_ms: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GuideDisposition {
    Created,
    Updated,
    Used,
    Deleted,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuideImpact {
    pub change_id: ChangeId,
    pub requirement_id: RequirementId,
    pub guide_id: String,
    pub guide_revision: u64,
    pub disposition: GuideDisposition,
    pub snapshot: GuideRecord,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuideStore {
    #[serde(default)]
    next_id: u64,
    #[serde(default)]
    records: BTreeMap<String, Vec<GuideRecord>>,
    #[serde(default)]
    impacts: Vec<GuideImpact>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GuideDirectoryEntry {
    pub id: String,
    pub title: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GuideRevisionHeader {
    project_id: ProjectId,
    revision: u64,
    status: GuideStatus,
    title: String,
}

#[derive(Deserialize)]
pub(crate) struct GuideDirectoryProjection {
    #[serde(default)]
    records: BTreeMap<String, Vec<GuideRevisionHeader>>,
}

impl GuideDirectoryProjection {
    pub(crate) fn accepted(self, project: &ProjectId) -> Vec<GuideDirectoryEntry> {
        self.records.into_iter().filter_map(|(id, versions)| {
            let head = latest_accepted(versions.into_iter(), |head| (head.status, head.revision))?;
            (head.project_id == *project).then(|| GuideDirectoryEntry { id, title: head.title })
        }).collect()
    }
}

impl GuideStore {
    pub fn storage_identity(
        project: &ProjectId,
    ) -> crate::configuration_storage::ConfigurationIdentity {
        crate::configuration_storage::ConfigurationIdentity::project(
            "project.guides",
            project.as_str(),
        )
    }

    pub fn validate_storage(&self, project: &ProjectId) -> Result<(), String> {
        self.validate_project_owner(project)?;
        if self.records.iter().any(|(key, versions)| {
            key.trim().is_empty()
                || versions.is_empty()
                || versions.iter().any(|record| {
                    record.id != *key || record.revision == 0 || record.title.trim().is_empty()
                })
        }) {
            return Err("Invalid Guide identity, revision or title".into());
        }
        Ok(())
    }

    pub fn validate_project_owner(&self, project: &ProjectId) -> Result<(), String> {
        if self
            .records
            .values()
            .flatten()
            .any(|record| &record.project_id != project)
            || self
                .impacts
                .iter()
                .any(|impact| &impact.snapshot.project_id != project)
        {
            return Err("Guide store contains another Project".into());
        }
        Ok(())
    }
    pub fn project_snapshot(&self, project: &ProjectId) -> Self {
        let mut result = self.clone();
        for records in result.records.values_mut() {
            records.retain(|record| &record.project_id == project);
        }
        result.records.retain(|_, records| !records.is_empty());
        result
            .impacts
            .retain(|impact| &impact.snapshot.project_id == project);
        result
    }

    pub fn for_project(&self, project_id: &ProjectId) -> Vec<GuideRecord> {
        let mut records = self
            .records
            .values()
            .flat_map(|versions| versions.iter())
            .filter(|record| &record.project_id == project_id)
            .cloned()
            .collect::<Vec<_>>();
        records.sort_by(|left, right| {
            left.id
                .cmp(&right.id)
                .then(left.revision.cmp(&right.revision))
        });
        records
    }

    pub fn accepted_for_project(&self, project_id: &ProjectId) -> Vec<GuideRecord> {
        self.records
            .values()
            .filter_map(|versions| latest_accepted(versions.iter(), |record| (record.status, record.revision)))
            .filter(|record| &record.project_id == project_id)
            .cloned()
            .collect()
    }

    pub fn impacts_for_change(&self, change_id: &ChangeId) -> Vec<GuideImpact> {
        self.impacts
            .iter()
            .filter(|impact| &impact.change_id == change_id)
            .cloned()
            .collect()
    }

    #[allow(clippy::too_many_arguments)]
    pub fn create_draft(
        &mut self,
        project_id: ProjectId,
        change_id: Option<ChangeId>,
        requirement_id: Option<RequirementId>,
        source: GuideSource,
        title: String,
        body: String,
    ) -> Result<GuideRecord, crate::error::ErrorInput> {
        let (title, body) = normalized_fields(title, body)?;
        if change_id.is_some() != requirement_id.is_some() {
            return Err(guide_rejection(
                "Change and Requirement must be supplied together",
            ));
        }
        self.next_id = self.next_id.saturating_add(1).max(1);
        let record = GuideRecord {
            id: format!("guide:{}", self.next_id),
            project_id,
            revision: 1,
            status: GuideStatus::Draft,
            title,
            body,
            source,
            created_change_id: change_id.clone(),
            accepted_at_ms: None,
        };
        self.records.insert(record.id.clone(), vec![record.clone()]);
        if let (Some(change_id), Some(requirement_id)) = (change_id, requirement_id) {
            self.push_impact(
                change_id,
                requirement_id,
                GuideDisposition::Created,
                &record,
            );
        }
        Ok(record)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        project_id: &ProjectId,
        id: &str,
        expected_revision: u64,
        change_id: Option<ChangeId>,
        requirement_id: Option<RequirementId>,
        title: String,
        body: String,
    ) -> Result<GuideRecord, crate::error::ErrorInput> {
        let (title, body) = normalized_fields(title, body)?;
        if change_id.is_some() != requirement_id.is_some() {
            return Err(guide_rejection(
                "Change and Requirement must be supplied together",
            ));
        }
        let versions = self
            .records
            .get_mut(id)
            .ok_or_else(|| guide_rejection(format!("Guide is not registered: {id}")))?;
        let current = versions
            .iter()
            .max_by_key(|record| record.revision)
            .cloned()
            .ok_or_else(|| {
                crate::error::ErrorInput::message(format!("Guide has no revision: {id}"))
            })?;
        if &current.project_id != project_id {
            return Err(guide_rejection(format!(
                "Guide does not belong to Project: {id}"
            )));
        }
        if current.revision != expected_revision {
            return Err(guide_rejection(format!(
                "stale Guide revision: expected {expected_revision}, actual {}",
                current.revision
            )));
        }
        let updated = GuideRecord {
            id: current.id.clone(),
            project_id: current.project_id,
            revision: current.revision.saturating_add(1),
            status: GuideStatus::Draft,
            title,
            body,
            source: current.source,
            created_change_id: change_id.clone(),
            accepted_at_ms: None,
        };
        versions.push(updated.clone());
        if let (Some(change_id), Some(requirement_id)) = (change_id, requirement_id) {
            self.push_impact(
                change_id,
                requirement_id,
                GuideDisposition::Updated,
                &updated,
            );
        }
        Ok(updated)
    }

    pub fn record_use(
        &mut self,
        project_id: &ProjectId,
        change_id: ChangeId,
        requirement_id: RequirementId,
        id: &str,
        revision: u64,
    ) -> Result<GuideImpact, crate::error::ErrorInput> {
        let record = self
            .records
            .get(id)
            .and_then(|versions| {
                versions.iter().find(|record| {
                    record.revision == revision && record.status == GuideStatus::Accepted
                })
            })
            .filter(|record| &record.project_id == project_id)
            .cloned()
            .ok_or_else(|| {
                guide_rejection(format!(
                    "accepted Guide revision is unavailable: {id}@{revision}"
                ))
            })?;
        Ok(self.push_impact(change_id, requirement_id, GuideDisposition::Used, &record))
    }

    pub fn accept_direct(
        &mut self,
        project_id: &ProjectId,
        id: &str,
        expected_revision: u64,
        accepted_at_ms: u64,
    ) -> Result<GuideRecord, crate::error::ErrorInput> {
        let versions = self
            .records
            .get_mut(id)
            .ok_or_else(|| guide_rejection(format!("Guide is not registered: {id}")))?;
        let record = versions
            .iter_mut()
            .max_by_key(|record| record.revision)
            .ok_or_else(|| {
                crate::error::ErrorInput::message(format!("Guide has no revision: {id}"))
            })?;
        if &record.project_id != project_id {
            return Err(guide_rejection(format!(
                "Guide does not belong to Project: {id}"
            )));
        }
        if record.revision != expected_revision {
            return Err(guide_rejection(format!(
                "stale Guide revision: expected {expected_revision}, actual {}",
                record.revision
            )));
        }
        if record.status != GuideStatus::Draft {
            return Err(guide_rejection(format!(
                "Guide is not awaiting review: {id}"
            )));
        }
        record.status = GuideStatus::Accepted;
        record.accepted_at_ms = Some(accepted_at_ms);
        Ok(record.clone())
    }

    pub fn delete(
        &mut self,
        project_id: &ProjectId,
        id: &str,
        expected_revision: u64,
        impact: Option<(ChangeId, RequirementId)>,
    ) -> Result<GuideRecord, crate::error::ErrorInput> {
        let versions = self
            .records
            .get(id)
            .ok_or_else(|| guide_rejection(format!("Guide is not registered: {id}")))?;
        let current = versions
            .iter()
            .max_by_key(|record| record.revision)
            .cloned()
            .ok_or_else(|| {
                crate::error::ErrorInput::message(format!("Guide has no revision: {id}"))
            })?;
        if &current.project_id != project_id {
            return Err(guide_rejection(format!(
                "Guide does not belong to Project: {id}"
            )));
        }
        if current.revision != expected_revision {
            return Err(guide_rejection(format!(
                "stale Guide revision: expected {expected_revision}, actual {}",
                current.revision
            )));
        }
        if let Some((change_id, requirement_id)) = impact {
            self.push_impact(
                change_id,
                requirement_id,
                GuideDisposition::Deleted,
                &current,
            );
        }
        self.records.remove(id);
        Ok(current)
    }

    pub fn accept_change(
        &mut self,
        project_id: &ProjectId,
        change_id: &ChangeId,
        accepted_at_ms: u64,
    ) -> Vec<GuideRecord> {
        let proposed_revisions = self
            .impacts
            .iter()
            .filter(|impact| {
                &impact.change_id == change_id
                    && matches!(
                        impact.disposition,
                        GuideDisposition::Created | GuideDisposition::Updated
                    )
            })
            .map(|impact| (impact.guide_id.clone(), impact.guide_revision))
            .collect::<BTreeSet<_>>();
        let mut accepted = Vec::new();
        for versions in self.records.values_mut() {
            if let Some(record) = versions.iter_mut().max_by_key(|record| record.revision)
                && &record.project_id == project_id
                && record.created_change_id.as_ref() == Some(change_id)
                && proposed_revisions.contains(&(record.id.clone(), record.revision))
                && record.status == GuideStatus::Draft
            {
                record.status = GuideStatus::Accepted;
                record.accepted_at_ms = Some(accepted_at_ms);
                accepted.push(record.clone());
            }
        }
        accepted
    }

    fn push_impact(
        &mut self,
        change_id: ChangeId,
        requirement_id: RequirementId,
        disposition: GuideDisposition,
        record: &GuideRecord,
    ) -> GuideImpact {
        let impact = GuideImpact {
            change_id,
            requirement_id,
            guide_id: record.id.clone(),
            guide_revision: record.revision,
            disposition,
            snapshot: record.clone(),
        };
        self.impacts.push(impact.clone());
        impact
    }
}

fn latest_accepted<T>(versions: impl Iterator<Item = T>, header: impl Fn(&T) -> (GuideStatus, u64)) -> Option<T> {
    versions.filter_map(|item| {
        let (status, revision) = header(&item);
        (status == GuideStatus::Accepted).then_some((revision, item))
    }).max_by_key(|(revision, _)| *revision).map(|(_, item)| item)
}

fn normalized_fields(
    title: String,
    body: String,
) -> Result<(String, String), crate::error::ErrorInput> {
    let title = title.trim().to_string();
    let body = body.trim().to_string();
    if title.is_empty() {
        return Err(guide_rejection("Guide title is required"));
    }
    if body.is_empty() {
        return Err(guide_rejection("Guide body is required"));
    }
    Ok((title, body))
}

#[cfg(test)]
mod tests;

fn guide_rejection(message: impl Into<String>) -> crate::error::ErrorInput {
    crate::error::ErrorInput::source(crate::error::OperationRejection {
        message: message.into(),
        data: None,
        source: None,
    })
}
