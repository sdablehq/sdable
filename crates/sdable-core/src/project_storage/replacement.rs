use super::{filesystem as disk, *};
use sha2::{Digest, Sha256};
use std::{fs, path::Path};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ReplacementPhase {
    Preparing,
    BackedUp,
    Sealed,
    Completed,
    Aborted,
}

impl ReplacementPhase {
    pub fn is_pending(self) -> bool {
        matches!(self, Self::Preparing | Self::BackedUp | Self::Sealed)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReplacementReceipt {
    pub request_id: String,
    pub project_id: ProjectId,
    pub source: ActivationManifest,
    pub target: ActivationManifest,
    pub source_checksum: String,
    pub plan: serde_json::Value,
    pub phase: ReplacementPhase,
}

pub(super) fn refuse_pending(paths: &ProjectDataPaths) -> Result<()> {
    for receipt in read_receipts(paths)? {
        if receipt.phase.is_pending() {
            return Err(ProjectStorageError::MaintenancePending {
                request_id: receipt.request_id,
                phase: receipt.phase,
            });
        }
    }
    Ok(())
}

fn read_receipts(paths: &ProjectDataPaths) -> Result<Vec<ReplacementReceipt>> {
    let mut receipts = Vec::new();
    for entry in fs::read_dir(&paths.management_root).map_err(failure)? {
        let path = entry.map_err(failure)?.path();
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if name.starts_with(".data-maintenance-") && name.ends_with(".json") {
            disk::check_path(&paths.management_root, &path, true)?;
            let receipt: ReplacementReceipt = disk::read_json(&path)?;
            if receipt.project_id != paths.project_id {
                return Err(ProjectStorageError::OwnerMismatch {
                    expected: paths.project_id.as_str().into(),
                    actual: receipt.project_id.as_str().into(),
                });
            }
            if path != receipt_path(&paths.management_root, &receipt.request_id) {
                return Err(ProjectStorageError::Conflict(
                    "Project maintenance receipt path mismatch".into(),
                ));
            }
            receipts.push(receipt);
        }
    }
    Ok(receipts)
}

fn receipt_path(root: &Path, request_id: &str) -> PathBuf {
    let suffix = format!("{:x}", Sha256::digest(request_id.as_bytes()));
    root.join(format!(".data-maintenance-{suffix}.json"))
}

#[cfg(test)]
mod tests;
