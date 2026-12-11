use super::*;
use crate::managed_storage::OwnerScope;
use serde::Deserialize;
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigurationIdentity {
    pub kind: String,
    pub owner: OwnerScope,
}
impl ConfigurationIdentity {
    pub fn application(kind: impl Into<String>) -> Self {
        Self {
            kind: kind.into(),
            owner: OwnerScope::Application,
        }
    }
    pub fn project(kind: impl Into<String>, project_id: impl Into<String>) -> Self {
        Self {
            kind: kind.into(),
            owner: OwnerScope::Project {
                project_id: project_id.into(),
            },
        }
    }
    fn validate(&self) -> Result<()> {
        if self.kind.trim().is_empty()
            || match &self.owner {
                OwnerScope::Application => false,
                OwnerScope::Project { project_id } => project_id.trim().is_empty(),
                OwnerScope::Runtime { .. } => true,
            }
        {
            return Err(StorageError::InvalidIdentity);
        }
        Ok(())
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope<T> {
    kind: String,
    owner: OwnerScope,
    revision: Revision,
    data: T,
}
impl<T> Envelope<T> {
    fn verify_identity(&self, identity: &ConfigurationIdentity) -> Result<()> {
        if self.kind != identity.kind || self.owner != identity.owner || !self.revision.valid() {
            return Err(StorageError::Corrupt("kind, owner, or revision mismatch".into()));
        }
        Ok(())
    }
}

pub(super) fn guide_directory(
    bytes: &[u8],
    identity: &ConfigurationIdentity,
    project: &crate::ProjectId,
) -> Result<Vec<crate::guide::GuideDirectoryEntry>> {
    let envelope: Envelope<crate::guide::GuideDirectoryProjection> =
        serde_json::from_slice(bytes).map_err(|error| {
            StorageError::Corrupt("invalid Guide directory".into()).with_cause(error)
        })?;
    envelope.verify_identity(identity)?;
    Ok(envelope.data.accepted(project))
}

pub fn serialize_with_revision<T: Serialize>(
    identity: &ConfigurationIdentity,
    value: &T,
    revision: &Revision,
    validate: impl Fn(&T) -> std::result::Result<(), String>,
) -> Result<Vec<u8>> {
    identity.validate()?;
    if !revision.valid() {
        return Err(StorageError::InvalidIdentity);
    }
    validate(value)
        .map_err(crate::error::ErrorInput::message)
        .map_err(StorageError::validation)?;
    let mut bytes = serde_json::to_vec_pretty(&Envelope {
        kind: identity.kind.clone(),
        owner: identity.owner.clone(),
        revision: revision.clone(),
        data: value,
    })
    .map_err(|error| {
        StorageError::KnownUncommitted("configuration serialization failed".into())
            .with_cause(error)
    })?;
    bytes.push(b'\n');
    Ok(bytes)
}
pub fn serialize_current<T: Serialize + Clone>(
    identity: &ConfigurationIdentity,
    value: &T,
    validate: impl Fn(&T) -> std::result::Result<(), String>,
) -> Result<(Snapshot<T>, Vec<u8>)> {
    let revision = Revision::fresh()?;
    let bytes = serialize_with_revision(identity, value, &revision, validate)?;
    Ok((
        Snapshot {
            value: value.clone(),
            revision,
        },
        bytes,
    ))
}
pub(super) fn decode_retiring<T: Serialize + DeserializeOwned>(
    bytes: &[u8],
    identity: &ConfigurationIdentity,
    validate: &dyn Fn(&T) -> std::result::Result<(), String>,
    retired_fields: &[&str],
) -> Result<Snapshot<T>> {
    identity.validate()?;
    let mut raw: Value = serde_json::from_slice(bytes).map_err(|error| {
        StorageError::Corrupt("invalid configuration JSON".into()).with_cause(error)
    })?;
    if let Some(data) = raw.get_mut("data").and_then(Value::as_object_mut) {
        for field in retired_fields {
            data.remove(*field);
        }
    }
    let envelope: Envelope<T> = serde_json::from_value(raw.clone()).map_err(|error| {
        StorageError::Corrupt("invalid current configuration envelope".into()).with_cause(error)
    })?;
    envelope.verify_identity(identity)?;
    let round_trip = serde_json::to_value(&envelope.data).map_err(|error| {
        StorageError::Corrupt("configuration data roundtrip failed".into()).with_cause(error)
    })?;
    if raw["data"] != round_trip {
        return Err(StorageError::Corrupt(
            "current data would be normalized on write".into(),
        ));
    }
    validate(&envelope.data)
        .map_err(crate::error::ErrorInput::message)
        .map_err(StorageError::validation)?;
    Ok(Snapshot {
        value: envelope.data,
        revision: envelope.revision,
    })
}
