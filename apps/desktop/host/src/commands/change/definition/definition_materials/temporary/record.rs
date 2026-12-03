use super::*;
use sdable_core::managed_storage::{Identity, ManagedJson};
use serde::{Deserialize, Serialize};

const KIND: &str = "definition-temporary-material";

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Record {
    pub owner: String,
    pub source: PathBuf,
    pub common: PathBuf,
    pub generation: String,
    pub workspace_id: String,
    pub workspace: PathBuf,
    pub branch: String,
    pub commit: String,
    pub source_ref: String,
    pub process: Option<crate::resource_owner::ProcessIdentity>,
    pub launch_pending: bool,
    pub cleanup_complete: bool,
}

pub(super) struct Scope {
    pub source: PathBuf,
    pub common: PathBuf,
    pub key: String,
    pub record: PathBuf,
    pub io: PathBuf,
}

impl Scope {
    pub fn new(
        git: &GitSession,
        source: &Path,
        owner: &str,
        request: &str,
        generation: &str,
    ) -> Result<Self, ErrorInput> {
        if owner.trim().is_empty() {
            return Err(failure(
                "Definition temporary material requires a stable Change or Session owner",
            ));
        }
        let generation_scope = super::generation::GenerationScope::from_registered(
            git, source, owner, request, generation,
        )?;
        let source = generation_scope.source;
        let management = source.join(".sdable");
        directory(&management)?;
        let runtime = management.join("runtime");
        directory(&runtime)?;
        let definition = runtime.join("definition");
        directory(&definition)?;
        let root = generation_scope.root;
        directory(&root)?;
        let common = generation_scope.common;
        let key = generation.to_owned();
        Ok(Self {
            source,
            common,
            record: root.join("owner.json"),
            io: root.join("io"),
            key,
        })
    }

    pub fn fresh(&self, owner: &str, commit: &str, source_ref: &str) -> Result<Record, ErrorInput> {
        let generation = self.key.clone();
        let workspace_id =
            crate::git::definition_workspace_id(&generation).map_err(ErrorInput::source)?;
        Ok(Record {
            owner: owner.to_owned(),
            source: self.source.clone(),
            common: self.common.clone(),
            workspace: crate::git::workspace_path(&self.source, &workspace_id)
                .map_err(ErrorInput::source)?,
            branch: crate::git::workspace_branch(&workspace_id).map_err(ErrorInput::source)?,
            workspace_id,
            generation,
            commit: commit.to_owned(),
            source_ref: source_ref.to_owned(),
            process: None,
            launch_pending: false,
            cleanup_complete: false,
        })
    }

    pub fn open(&self, fresh: Record) -> Result<ManagedJson<Record>, ErrorInput> {
        let identity = Identity::runtime(KIND, &self.key, 1);
        let store = match fs::symlink_metadata(&self.record) {
            Ok(_) => {
                return Err(failure(
                    "Definition generation already contains a runtime record; retaining it",
                ));
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                self.require_no_unowned_resources()?;
                let root = self
                    .record
                    .parent()
                    .ok_or_else(|| failure("Definition generation has no root"))?;
                if fs::read_dir(root)
                    .map_err(ErrorInput::from)?
                    .next()
                    .transpose()
                    .map_err(ErrorInput::from)?
                    .is_some()
                {
                    return Err(failure(
                        "Definition generation contains unknown material; retaining it",
                    ));
                }
                ManagedJson::create_typed(&self.record, identity, fresh.clone(), valid)
            }
            Err(error) => return Err(error.into()),
        }
        .map_err(ErrorInput::from)?;
        let record = store.verified_snapshot().map_err(ErrorInput::from)?.value;
        if record.source != self.source
            || record.common != self.common
            || record.owner != fresh.owner
        {
            return Err(failure(
                "Definition temporary owner belongs to a different scope or repository",
            ));
        }
        Ok(store)
    }

    pub fn existing(&self, owner: &str) -> Result<Option<ManagedJson<Record>>, ErrorInput> {
        let writer = self.record.with_file_name("owner.json.lock");
        match fs::symlink_metadata(&writer) {
            Ok(metadata) if metadata.is_file() && !metadata.file_type().is_symlink() => {}
            Ok(_) => {
                return Err(failure(
                    "Definition generation writer lock is redirected; retaining material",
                ));
            }
            Err(error) => {
                return Err(ErrorInput::from(error)
                    .context("Definition generation writer lock is missing; retaining material"));
            }
        }
        let store = match ManagedJson::open_typed(
            &self.record,
            Identity::runtime(KIND, &self.key, 1),
            valid,
        ) {
            Ok(store) => store,
            Err(error)
                if matches!(
                    error.root_failure(),
                    sdable_core::managed_storage::StorageError::Missing
                ) =>
            {
                self.require_no_unowned_resources()?;
                return Ok(None);
            }
            Err(error) => return Err(error.into()),
        };
        let record = store.verified_snapshot().map_err(ErrorInput::from)?.value;
        if record.owner != owner
            || record.source != self.source
            || record.common != self.common
            || record.generation != self.key
        {
            return Err(failure(
                "Definition temporary recovery scope does not match its record",
            ));
        }
        Ok(Some(store))
    }

    fn require_no_unowned_resources(&self) -> Result<(), ErrorInput> {
        for path in [&self.io, &self.record.with_extension("use.lock")] {
            match fs::symlink_metadata(path) {
                Ok(_) => {
                    return Err(failure(format!(
                        "Definition resource has no durable owner; retaining unknown material: {}",
                        path.display()
                    )));
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return Err(error.into()),
            }
        }
        Ok(())
    }
}

pub(super) fn valid(record: &Record) -> Result<(), ErrorInput> {
    let id = crate::git::definition_workspace_id(&record.generation).map_err(ErrorInput::source)?;
    if record.owner.trim().is_empty()
        || !record.source.is_absolute()
        || !record.common.is_absolute()
        || record.generation.len() != 48
        || !record
            .generation
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit())
        || record.workspace_id != id
        || record.workspace
            != crate::git::workspace_path(&record.source, &id).map_err(ErrorInput::source)?
        || record.branch != crate::git::workspace_branch(&id).map_err(ErrorInput::source)?
        || record.commit.trim().is_empty()
        || record.source_ref.trim().is_empty()
        || record.cleanup_complete && (record.process.is_some() || record.launch_pending)
        || record.launch_pending && record.process.is_some()
        || record.process.as_ref().is_some_and(|identity| {
            identity.supervisor_pid < 2 || identity.supervisor_started_at.is_empty()
        })
    {
        return Err(failure(
            "Definition temporary resource ownership is invalid; retaining material",
        ));
    }
    Ok(())
}

pub(super) fn directory(path: &Path) -> Result<(), ErrorInput> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_dir() && !metadata.file_type().is_symlink() => Ok(()),
        Ok(_) => Err(failure(format!(
            "Definition resource directory is redirected or not a directory: {}",
            path.display()
        ))),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            fs::create_dir(path).map_err(ErrorInput::from)
        }
        Err(error) => Err(error.into()),
    }
}
