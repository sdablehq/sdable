
use crate::{
    ProjectId,
    action::ActionExecutionId,
    authority::{AttemptId, ChangeId},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
#[cfg(test)]
use std::{fs, io, path::Path};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CandidateGate {
    pub command: Vec<String>,
    pub configuration_basis: String,
}

impl CandidateGate {
    pub fn new(command: Vec<String>) -> Result<Self, CandidateGateError> {
        if command.is_empty() || command.iter().any(|part| part.trim().is_empty()) {
            return Err(CandidateGateError::EmptyCommand);
        }
        let configuration_basis = digest(&format!("candidate-gate-v1|{:?}", command));
        Ok(Self {
            command,
            configuration_basis,
        })
    }

    pub fn bind_runtime(&self, runtime_digest: &str) -> Self {
        Self {
            command: self.command.clone(),
            configuration_basis: digest(&format!(
                "candidate-gate-runtime-v1|{}|{}",
                self.configuration_basis, runtime_digest
            )),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CandidateGateOutcome {
    Succeeded,
    Failed,
    Interrupted,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CandidateGateResult {
    pub project_id: ProjectId,
    pub change_id: ChangeId,
    pub attempt_id: AttemptId,
    pub action_execution_id: ActionExecutionId,
    pub material_basis: String,
    pub configuration_basis: String,
    pub outcome: CandidateGateOutcome,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CandidateGateError {
    EmptyCommand,
    Persistence(String),
}

impl std::fmt::Display for CandidateGateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EmptyCommand => write!(f, "candidate gate command cannot be empty"),
            Self::Persistence(message) => write!(f, "candidate gate persistence failed: {message}"),
        }
    }
}
impl std::error::Error for CandidateGateError {}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CandidateGateStore {
    #[serde(default)]
    pub(crate) gates: BTreeMap<ProjectId, CandidateGate>,
    #[serde(default)]
    pub(crate) results: Vec<CandidateGateResult>,
}

impl CandidateGateStore {
    #[cfg(test)]
    pub fn load(path: &Path) -> Result<Self, CandidateGateError> {
        match fs::read_to_string(path) {
            Ok(contents) => serde_json::from_str(&contents)
                .map_err(|e| CandidateGateError::Persistence(e.to_string())),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(CandidateGateError::Persistence(e.to_string())),
        }
    }
    #[cfg(test)]
    pub fn persist(&self, path: &Path) -> Result<(), CandidateGateError> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| CandidateGateError::Persistence(e.to_string()))?;
        }
        let temporary = path.with_extension("json.tmp");
        fs::write(
            &temporary,
            serde_json::to_string_pretty(self)
                .map_err(|e| CandidateGateError::Persistence(e.to_string()))?,
        )
        .map_err(|e| CandidateGateError::Persistence(e.to_string()))?;
        fs::rename(&temporary, path).map_err(|e| CandidateGateError::Persistence(e.to_string()))
    }
    pub fn gate(&self, project_id: &ProjectId) -> Option<CandidateGate> {
        self.gates.get(project_id).cloned()
    }
    pub fn replace_gate(
        &mut self,
        project_id: ProjectId,
        gate: Option<CandidateGate>,
    ) -> Option<CandidateGate> {
        match gate {
            Some(gate) => self.gates.insert(project_id, gate),
            None => self.gates.remove(&project_id),
        }
    }
    pub fn record(&mut self, result: CandidateGateResult) {
        self.results.push(result);
    }
    pub fn results_for_change(
        &self,
        project_id: &ProjectId,
        change_id: &ChangeId,
    ) -> Vec<CandidateGateResult> {
        self.results
            .iter()
            .filter(|r| &r.project_id == project_id && &r.change_id == change_id)
            .cloned()
            .collect()
    }
    pub fn delete_results_for_change(
        &mut self,
        project_id: &ProjectId,
        change_id: &ChangeId,
    ) -> usize {
        let before = self.results.len();
        self.results
            .retain(|result| &result.project_id != project_id || &result.change_id != change_id);
        before - self.results.len()
    }
    pub fn has_success(
        &self,
        project_id: &ProjectId,
        change_id: &ChangeId,
        attempt_id: &AttemptId,
        material_basis: &str,
        configuration_basis: &str,
    ) -> bool {
        self.results
            .iter()
            .rev()
            .find(|r| {
                &r.project_id == project_id
                    && &r.change_id == change_id
                    && &r.attempt_id == attempt_id
                    && r.material_basis == material_basis
                    && r.configuration_basis == configuration_basis
            })
            .is_some_and(|result| result.outcome == CandidateGateOutcome::Succeeded)
    }
}

fn digest(value: &str) -> String {
    let mut digest = Sha256::new();
    digest.update(value.as_bytes());
    format!("sha256:{:x}", digest.finalize())
}

#[cfg(test)]
mod tests;
