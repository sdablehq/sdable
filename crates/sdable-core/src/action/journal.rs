use super::*;
use crate::error::ErrorInput;
use crate::managed_storage::{self, PublicationMode, WriterLease};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet,
    fs::{self, OpenOptions},
    io::{self, BufRead, BufReader, Write},
    path::{Path, PathBuf},
    sync::Mutex,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionJournalRecord {
    pub action_execution_id: ActionExecutionId,
    pub project_id: ProjectId,
    pub change_id: Option<ChangeId>,
    pub attempt_id: Option<AttemptId>,
    pub session_id: Option<SessionId>,
    pub domain: ActionDomain,
    pub kind: ActionKey,
    pub status: ActionStatus,
    pub failed_step: Option<String>,
    pub error_code: Option<ErrorCode>,
    pub recoverable: bool,
    pub updated_at_ms: u64,
    pub revision: u64,
    pub technical_detail_digest: Option<String>,
}

impl From<&ActionExecution> for ActionJournalRecord {
    fn from(execution: &ActionExecution) -> Self {
        let technical_detail = execution
            .result_reason
            .iter()
            .chain(execution.blocker.iter())
            .chain(
                execution
                    .steps
                    .iter()
                    .filter_map(|step| step.detail.as_ref()),
            )
            .cloned()
            .collect::<Vec<_>>()
            .join("\n");
        let technical_detail_digest = (!technical_detail.is_empty()).then(|| {
            let mut digest = Sha256::new();
            digest.update(technical_detail.as_bytes());
            format!("sha256:{:x}", digest.finalize())
        });
        Self {
            action_execution_id: execution.id.clone(),
            project_id: execution.project_id.clone(),
            change_id: execution.change_id.clone(),
            attempt_id: execution.attempt_id.clone(),
            session_id: execution.session_id.clone(),
            domain: execution.domain,
            kind: execution.kind,
            status: execution.status,
            failed_step: execution
                .steps
                .iter()
                .find(|step| step.status == ActionStepStatus::Failed)
                .map(|step| step.key.clone()),
            error_code: execution.error_code,
            recoverable: execution.recoverable,
            updated_at_ms: execution.updated_at_ms,
            revision: execution.revision,
            technical_detail_digest,
        }
    }
}

pub struct ActionJournal {
    path: PathBuf,
    append_lock: Mutex<()>,
}

impl ActionJournal {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            append_lock: Mutex::new(()),
        }
    }

    pub fn append(&self, execution: &ActionExecution) -> Result<(), ErrorInput> {
        let _guard = self
            .append_lock
            .lock()
            .map_err(|_| "action journal lock poisoned")?;
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent).map_err(|error| {
                ErrorInput::from(error).context("could not create action journal")
            })?;
        }
        let _writer = WriterLease::try_acquire(&self.path)
            .map_err(|error| ErrorInput::from(error).context("could not lease action journal"))?;
        Self::refuse_unsafe_target(&self.path)?;
        let mut line =
            serde_json::to_vec(&ActionJournalRecord::from(execution)).map_err(|error| {
                ErrorInput::from(error).context("could not serialize action execution")
            })?;
        line.push(b'\n');
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
            .map_err(|error| ErrorInput::from(error).context("could not open action journal"))?;
        file.write_all(&line)
            .and_then(|_| file.sync_all())
            .map_err(|error| {
                ErrorInput::from(error).context("could not append action execution")
            })?;
        if let Some(parent) = self.path.parent() {
            fs::File::open(parent)
                .and_then(|directory| directory.sync_all())
                .map_err(|error| {
                    ErrorInput::from(error).context("could not sync action journal directory")
                })?;
        }
        Ok(())
    }

    pub fn prune_change(
        &self,
        change: &ChangeId,
        sessions: &BTreeSet<SessionId>,
    ) -> Result<(), ErrorInput> {
        let _guard = self
            .append_lock
            .lock()
            .map_err(|_| "action journal lock poisoned")?;
        Self::refuse_unsafe_target(&self.path)?;
        if !self.path.exists() {
            return Ok(());
        }
        let writer = WriterLease::try_acquire(&self.path)
            .map_err(|error| ErrorInput::from(error).context("could not lease action journal"))?;
        Self::refuse_unsafe_target(&self.path)?;
        if !self.path.exists() {
            return Ok(());
        }
        let records = Self::read_unlocked(&self.path)?;
        let retained = records
            .into_iter()
            .filter(|record| {
                record.change_id.as_ref() != Some(change)
                    && !record
                        .session_id
                        .as_ref()
                        .is_some_and(|session| sessions.contains(session))
            })
            .collect::<Vec<_>>();
        let mut bytes = Vec::new();
        for record in retained {
            serde_json::to_writer(&mut bytes, &record).map_err(ErrorInput::from)?;
            bytes.push(b'\n');
        }
        managed_storage::publish_bytes(&writer, &self.path, &bytes, PublicationMode::Replace)
            .map_err(|error| {
                ErrorInput::from(error).context("could not publish action journal cleanup")
            })
    }

    pub fn read(path: &Path) -> Result<Vec<ActionJournalRecord>, ErrorInput> {
        Self::refuse_unsafe_target(path)?;
        if !path.exists() {
            return Ok(Vec::new());
        }
        let _writer = WriterLease::try_acquire(path).map_err(|error| {
            ErrorInput::from(error).context("could not lease action journal for read")
        })?;
        Self::refuse_unsafe_target(path)?;
        Self::read_unlocked(path)
    }

    fn refuse_unsafe_target(path: &Path) -> Result<(), ErrorInput> {
        match fs::symlink_metadata(path) {
            Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_file() => {
                Err("action journal path is not a regular file".into())
            }
            Ok(_) => Ok(()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(ErrorInput::from(error).context("could not inspect action journal")),
        }
    }

    fn read_unlocked(path: &Path) -> Result<Vec<ActionJournalRecord>, ErrorInput> {
        let file = match fs::File::open(path) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => {
                return Err(ErrorInput::from(error).context("could not read action journal"));
            }
        };
        BufReader::new(file)
            .lines()
            .enumerate()
            .map(|(index, line)| {
                let line = line.map_err(ErrorInput::from)?;
                serde_json::from_str(&line).map_err(|error| {
                    ErrorInput::from(error)
                        .context(format!("invalid action journal line {}", index + 1))
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod writer_tests;
