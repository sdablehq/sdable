
mod publication;

use crate::diagnostics::ErrorInput;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    fs::{self, OpenOptions},
    io::Read,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

pub use publication::{PublicationMode, WriterLease, lock_path_for, publish_bytes};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase", deny_unknown_fields)]
pub enum OwnerScope {
    Application,
    Project {
        #[serde(rename = "projectId")]
        project_id: String,
    },
    Runtime {
        #[serde(rename = "instanceKey")]
        instance_key: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identity {
    pub kind: String,
    pub owner: OwnerScope,
    pub schema_version: u32,
}

impl Identity {
    pub fn application(kind: impl Into<String>, schema_version: u32) -> Self {
        Self {
            kind: kind.into(),
            owner: OwnerScope::Application,
            schema_version,
        }
    }

    pub fn project(
        kind: impl Into<String>,
        project_id: impl Into<String>,
        schema_version: u32,
    ) -> Self {
        Self {
            kind: kind.into(),
            owner: OwnerScope::Project {
                project_id: project_id.into(),
            },
            schema_version,
        }
    }

    pub fn runtime(
        kind: impl Into<String>,
        instance_key: impl Into<String>,
        schema_version: u32,
    ) -> Self {
        Self {
            kind: kind.into(),
            owner: OwnerScope::Runtime {
                instance_key: instance_key.into(),
            },
            schema_version,
        }
    }

    fn validate(&self) -> Result<(), StorageError> {
        if self.kind.trim().is_empty() || self.schema_version == 0 {
            return Err(StorageError::InvalidIdentity);
        }
        match &self.owner {
            OwnerScope::Project { project_id } if project_id.trim().is_empty() => {
                return Err(StorageError::InvalidIdentity);
            }
            OwnerScope::Runtime { instance_key } if instance_key.trim().is_empty() => {
                return Err(StorageError::InvalidIdentity);
            }
            _ => {}
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Revision(String);

impl Revision {
    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn fresh() -> Result<Self, StorageError> {
        use std::io::Read;
        let mut random = [0_u8; 24];
        #[cfg(unix)]
        fs::File::open("/dev/urandom")?.read_exact(&mut random)?;
        #[cfg(not(unix))]
        return Err(StorageError::UnsupportedPlatform);
        Ok(Self(
            random.iter().map(|byte| format!("{byte:02x}")).collect(),
        ))
    }

    pub(crate) fn valid(&self) -> bool {
        self.0.len() == 48 && self.0.bytes().all(|byte| byte.is_ascii_hexdigit())
    }
}

#[derive(Debug)]
pub enum StorageError {
    Io(std::io::Error),
    Source(Box<dyn std::error::Error + Send + Sync>),
    Missing,
    AlreadyExists,
    InvalidIdentity,
    Legacy,
    FutureVersion(u32),
    UnsupportedVersion(u32),
    Corrupt(String),
    Conflict,
    Busy,
    Validation(String),
    Mutation(String),
    KnownUncommitted(String),
    CommitUncertain(String),
    Fenced,
    UnsupportedPlatform,
    Poisoned,
    Caused {
        failure: Box<StorageError>,
        cause: ErrorInput,
    },
}

impl StorageError {
    pub fn with_cause(self, cause: impl Into<ErrorInput>) -> Self {
        Self::Caused {
            failure: Box::new(self),
            cause: cause.into(),
        }
    }

    pub fn root_failure(&self) -> &Self {
        match self {
            Self::Caused { failure, .. } => failure.root_failure(),
            other => other,
        }
    }

    pub fn validation(error: impl Into<ErrorInput>) -> Self {
        let cause = error.into();
        if let Some(message) = cause.as_message() {
            Self::Validation(message.to_owned())
        } else {
            Self::Validation("managed value validation failed".into()).with_cause(cause)
        }
    }

    fn mutation(error: impl Into<ErrorInput>) -> Self {
        let cause = error.into();
        if let Some(message) = cause.as_message() {
            Self::Mutation(message.to_owned())
        } else {
            Self::Mutation("managed value mutation failed".into()).with_cause(cause)
        }
    }
}

impl From<std::io::Error> for StorageError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

impl std::fmt::Display for StorageError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{self:?}")
    }
}

impl std::error::Error for StorageError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            Self::Source(error) => Some(error.as_ref()),
            Self::Caused { cause, .. } => Some(cause.as_error()),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Snapshot<T> {
    pub value: T,
    pub revision: Revision,
}

#[derive(Debug, Clone)]
pub struct EnvelopeHeader {
    pub kind: String,
    pub owner: OwnerScope,
    pub schema_version: u32,
    pub revision: Revision,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReconcileOutcome {
    CandidateCommitted,
    PreviousRetained,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Envelope<T> {
    kind: String,
    owner: OwnerScope,
    schema_version: u32,
    revision: Revision,
    data: T,
}

struct Fenced<T> {
    before_revision: Revision,
    candidate: Snapshot<T>,
}

struct State<T> {
    current: Snapshot<T>,
    fenced: Option<Fenced<T>>,
}

type Validator<T> = dyn Fn(&T) -> Result<(), ErrorInput> + Send + Sync;

pub struct ManagedJson<T> {
    path: PathBuf,
    identity: Identity,
    validator: Arc<Validator<T>>,
    _lease: WriterLease,
    state: Mutex<State<T>>,
}

impl<T> ManagedJson<T>
where
    T: Clone + Serialize + DeserializeOwned,
{
    pub fn open(
        path: impl Into<PathBuf>,
        identity: Identity,
        validator: impl Fn(&T) -> Result<(), String> + Send + Sync + 'static,
    ) -> Result<Self, StorageError> {
        Self::open_checked(path, identity, validator, |_| Ok(()))
    }

    pub fn open_checked(
        path: impl Into<PathBuf>,
        identity: Identity,
        validator: impl Fn(&T) -> Result<(), String> + Send + Sync + 'static,
        preflight: impl FnOnce(&Path) -> Result<(), StorageError>,
    ) -> Result<Self, StorageError> {
        Self::open_with_validator(
            path.into(),
            identity,
            Arc::new(move |value| validator(value).map_err(ErrorInput::message)),
            preflight,
        )
    }

    pub fn open_typed(
        path: impl Into<PathBuf>,
        identity: Identity,
        validator: impl Fn(&T) -> Result<(), ErrorInput> + Send + Sync + 'static,
    ) -> Result<Self, StorageError> {
        Self::open_with_validator(path.into(), identity, Arc::new(validator), |_| Ok(()))
    }

    fn open_with_validator(
        path: PathBuf,
        identity: Identity,
        validator: Arc<Validator<T>>,
        preflight: impl FnOnce(&Path) -> Result<(), StorageError>,
    ) -> Result<Self, StorageError> {
        identity.validate()?;
        let lease = WriterLease::try_acquire(&path)?;
        preflight(&path)?;
        let bytes = read_existing(&path)?;
        let value = decode(&bytes, &identity, &*validator)?;
        Ok(Self {
            path,
            identity,
            validator,
            _lease: lease,
            state: Mutex::new(State {
                current: value,
                fenced: None,
            }),
        })
    }

    pub fn create(
        path: impl Into<PathBuf>,
        identity: Identity,
        initial: T,
        validator: impl Fn(&T) -> Result<(), String> + Send + Sync + 'static,
    ) -> Result<Self, StorageError> {
        Self::create_checked(path, identity, initial, validator, |_| Ok(()))
    }

    pub fn create_checked(
        path: impl Into<PathBuf>,
        identity: Identity,
        initial: T,
        validator: impl Fn(&T) -> Result<(), String> + Send + Sync + 'static,
        preflight: impl FnOnce(&Path) -> Result<(), StorageError>,
    ) -> Result<Self, StorageError> {
        Self::create_with_validator(
            path.into(),
            identity,
            initial,
            Arc::new(move |value| validator(value).map_err(ErrorInput::message)),
            preflight,
        )
    }

    pub fn create_typed(
        path: impl Into<PathBuf>,
        identity: Identity,
        initial: T,
        validator: impl Fn(&T) -> Result<(), ErrorInput> + Send + Sync + 'static,
    ) -> Result<Self, StorageError> {
        Self::create_with_validator(path.into(), identity, initial, Arc::new(validator), |_| {
            Ok(())
        })
    }

    fn create_with_validator(
        path: PathBuf,
        identity: Identity,
        initial: T,
        validator: Arc<Validator<T>>,
        preflight: impl FnOnce(&Path) -> Result<(), StorageError>,
    ) -> Result<Self, StorageError> {
        identity.validate()?;
        let lease = WriterLease::try_acquire(&path)?;
        preflight(&path)?;
        validator(&initial).map_err(StorageError::validation)?;
        if path.symlink_metadata().is_ok() {
            return Err(StorageError::AlreadyExists);
        }
        let current = Snapshot {
            value: initial,
            revision: Revision::fresh()?,
        };
        let bytes = encode(&identity, &current)?;
        publish_bytes(&lease, &path, &bytes, PublicationMode::CreateNew)?;
        Ok(Self {
            path,
            identity,
            validator,
            _lease: lease,
            state: Mutex::new(State {
                current,
                fenced: None,
            }),
        })
    }

    pub fn snapshot(&self) -> Result<Snapshot<T>, StorageError> {
        let state = self.state.lock().map_err(|_| StorageError::Poisoned)?;
        if state.fenced.is_some() {
            return Err(StorageError::Fenced);
        }
        Ok(state.current.clone())
    }

    pub fn verified_snapshot(&self) -> Result<Snapshot<T>, StorageError> {
        let state = self.state.lock().map_err(|_| StorageError::Poisoned)?;
        if state.fenced.is_some() {
            return Err(StorageError::Fenced);
        }
        let bytes = read_existing(&self.path)?;
        let observed = decode(&bytes, &self.identity, &*self.validator)?;
        if observed.revision != state.current.revision {
            return Err(StorageError::Conflict);
        }
        Ok(state.current.clone())
    }

    pub fn update(
        &self,
        expected: &Revision,
        mutate: impl FnOnce(&mut T) -> Result<(), String>,
    ) -> Result<Snapshot<T>, StorageError> {
        self.update_inner(expected, mutate, publication::NoFault)
    }

    fn update_inner<F: publication::FaultHook>(
        &self,
        expected: &Revision,
        mutate: impl FnOnce(&mut T) -> Result<(), String>,
        fault: F,
    ) -> Result<Snapshot<T>, StorageError> {
        let mut state = self.state.lock().map_err(|_| StorageError::Poisoned)?;
        if state.fenced.is_some() {
            return Err(StorageError::Fenced);
        }
        if expected != &state.current.revision {
            return Err(StorageError::Conflict);
        }
        let disk = read_existing(&self.path)?;
        let observed = decode(&disk, &self.identity, &*self.validator)?;
        if observed.revision != state.current.revision {
            return Err(StorageError::Conflict);
        }
        let mut candidate = state.current.value.clone();
        mutate(&mut candidate)
            .map_err(ErrorInput::message)
            .map_err(StorageError::mutation)?;
        (self.validator)(&candidate).map_err(StorageError::validation)?;
        let next = Snapshot {
            value: candidate,
            revision: Revision::fresh()?,
        };
        let bytes = encode(&self.identity, &next)?;
        match publication::publish_bytes_inner(
            &self._lease,
            &self.path,
            &bytes,
            PublicationMode::Replace,
            fault,
        ) {
            Ok(()) => {
                state.current = next.clone();
                Ok(next)
            }
            Err(error) if matches!(error.root_failure(), StorageError::CommitUncertain(_)) => {
                state.fenced = Some(Fenced {
                    before_revision: state.current.revision.clone(),
                    candidate: next,
                });
                Err(error)
            }
            Err(error) => Err(error),
        }
    }

    pub fn reconcile(&self) -> Result<ReconcileOutcome, StorageError> {
        let mut state = self.state.lock().map_err(|_| StorageError::Poisoned)?;
        let Some(fence) = &state.fenced else {
            return Err(StorageError::Fenced);
        };
        let bytes = read_existing(&self.path)?;
        let observed = decode(&bytes, &self.identity, &*self.validator)?;
        let outcome = if observed.revision == fence.candidate.revision {
            ReconcileOutcome::CandidateCommitted
        } else if observed.revision == fence.before_revision {
            ReconcileOutcome::PreviousRetained
        } else {
            return Err(StorageError::Conflict);
        };
        publication::sync_parent(&self.path).map_err(|error| {
            StorageError::CommitUncertain("directory sync failed".into()).with_cause(error)
        })?;
        if outcome == ReconcileOutcome::CandidateCommitted {
            state.current = fence.candidate.clone();
        }
        state.fenced = None;
        Ok(outcome)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
    pub fn identity(&self) -> &Identity {
        &self.identity
    }
}

fn read_existing(path: &Path) -> Result<Vec<u8>, StorageError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if !metadata.is_file() || metadata.file_type().is_symlink() => {
            return Err(StorageError::Corrupt(
                "managed target is not a regular file".into(),
            ));
        }
        Ok(_) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Err(StorageError::Missing);
        }
        Err(error) => return Err(StorageError::Io(error)),
    }
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        #[cfg(target_os = "macos")]
        const NOFOLLOW: i32 = 0x100;
        #[cfg(target_os = "linux")]
        const NOFOLLOW: i32 = 0o400000;
        #[cfg(not(any(target_os = "macos", target_os = "linux")))]
        const NOFOLLOW: i32 = 0;
        options.custom_flags(NOFOLLOW);
    }
    match options.open(path).and_then(|mut file| {
        if !file.metadata()?.is_file() {
            return Err(std::io::Error::other(
                "managed target is not a regular file",
            ));
        }
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)?;
        Ok(bytes)
    }) {
        Ok(bytes) => Ok(bytes),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Err(StorageError::Missing),
        Err(error) => Err(StorageError::Io(error)),
    }
}

pub fn read_current<T: Serialize + DeserializeOwned>(
    path: &Path,
    identity: &Identity,
    validator: impl Fn(&T) -> Result<(), String>,
) -> Result<Snapshot<T>, StorageError> {
    identity.validate()?;
    decode(&read_existing(path)?, identity, &|value| {
        validator(value).map_err(ErrorInput::message)
    })
}

pub fn read_current_typed<T: Serialize + DeserializeOwned>(
    path: &Path,
    identity: &Identity,
    validator: impl Fn(&T) -> Result<(), ErrorInput>,
) -> Result<Snapshot<T>, StorageError> {
    identity.validate()?;
    decode(&read_existing(path)?, identity, &validator)
}

pub fn read_envelope_header(path: &Path) -> Result<EnvelopeHeader, StorageError> {
    let bytes = read_existing(path)?;
    let object: serde_json::Value = serde_json::from_slice(&bytes)
        .map_err(|error| StorageError::Corrupt("invalid managed JSON".into()).with_cause(error))?;
    let Some(fields) = object.as_object() else {
        return Err(StorageError::Corrupt("root is not an object".into()));
    };
    if !(fields.contains_key("kind")
        && fields.contains_key("owner")
        && fields.contains_key("schemaVersion")
        && fields.contains_key("revision")
        && fields.contains_key("data"))
    {
        return Err(StorageError::Legacy);
    }
    let envelope: Envelope<serde_json::Value> =
        serde_json::from_slice(&bytes).map_err(|error| {
            StorageError::Corrupt("invalid managed envelope".into()).with_cause(error)
        })?;
    if envelope.kind.trim().is_empty() || envelope.schema_version == 0 || !envelope.revision.valid()
    {
        return Err(StorageError::Corrupt("invalid envelope header".into()));
    }
    Ok(EnvelopeHeader {
        kind: envelope.kind,
        owner: envelope.owner,
        schema_version: envelope.schema_version,
        revision: envelope.revision,
    })
}

pub fn serialize_current<T: Serialize + Clone>(
    identity: &Identity,
    value: &T,
    validator: impl Fn(&T) -> Result<(), String>,
) -> Result<(Snapshot<T>, Vec<u8>), StorageError> {
    serialize_current_with(identity, value, |value| {
        validator(value).map_err(ErrorInput::message)
    })
}

pub fn serialize_current_typed<T: Serialize + Clone>(
    identity: &Identity,
    value: &T,
    validator: impl Fn(&T) -> Result<(), ErrorInput>,
) -> Result<(Snapshot<T>, Vec<u8>), StorageError> {
    serialize_current_with(identity, value, validator)
}

fn serialize_current_with<T: Serialize + Clone, E: Into<ErrorInput>>(
    identity: &Identity,
    value: &T,
    validator: impl Fn(&T) -> Result<(), E>,
) -> Result<(Snapshot<T>, Vec<u8>), StorageError> {
    identity.validate()?;
    validator(value).map_err(StorageError::validation)?;
    let snapshot = Snapshot {
        value: value.clone(),
        revision: Revision::fresh()?,
    };
    let bytes = encode(identity, &snapshot)?;
    Ok((snapshot, bytes))
}

fn encode<T: Serialize>(
    identity: &Identity,
    snapshot: &Snapshot<T>,
) -> Result<Vec<u8>, StorageError> {
    let envelope = Envelope {
        kind: identity.kind.clone(),
        owner: identity.owner.clone(),
        schema_version: identity.schema_version,
        revision: snapshot.revision.clone(),
        data: &snapshot.value,
    };
    let mut bytes = serde_json::to_vec_pretty(&envelope).map_err(|error| {
        StorageError::KnownUncommitted("managed JSON serialization failed".into()).with_cause(error)
    })?;
    bytes.push(b'\n');
    Ok(bytes)
}

pub(crate) fn decode<T: Serialize + DeserializeOwned, E: Into<ErrorInput>>(
    bytes: &[u8],
    identity: &Identity,
    validate: &dyn Fn(&T) -> Result<(), E>,
) -> Result<Snapshot<T>, StorageError> {
    let header: serde_json::Value = serde_json::from_slice(bytes)
        .map_err(|error| StorageError::Corrupt("invalid managed JSON".into()).with_cause(error))?;
    let object = header
        .as_object()
        .ok_or_else(|| StorageError::Corrupt("root is not an object".into()))?;
    if !(object.contains_key("kind")
        && object.contains_key("owner")
        && object.contains_key("schemaVersion")
        && object.contains_key("revision")
        && object.contains_key("data"))
    {
        return Err(StorageError::Legacy);
    }
    let version = object
        .get("schemaVersion")
        .and_then(serde_json::Value::as_u64)
        .ok_or_else(|| StorageError::Corrupt("invalid schemaVersion".into()))?;
    let version = u32::try_from(version)
        .map_err(|_| StorageError::Corrupt("schemaVersion overflow".into()))?;
    if version > identity.schema_version {
        return Err(StorageError::FutureVersion(version));
    }
    if version < identity.schema_version {
        return Err(StorageError::UnsupportedVersion(version));
    }
    let envelope: Envelope<T> = serde_json::from_slice(bytes).map_err(|error| {
        StorageError::Corrupt("invalid managed envelope".into()).with_cause(error)
    })?;
    if envelope.kind != identity.kind
        || envelope.owner != identity.owner
        || !envelope.revision.valid()
    {
        return Err(StorageError::Corrupt(
            "kind, owner, or revision mismatch".into(),
        ));
    }
    let round_trip = serde_json::to_value(&envelope.data).map_err(|error| {
        StorageError::Corrupt("managed data roundtrip failed".into()).with_cause(error)
    })?;
    if object.get("data") != Some(&round_trip) {
        return Err(StorageError::Corrupt(
            "current data would be normalized on write".into(),
        ));
    }
    validate(&envelope.data).map_err(StorageError::validation)?;
    Ok(Snapshot {
        value: envelope.data,
        revision: envelope.revision,
    })
}

#[cfg(test)]
#[path = "../../../quality/cases/rust/sdable-core/managed_storage/tests.rs"]
mod tests;

#[cfg(test)]
mod typed_validation_tests;
