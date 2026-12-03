use super::{
    OpenSpecRuntimeError,
    gateway::{OpenSpecCommand, OpenSpecGateway},
};
use crate::command_execution::CommandExecutor;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, OnceLock},
    time::Duration,
};

const PROJECTION_PARSER_VERSION: &str = "openspec-json-v1";
const PROJECTION_CACHE_CAPACITY: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenSpecRequirement {
    pub name: String,
    pub text: String,
    pub scenarios: Vec<OpenSpecScenario>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenSpecScenario {
    pub name: String,
    pub raw_text: String,
}

impl OpenSpecScenario {
    pub fn body(&self) -> &str {
        let raw = self.raw_text.trim_start();
        if !raw.starts_with("#### Scenario:") {
            return raw.trim_end();
        }
        raw.split_once('\n')
            .map(|(_, body)| body.trim_start_matches('\n').trim_end())
            .unwrap_or("")
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct OpenSpecSpecEnvelope {
    id: String,
    requirement_count: usize,
    requirements: Vec<OpenSpecRequirement>,
}

pub(super) fn decode_spec_projection(
    value: serde_json::Value,
    expected_id: &str,
) -> Result<Vec<OpenSpecRequirement>, OpenSpecRuntimeError> {
    let envelope: OpenSpecSpecEnvelope = serde_json::from_value(value).map_err(|error| {
        OpenSpecRuntimeError::ProcessFailed(format!(
            "OpenSpec show --type spec returned an unsupported JSON shape: {error}"
        ))
        .with_cause(crate::error::ErrorInput::source(error))
    })?;
    if envelope.id != expected_id {
        return Err(OpenSpecRuntimeError::ProcessFailed(format!(
            "OpenSpec show returned Spec identity {}, expected {expected_id}",
            envelope.id
        )));
    }
    if envelope.requirement_count != envelope.requirements.len() {
        return Err(OpenSpecRuntimeError::ProcessFailed(format!(
            "OpenSpec show returned {} Requirements for {expected_id}, expected {}",
            envelope.requirements.len(),
            envelope.requirement_count
        )));
    }
    Ok(envelope.requirements)
}

pub(super) fn project_current_spec(
    executor: &dyn CommandExecutor,
    worktree: &Path,
    gateway: &OpenSpecGateway,
    spec_id: &str,
    source_digest: &str,
    context_digest: &str,
    source_path: &Path,
) -> Result<Vec<OpenSpecRequirement>, OpenSpecRuntimeError> {
    let key = CacheKey {
        cli_identity: format!(
            "{}:{}:{}",
            gateway.version(),
            gateway.cli_path().display(),
            gateway.manifest_digest()
        ),
        parser_version: PROJECTION_PARSER_VERSION.into(),
        source_digest: source_digest.to_string(),
        context_digest: context_digest.to_string(),
        spec_id: spec_id.to_string(),
    };
    if let Some(requirements) = projection_cache().lock()?.get(&key) {
        verify_source_digest(source_path, source_digest)?;
        verify_context_digest(worktree, context_digest)?;
        return Ok(requirements.as_ref().clone());
    }

    let result = gateway.execute_json(
        executor,
        worktree,
        OpenSpecCommand::ShowSpec { spec: spec_id },
        Duration::from_secs(120),
        Box::new(()),
    )?;
    if !result.output.status.success() {
        return Err(OpenSpecRuntimeError::command_failed(
            "show --type spec",
            &result.output,
        ));
    }
    let requirements = decode_spec_projection(result.value, spec_id)?;
    verify_source_digest(source_path, source_digest)?;
    verify_context_digest(worktree, context_digest)?;
    projection_cache()
        .lock()?
        .insert(key, Arc::from(requirements.clone()));
    Ok(requirements)
}

pub(super) fn projection_context_digest(worktree: &Path) -> Result<String, OpenSpecRuntimeError> {
    let mut digest = Sha256::new();
    digest.update(b"sdable-openspec-context-v1\0");
    let openspec_root = worktree.join("openspec");
    for relative in ["config.yaml", "config.yml"] {
        let path = openspec_root.join(relative);
        match fs::metadata(&path) {
            Ok(metadata) if metadata.is_file() => {
                hash_projection_file(&mut digest, &path, Path::new(relative))?;
            }
            Ok(_) => {
                return Err(OpenSpecRuntimeError::ReadFailed(format!(
                    "OpenSpec config path must be a file: {}",
                    path.display()
                )));
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(OpenSpecRuntimeError::ReadFailed(error.to_string())
                    .with_cause(crate::error::ErrorInput::source(error)));
            }
        }
    }
    let schemas_root = openspec_root.join("schemas");
    match fs::metadata(&schemas_root) {
        Ok(metadata) if metadata.is_dir() => {
            hash_projection_tree(
                &mut digest,
                &schemas_root,
                Path::new("schemas"),
                &mut HashSet::new(),
            )?;
        }
        Ok(_) => {
            return Err(OpenSpecRuntimeError::ReadFailed(
                "OpenSpec schema root must be a directory".into(),
            ));
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => {
            return Err(OpenSpecRuntimeError::ReadFailed(error.to_string())
                .with_cause(crate::error::ErrorInput::source(error)));
        }
    }
    Ok(format!("sha256:{:x}", digest.finalize()))
}

fn hash_projection_tree(
    digest: &mut Sha256,
    directory: &Path,
    relative: &Path,
    active_directories: &mut HashSet<PathBuf>,
) -> Result<(), OpenSpecRuntimeError> {
    let canonical = directory.canonicalize().map_err(|error| {
        OpenSpecRuntimeError::ReadFailed(format!(
            "OpenSpec projection context directory is unreadable at {}: {error}",
            directory.display()
        ))
        .with_cause(crate::error::ErrorInput::from(error))
    })?;
    if !active_directories.insert(canonical.clone()) {
        return Err(OpenSpecRuntimeError::ReadFailed(format!(
            "OpenSpec projection context contains a directory cycle at {}",
            directory.display()
        )));
    }
    let mut entries = fs::read_dir(directory)
        .map_err(|error| {
            OpenSpecRuntimeError::ReadFailed(format!(
                "OpenSpec projection context is unreadable at {}: {error}",
                directory.display()
            ))
            .with_cause(crate::error::ErrorInput::from(error))
        })?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| {
            OpenSpecRuntimeError::ReadFailed(format!(
                "OpenSpec projection context entries are unreadable at {}: {error}",
                directory.display()
            ))
            .with_cause(crate::error::ErrorInput::from(error))
        })?;
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let path = entry.path();
        let child = relative.join(entry.file_name());
        let metadata = fs::metadata(&path).map_err(|error| {
            OpenSpecRuntimeError::ReadFailed(format!(
                "OpenSpec projection context entry is unreadable at {}: {error}",
                path.display()
            ))
            .with_cause(crate::error::ErrorInput::from(error))
        })?;
        if metadata.is_dir() {
            hash_projection_tree(digest, &path, &child, active_directories)?;
        } else if metadata.is_file() {
            hash_projection_file(digest, &path, &child)?;
        }
    }
    active_directories.remove(&canonical);
    Ok(())
}

fn hash_projection_file(
    digest: &mut Sha256,
    path: &Path,
    relative: &Path,
) -> Result<(), OpenSpecRuntimeError> {
    let bytes = fs::read(path).map_err(|error| {
        OpenSpecRuntimeError::ReadFailed(format!(
            "OpenSpec projection context file is unreadable at {}: {error}",
            path.display()
        ))
        .with_cause(crate::error::ErrorInput::from(error))
    })?;
    digest.update(relative.to_string_lossy().as_bytes());
    digest.update(b"\0");
    digest.update(bytes);
    Ok(())
}

fn verify_source_digest(source_path: &Path, expected: &str) -> Result<(), OpenSpecRuntimeError> {
    let source = fs::read(source_path).map_err(|error| {
        OpenSpecRuntimeError::ReadFailed(format!(
            "OpenSpec Spec became unreadable during projection: {}: {error}",
            source_path.display()
        ))
        .with_cause(crate::error::ErrorInput::from(error))
    })?;
    let actual = format!("sha256:{:x}", Sha256::digest(source));
    if actual != expected {
        return Err(OpenSpecRuntimeError::ProcessFailed(format!(
            "OpenSpec Spec changed during projection: {}",
            source_path.display()
        )));
    }
    Ok(())
}

pub(super) fn verify_context_digest(
    worktree: &Path,
    expected: &str,
) -> Result<(), OpenSpecRuntimeError> {
    if projection_context_digest(worktree)? != expected {
        return Err(OpenSpecRuntimeError::ProcessFailed(
            "OpenSpec projection context changed during projection".into(),
        ));
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct CacheKey {
    cli_identity: String,
    parser_version: String,
    source_digest: String,
    context_digest: String,
    spec_id: String,
}

#[derive(Default)]
struct ProjectionCache {
    entries: HashMap<CacheKey, Arc<Vec<OpenSpecRequirement>>>,
    order: VecDeque<CacheKey>,
}

impl ProjectionCache {
    fn get(&self, key: &CacheKey) -> Option<Arc<Vec<OpenSpecRequirement>>> {
        self.entries.get(key).cloned()
    }

    fn insert(&mut self, key: CacheKey, requirements: Arc<Vec<OpenSpecRequirement>>) {
        if self.entries.insert(key.clone(), requirements).is_none() {
            self.order.push_back(key);
        }
        while self.entries.len() > PROJECTION_CACHE_CAPACITY {
            let Some(oldest) = self.order.pop_front() else {
                break;
            };
            self.entries.remove(&oldest);
        }
    }
}

fn projection_cache() -> &'static Mutex<ProjectionCache> {
    static CACHE: OnceLock<Mutex<ProjectionCache>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(ProjectionCache::default()))
}

impl From<std::sync::PoisonError<std::sync::MutexGuard<'_, ProjectionCache>>>
    for OpenSpecRuntimeError
{
    fn from(_: std::sync::PoisonError<std::sync::MutexGuard<'_, ProjectionCache>>) -> Self {
        Self::ProcessFailed("OpenSpec projection cache lock is poisoned".into())
    }
}
