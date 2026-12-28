use crate::managed_storage::{self, PublicationMode, WriterLease};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ProjectId(String);

impl ProjectId {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<String> for ProjectId {
    fn from(value: String) -> Self {
        Self(value)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GitStatus {
    Existing,
    Initialized,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub id: ProjectId,
    pub name: String,
    pub source_path: PathBuf,
    #[serde(default)]
    pub sdable_path: PathBuf,
    pub management_path: PathBuf,
    pub git_status: GitStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ProjectIntakeDirectoryState {
    Empty,
    Existing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ProjectIntakeEffectState {
    Existing,
    WillCreate,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectIntakePlan {
    pub source_path: PathBuf,
    pub directory_state: ProjectIntakeDirectoryState,
    pub sdable: ProjectIntakeEffectState,
    pub git: ProjectIntakeEffectState,
    pub open_spec: ProjectIntakeEffectState,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenSpecManagedFile {
    pub path: PathBuf,
    pub sha256: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenSpecOwnership {
    pub initialized_by_sdable: bool,
    pub cli_version: Option<String>,
    pub files: Vec<OpenSpecManagedFile>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SdableManifest {
    pub schema_version: u32,
    pub project_id: ProjectId,
    pub worktree_directory: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub open_spec: Option<OpenSpecOwnership>,
}

#[derive(Debug, Clone)]
pub enum RegistryError {
    Caused {
        failure: Box<RegistryError>,
        cause: crate::error::ErrorInput,
    },
    ConsentRequired,
    SourceMissing(PathBuf),
    SourceNotDirectory(PathBuf),
    DuplicateProject(ProjectId),
    ProjectNotFound(ProjectId),
    ProjectControlConflict(PathBuf),
    ProjectControlBusy(PathBuf),
    ProjectControlInvalid(String),
    ProjectIdentityMismatch {
        expected: ProjectId,
        actual: ProjectId,
    },
    GitInitFailed(String),
    Persistence(String),
}

impl std::fmt::Display for RegistryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Caused { failure, .. } => failure.fmt(f),
            Self::ConsentRequired => write!(f, "management consent is required"),
            Self::SourceMissing(path) => {
                write!(f, "project folder does not exist: {}", path.display())
            }
            Self::SourceNotDirectory(path) => {
                write!(f, "selected path is not a directory: {}", path.display())
            }
            Self::DuplicateProject(id) => {
                write!(f, "project is already registered: {}", id.as_str())
            }
            Self::ProjectNotFound(id) => write!(f, "project is not registered: {}", id.as_str()),
            Self::ProjectControlConflict(path) => write!(
                f,
                "project control directory cannot be adopted safely: {}",
                path.display()
            ),
            Self::ProjectControlBusy(path) => write!(
                f,
                "project control cleanup is blocked because managed material remains: {}",
                path.display()
            ),
            Self::ProjectControlInvalid(message) => {
                write!(f, "project control manifest is invalid: {message}")
            }
            Self::ProjectIdentityMismatch { expected, actual } => write!(
                f,
                "selected project identity does not match: expected {}, found {}",
                expected.as_str(),
                actual.as_str()
            ),
            Self::GitInitFailed(message) => write!(f, "git initialization failed: {message}"),
            Self::Persistence(message) => {
                write!(f, "project registry persistence failed: {message}")
            }
        }
    }
}

impl RegistryError {
    pub fn root_failure(&self) -> &Self {
        match self {
            Self::Caused { failure, .. } => failure.root_failure(),
            error => error,
        }
    }

    pub fn with_cause(self, cause: impl Into<crate::error::ErrorInput>) -> Self {
        Self::Caused {
            failure: Box::new(self),
            cause: cause.into(),
        }
    }

    pub fn from_cause(
        kind: fn(String) -> Self,
        cause: impl std::error::Error + Send + Sync + 'static,
    ) -> Self {
        kind(cause.to_string()).with_cause(crate::error::ErrorInput::source(cause))
    }
}

impl std::error::Error for RegistryError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Caused { cause, .. } => Some(cause.as_error()),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProjectRegistry {
    projects: Vec<Project>,
}

impl ProjectRegistry {
    pub fn storage_identity() -> crate::configuration_storage::ConfigurationIdentity {
        crate::configuration_storage::ConfigurationIdentity::application("app.projects")
    }

    pub fn validate_storage(&self) -> Result<(), String> {
        let mut seen_ids = std::collections::BTreeSet::new();
        let mut seen_sources = std::collections::BTreeSet::new();
        let mut seen_management = std::collections::BTreeSet::new();
        for project in &self.projects {
            if project.id.as_str().trim().is_empty()
                || !seen_ids.insert(project.id.as_str())
                || !seen_sources.insert(&project.source_path)
                || !seen_management.insert(&project.management_path)
                || project.name.trim().is_empty()
                || project.source_path.as_os_str().is_empty()
                || project.management_path.as_os_str().is_empty()
                || project.sdable_path != project.source_path.join(SDABLE_DIRECTORY)
            {
                return Err("invalid or duplicate registered Project".into());
            }
        }
        Ok(())
    }

    pub fn projects(&self) -> &[Project] {
        &self.projects
    }

    pub fn prepare_registration(
        source_path: PathBuf,
        management_root: &Path,
        git_status: GitStatus,
    ) -> Project {
        let id = project_id(&source_path);
        let name = source_path
            .file_name()
            .and_then(|value| value.to_str())
            .filter(|value| !value.is_empty())
            .unwrap_or("Project")
            .to_string();
        Project {
            management_path: management_root.join(id.as_str()),
            sdable_path: project_sdable_path(&source_path),
            id,
            name,
            source_path,
            git_status,
        }
    }

    pub fn ensure_source_available(&self, source: &Path) -> Result<(), RegistryError> {
        let id = project_id(source);
        if self
            .projects
            .iter()
            .any(|project| project.id == id || project.source_path == source)
        {
            return Err(RegistryError::DuplicateProject(id));
        }
        Ok(())
    }

    pub fn register(&mut self, project: Project) -> Result<Project, RegistryError> {
        self.ensure_source_available(&project.source_path)?;
        if self.projects.iter().any(|existing| {
            existing.id == project.id || existing.management_path == project.management_path
        }) {
            return Err(RegistryError::DuplicateProject(project.id));
        }
        self.projects.push(project.clone());
        Ok(project)
    }

    pub fn unregister(&mut self, id: &ProjectId) -> Result<Project, RegistryError> {
        let index = self
            .projects
            .iter()
            .position(|project| &project.id == id)
            .ok_or_else(|| RegistryError::ProjectNotFound(id.clone()))?;
        Ok(self.projects.remove(index))
    }

    pub fn rebind_project(
        &mut self,
        project_id: &ProjectId,
        source_path: PathBuf,
        manifest: &SdableManifest,
    ) -> Result<Project, RegistryError> {
        let index = self
            .projects
            .iter()
            .position(|project| &project.id == project_id)
            .ok_or_else(|| RegistryError::ProjectNotFound(project_id.clone()))?;
        if self
            .projects
            .iter()
            .enumerate()
            .any(|(candidate_index, project)| {
                candidate_index != index && project.source_path == source_path
            })
        {
            return Err(RegistryError::DuplicateProject(project_id.clone()));
        }

        if manifest.project_id != *project_id {
            return Err(RegistryError::ProjectIdentityMismatch {
                expected: project_id.clone(),
                actual: manifest.project_id.clone(),
            });
        }
        let project = &mut self.projects[index];
        project.source_path = source_path.clone();
        project.sdable_path = project_sdable_path(&source_path);
        project.name = source_path
            .file_name()
            .and_then(|value| value.to_str())
            .filter(|value| !value.is_empty())
            .unwrap_or("Project")
            .to_string();
        project.git_status = GitStatus::Existing;
        Ok(project.clone())
    }
}

pub fn inspect_project_intake_source(
    registry: &ProjectRegistry,
    selected_path: &Path,
) -> Result<ProjectIntakePlan, RegistryError> {
    let source_path = selected_path.canonicalize().map_err(|error| {
        RegistryError::SourceMissing(selected_path.to_path_buf()).with_cause(error)
    })?;
    if !source_path.is_dir() {
        return Err(RegistryError::SourceNotDirectory(source_path));
    }

    let id = project_id(&source_path);
    registry.ensure_source_available(&source_path)?;
    let sdable = if inspect_project_control(&source_path, &id)?.is_some() {
        ProjectIntakeEffectState::Existing
    } else {
        ProjectIntakeEffectState::WillCreate
    };
    let directory_state = if fs::read_dir(&source_path)
        .map_err(|error| RegistryError::from_cause(RegistryError::Persistence, error))?
        .next()
        .transpose()
        .map_err(|error| RegistryError::from_cause(RegistryError::Persistence, error))?
        .is_none()
    {
        ProjectIntakeDirectoryState::Empty
    } else {
        ProjectIntakeDirectoryState::Existing
    };

    Ok(ProjectIntakePlan {
        source_path: source_path.clone(),
        directory_state,
        sdable,
        git: if source_path.join(".git").exists() {
            ProjectIntakeEffectState::Existing
        } else {
            ProjectIntakeEffectState::WillCreate
        },
        open_spec: if source_path.join("openspec").is_dir() {
            ProjectIntakeEffectState::Existing
        } else {
            ProjectIntakeEffectState::WillCreate
        },
    })
}

pub fn project_id(path: &Path) -> ProjectId {
    let mut digest = Sha256::new();
    digest.update(path.to_string_lossy().as_bytes());
    ProjectId(format!("project:{:x}", digest.finalize()))
}

const SDABLE_DIRECTORY: &str = ".sdable";
const SDABLE_MANIFEST: &str = "manifest.json";
const SDABLE_GITIGNORE: &str = ".gitignore";
const SDABLE_GITIGNORE_CONTENTS: &str = "/worktree/\n/runtime/\n";
mod managed_ignore;
pub use managed_ignore::upgrade_project_managed_ignore;
const SDABLE_WORKTREE_DIRECTORY: &str = "worktree";
const SDABLE_SCHEMA_VERSION: u32 = 1;

pub fn project_sdable_path(source_path: &Path) -> PathBuf {
    source_path.join(SDABLE_DIRECTORY)
}

pub fn load_sdable_manifest(source_path: &Path) -> Result<SdableManifest, RegistryError> {
    let manifest_path = project_sdable_path(source_path).join(SDABLE_MANIFEST);
    let contents = fs::read_to_string(&manifest_path)
        .map_err(|error| RegistryError::from_cause(RegistryError::Persistence, error))?;
    serde_json::from_str(&contents)
        .map_err(|error| RegistryError::from_cause(RegistryError::ProjectControlInvalid, error))
}

pub fn persist_sdable_manifest(
    source_path: &Path,
    manifest: &SdableManifest,
) -> Result<(), RegistryError> {
    let manifest_path = project_sdable_path(source_path).join(SDABLE_MANIFEST);
    let lease = lease_sdable_manifest_at(&manifest_path)?;
    match fs::read(&manifest_path) {
        Ok(bytes) => {
            let existing: SdableManifest = serde_json::from_slice(&bytes).map_err(|error| {
                RegistryError::from_cause(RegistryError::ProjectControlInvalid, error)
            })?;
            if existing != *manifest {
                return Err(RegistryError::ProjectControlConflict(manifest_path));
            }
            Ok(())
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            publish_sdable_manifest_with_lease(source_path, manifest, None, &lease)
        }
        Err(error) => Err(RegistryError::from_cause(RegistryError::Persistence, error)),
    }
}

pub(crate) fn lease_sdable_manifest(source_path: &Path) -> Result<WriterLease, RegistryError> {
    let path = project_sdable_path(source_path).join(SDABLE_MANIFEST);
    let metadata = fs::symlink_metadata(&path)
        .map_err(|error| RegistryError::from_cause(RegistryError::Persistence, error))?;
    if !metadata.is_file() || metadata.file_type().is_symlink() {
        return Err(RegistryError::ProjectControlConflict(path));
    }
    lease_sdable_manifest_at(&path)
}

fn lease_sdable_manifest_at(path: &Path) -> Result<WriterLease, RegistryError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if !metadata.is_file() || metadata.file_type().is_symlink() => {
            return Err(RegistryError::ProjectControlConflict(path.to_path_buf()));
        }
        Ok(_) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(RegistryError::from_cause(RegistryError::Persistence, error)),
    }
    let lock_path = managed_storage::lock_path_for(path)
        .map_err(|error| RegistryError::from_cause(RegistryError::Persistence, error))?;
    if let Ok(metadata) = fs::symlink_metadata(&lock_path) {
        if !metadata.is_file() || metadata.file_type().is_symlink() || metadata.len() != 0 {
            return Err(RegistryError::ProjectControlConflict(lock_path));
        }
    }
    let lease = WriterLease::try_acquire(path).map_err(|error| match error.root_failure() {
        managed_storage::StorageError::Busy => {
            RegistryError::ProjectControlBusy(path.to_path_buf()).with_cause(error)
        }
        _ => RegistryError::from_cause(RegistryError::Persistence, error),
    })?;
    let metadata = fs::symlink_metadata(&lock_path)
        .map_err(|error| RegistryError::from_cause(RegistryError::Persistence, error))?;
    if !metadata.is_file() || metadata.file_type().is_symlink() || metadata.len() != 0 {
        return Err(RegistryError::ProjectControlConflict(lock_path));
    }
    Ok(lease)
}

pub(crate) fn read_sdable_manifest_with_basis(
    source_path: &Path,
    lease: &WriterLease,
) -> Result<(SdableManifest, Vec<u8>), RegistryError> {
    let path = project_sdable_path(source_path).join(SDABLE_MANIFEST);
    if lease.target()
        != path
            .parent()
            .unwrap()
            .canonicalize()
            .map_err(|error| RegistryError::from_cause(RegistryError::Persistence, error))?
            .join(SDABLE_MANIFEST)
    {
        return Err(RegistryError::ProjectControlConflict(path));
    }
    let bytes = fs::read(&path)
        .map_err(|error| RegistryError::from_cause(RegistryError::Persistence, error))?;
    let manifest: SdableManifest = serde_json::from_slice(&bytes)
        .map_err(|error| RegistryError::from_cause(RegistryError::ProjectControlInvalid, error))?;
    validate_sdable_manifest(&manifest)?;
    Ok((manifest, bytes))
}

fn validate_sdable_manifest(manifest: &SdableManifest) -> Result<(), RegistryError> {
    if manifest.schema_version != SDABLE_SCHEMA_VERSION
        || manifest.project_id.as_str().trim().is_empty()
        || manifest.worktree_directory != SDABLE_WORKTREE_DIRECTORY
    {
        return Err(RegistryError::ProjectControlInvalid(
            "unsupported manifest identity".into(),
        ));
    }
    Ok(())
}

pub(crate) fn publish_sdable_manifest_with_lease(
    source_path: &Path,
    manifest: &SdableManifest,
    before: Option<&[u8]>,
    lease: &WriterLease,
) -> Result<(), RegistryError> {
    let path = project_sdable_path(source_path).join(SDABLE_MANIFEST);
    validate_sdable_manifest(manifest)?;
    let mode = match before {
        Some(expected) => {
            let actual = fs::read(&path)
                .map_err(|error| RegistryError::from_cause(RegistryError::Persistence, error))?;
            if actual != expected {
                return Err(RegistryError::ProjectControlConflict(path));
            }
            let previous: SdableManifest = serde_json::from_slice(expected).map_err(|error| {
                RegistryError::from_cause(RegistryError::ProjectControlInvalid, error)
            })?;
            if previous.project_id != manifest.project_id
                || previous.schema_version != manifest.schema_version
                || previous.worktree_directory != manifest.worktree_directory
            {
                return Err(RegistryError::ProjectControlConflict(path));
            }
            PublicationMode::Replace
        }
        None => PublicationMode::CreateNew,
    };
    let bytes = format!(
        "{}\n",
        serde_json::to_string_pretty(manifest)
            .map_err(|error| RegistryError::from_cause(RegistryError::Persistence, error))?
    );
    managed_storage::publish_bytes(lease, &path, bytes.as_bytes(), mode)
        .map_err(|error| RegistryError::from_cause(RegistryError::Persistence, error))
}

pub fn ensure_project_control(
    source_path: &Path,
    project_id: &ProjectId,
) -> Result<PathBuf, RegistryError> {
    let sdable_path = source_path.join(SDABLE_DIRECTORY);
    let manifest_path = sdable_path.join(SDABLE_MANIFEST);
    let gitignore_path = sdable_path.join(SDABLE_GITIGNORE);
    let manifest = SdableManifest {
        schema_version: SDABLE_SCHEMA_VERSION,
        project_id: project_id.clone(),
        worktree_directory: SDABLE_WORKTREE_DIRECTORY.to_string(),
        open_spec: None,
    };
    let gitignore_contents = SDABLE_GITIGNORE_CONTENTS;

    if inspect_project_control(source_path, project_id)?.is_some() {
        return Ok(sdable_path);
    }

    if sdable_path.exists() {
        if !is_adoptable_project_control_directory(&sdable_path)? {
            return Err(RegistryError::ProjectControlConflict(sdable_path));
        }
    } else {
        fs::create_dir(&sdable_path)
            .map_err(|error| RegistryError::from_cause(RegistryError::Persistence, error))?;
    }
    let lease = lease_sdable_manifest_at(&manifest_path)?;
    if manifest_path.exists() || gitignore_path.exists() {
        return Err(RegistryError::ProjectControlConflict(sdable_path));
    }
    if let Err(error) = fs::write(&gitignore_path, gitignore_contents) {
        return Err(RegistryError::from_cause(RegistryError::Persistence, error));
    }
    if let Err(error) = publish_sdable_manifest_with_lease(source_path, &manifest, None, &lease) {
        return Err(reconcile_control_publication_failure(
            error,
            fs::symlink_metadata(&manifest_path),
            || fs::remove_file(&gitignore_path),
        ));
    }
    Ok(sdable_path)
}

fn reconcile_control_publication_failure(
    primary: RegistryError,
    manifest: io::Result<fs::Metadata>,
    remove_companion: impl FnOnce() -> io::Result<()>,
) -> RegistryError {
    let handling = match manifest {
        Ok(_) => None,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            remove_companion().err().map(|error| {
                crate::error::ErrorInput::from(error)
                    .context("Could not remove unpublished Project control companion")
            })
        }
        Err(error) => Some(
            crate::error::ErrorInput::from(error)
                .context("Could not inspect Project manifest after publication failed"),
        ),
    };
    match handling {
        Some(handling) => {
            let failures = crate::error::ErrorInput::combined(
                "Project control publication and recovery failed",
                vec![primary.clone().into(), handling],
            );
            primary.with_cause(failures)
        }
        None => primary,
    }
}

// A completed temporary checkout removes its generation, leaving the empty
// parent directories. Do not adopt arbitrary runtime data or traverse links.
fn empty_runtime_parents(entry: &fs::DirEntry) -> io::Result<bool> {
    if !entry.file_type()?.is_dir() {
        return Ok(false);
    }
    for child in fs::read_dir(entry.path())? {
        let child = child?;
        if !matches!(child.file_name().to_str(), Some("definition" | "isolated"))
            || !child.file_type()?.is_dir()
            || fs::read_dir(child.path())?.next().transpose()?.is_some()
        {
            return Ok(false);
        }
    }
    Ok(true)
}

fn is_adoptable_project_control_directory(sdable_path: &Path) -> Result<bool, RegistryError> {
    if !sdable_path.is_dir() {
        return Ok(false);
    }
    for entry in fs::read_dir(sdable_path)
        .map_err(|error| RegistryError::from_cause(RegistryError::Persistence, error))?
    {
        let entry =
            entry.map_err(|error| RegistryError::from_cause(RegistryError::Persistence, error))?;
        let name = entry.file_name();
        if name == "runtime"
            && empty_runtime_parents(&entry)
                .map_err(|error| RegistryError::from_cause(RegistryError::Persistence, error))?
        {
            continue;
        }
        if name == "manifest.json.lock" {
            let metadata = fs::symlink_metadata(entry.path())
                .map_err(|error| RegistryError::from_cause(RegistryError::Persistence, error))?;
            if metadata.is_file() && !metadata.file_type().is_symlink() && metadata.len() == 0 {
                continue;
            }
        }
        if name != SDABLE_WORKTREE_DIRECTORY || !entry.path().is_dir() {
            return Ok(false);
        }
    }
    Ok(true)
}

pub fn inspect_project_control(
    source_path: &Path,
    project_id: &ProjectId,
) -> Result<Option<PathBuf>, RegistryError> {
    let sdable_path = source_path.join(SDABLE_DIRECTORY);
    if !sdable_path.exists() {
        return Ok(None);
    }
    let manifest_path = sdable_path.join(SDABLE_MANIFEST);
    let gitignore_path = sdable_path.join(SDABLE_GITIGNORE);
    if !sdable_path.is_dir() || !manifest_path.is_file() || !gitignore_path.is_file() {
        if is_adoptable_project_control_directory(&sdable_path)? {
            return Ok(None);
        }
        return Err(RegistryError::ProjectControlConflict(sdable_path));
    }
    let existing_manifest = fs::read_to_string(&manifest_path)
        .map_err(|error| RegistryError::from_cause(RegistryError::Persistence, error))?;
    let existing_manifest: SdableManifest = serde_json::from_str(&existing_manifest)
        .map_err(|error| RegistryError::from_cause(RegistryError::ProjectControlInvalid, error))?;
    let expected_manifest = SdableManifest {
        schema_version: SDABLE_SCHEMA_VERSION,
        project_id: project_id.clone(),
        worktree_directory: SDABLE_WORKTREE_DIRECTORY.to_string(),
        open_spec: None,
    };
    if existing_manifest.schema_version != expected_manifest.schema_version
        || existing_manifest.project_id != expected_manifest.project_id
        || existing_manifest.worktree_directory != expected_manifest.worktree_directory
    {
        return Err(RegistryError::ProjectControlConflict(sdable_path));
    }
    let existing_gitignore = fs::read_to_string(&gitignore_path)
        .map_err(|error| RegistryError::from_cause(RegistryError::Persistence, error))?;
    if existing_gitignore != SDABLE_GITIGNORE_CONTENTS {
        return Err(RegistryError::ProjectControlConflict(sdable_path));
    }
    Ok(Some(sdable_path))
}

pub fn validate_project_control_removal(
    source_path: &Path,
    project_id: &ProjectId,
) -> Result<(), RegistryError> {
    let Some(sdable_path) = inspect_project_control(source_path, project_id)? else {
        return Ok(());
    };
    let worktree_path = sdable_path.join(SDABLE_WORKTREE_DIRECTORY);
    if !worktree_path.exists() {
        return Ok(());
    }
    if !worktree_path.is_dir() {
        return Err(RegistryError::ProjectControlConflict(worktree_path));
    }
    let has_entries = fs::read_dir(&worktree_path)
        .map_err(|error| RegistryError::from_cause(RegistryError::Persistence, error))?
        .next()
        .transpose()
        .map_err(|error| RegistryError::from_cause(RegistryError::Persistence, error))?
        .is_some();
    if has_entries {
        return Err(RegistryError::ProjectControlBusy(worktree_path));
    }
    Ok(())
}

fn remove_project_control(source_path: &Path, project_id: &ProjectId) -> Result<(), RegistryError> {
    let Some(sdable_path) = inspect_project_control(source_path, project_id)? else {
        return Ok(());
    };
    let worktree_path = sdable_path.join(SDABLE_WORKTREE_DIRECTORY);
    if worktree_path.is_dir() {
        fs::remove_dir(&worktree_path)
            .map_err(|error| RegistryError::from_cause(RegistryError::Persistence, error))?;
    }
    for path in [
        sdable_path.join(SDABLE_MANIFEST),
        sdable_path.join(SDABLE_GITIGNORE),
    ] {
        if path.is_file() {
            fs::remove_file(path)
                .map_err(|error| RegistryError::from_cause(RegistryError::Persistence, error))?;
        }
    }
    Ok(())
}

#[cfg(test)]
fn initialize_git(path: &Path) -> Result<(), RegistryError> {
    let output = std::process::Command::new("git")
        .arg("-C")
        .arg(path)
        .arg("init")
        .output()
        .map_err(|error| RegistryError::from_cause(RegistryError::GitInitFailed, error))?;
    if output.status.success() {
        Ok(())
    } else {
        let message = String::from_utf8_lossy(&output.stderr).trim().to_string();
        Err(RegistryError::GitInitFailed(if message.is_empty() {
            format!("git exited with {}", output.status)
        } else {
            message
        }))
    }
}

pub fn remove_project_management(
    project: &Project,
    management_root: &Path,
) -> Result<Project, RegistryError> {
    let project_id = &project.id;
    let _manifest_lease = if project_sdable_path(&project.source_path).exists() {
        Some(lease_sdable_manifest(&project.source_path)?)
    } else {
        None
    };
    validate_project_control_removal(&project.source_path, project_id)?;
    let management_path = management_root.join(project_id.as_str());
    match fs::remove_dir(&management_path) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) if error.kind() == io::ErrorKind::DirectoryNotEmpty => {
            let entries = fs::read_dir(&management_path)
                .map_err(|error| RegistryError::from_cause(RegistryError::Persistence, error))?
                .map(|entry| entry.map(|entry| entry.path()))
                .collect::<Result<Vec<_>, _>>()
                .map_err(|error| RegistryError::from_cause(RegistryError::Persistence, error))?;
            // Definition writers keep their lock in the same directory as the
            // project writer. Never unlink lock files or recurse into this directory.
            let owner = management_path.join(".project-data-owner.lock");
            if !entries.contains(&owner) {
                return Err(RegistryError::from_cause(RegistryError::Persistence, error));
            }
            for entry in entries {
                let meta = fs::symlink_metadata(&entry).map_err(|error| {
                    RegistryError::from_cause(RegistryError::Persistence, error)
                })?;
                if !meta.is_file() {
                    return Err(RegistryError::ProjectControlConflict(entry));
                }
                if entry == owner {
                    continue;
                }
                let digest = entry
                    .file_name()
                    .and_then(|name| name.to_str())
                    .and_then(|name| name.strip_prefix(".definition-material-"))
                    .and_then(|name| name.strip_suffix(".lock"));
                if meta.len() != 0
                    || !digest.is_some_and(|id| {
                        id.len() == 64
                            && id
                                .bytes()
                                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
                    })
                {
                    return Err(RegistryError::ProjectControlConflict(entry));
                }
                // The project lease fences new work. Check that the old writer
                // has released its own lease before accepting an inert sidecar.
                WriterLease::try_acquire(&entry.with_extension(""))
                    .map_err(|_| RegistryError::ProjectControlBusy(entry))?;
            }
        }
        Err(error) => return Err(RegistryError::from_cause(RegistryError::Persistence, error)),
    }
    remove_project_control(&project.source_path, &project.id)?;
    Ok(project.clone())
}

#[cfg(test)]
pub(crate) mod fixture;

#[cfg(test)]
mod tests;
