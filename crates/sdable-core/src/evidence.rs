use crate::{
    ProjectId,
    action::ActionExecutionId,
    authority::{AttemptId, ChangeId},
    session::SessionId,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
#[cfg(test)]
use std::{fs, io, path::Path};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct EvidenceId(String);
impl EvidenceId {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}
impl From<String> for EvidenceId {
    fn from(v: String) -> Self {
        Self(v)
    }
}
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct EvidenceBindingId(String);
impl EvidenceBindingId {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}
impl From<String> for EvidenceBindingId {
    fn from(value: String) -> Self {
        Self(value)
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EvidenceKind {
    Text,
    Code,
    Terminal,
    Image,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EvidenceRange {
    pub start_line: u32,
    pub end_line: u32,
}

/// Where an extractable observation came from. The range is the interval actually saved.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum EvidenceOrigin {
    CommitFile {
        path: String,
        commit: String,
        range: EvidenceRange,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        requested_range: Option<EvidenceRange>,
    },
    WorktreeFile {
        path: String,
        file_hash: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        head: Option<String>,
        range: EvidenceRange,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        requested_range: Option<EvidenceRange>,
    },
    TerminalCapture {
        capture_id: String,
        range: EvidenceRange,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        requested_range: Option<EvidenceRange>,
    },
}

/// The Agent-selected source of a code or terminal observation, before extraction.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum EvidenceReference {
    CommitFile {
        path: String,
        commit: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        range: Option<EvidenceRange>,
    },
    WorktreeFile {
        path: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        range: Option<EvidenceRange>,
    },
    TerminalCapture {
        capture_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        range: Option<EvidenceRange>,
    },
}

impl EvidenceReference {
    pub fn matches(&self, origin: &EvidenceOrigin) -> bool {
        match (self, origin) {
            (
                Self::CommitFile {
                    path,
                    commit,
                    range,
                },
                EvidenceOrigin::CommitFile {
                    path: saved_path,
                    commit: saved_commit,
                    requested_range,
                    ..
                },
            ) => path == saved_path && commit == saved_commit && range == requested_range,
            (
                Self::WorktreeFile { path, range },
                EvidenceOrigin::WorktreeFile {
                    path: saved_path,
                    requested_range,
                    ..
                },
            ) => path == saved_path && range == requested_range,
            (
                Self::TerminalCapture { capture_id, range },
                EvidenceOrigin::TerminalCapture {
                    capture_id: saved_id,
                    requested_range,
                    ..
                },
            ) => capture_id == saved_id && range == requested_range,
            _ => false,
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum EvidenceSource {
    HostObservation,
    HumanAdmission,
    #[default]
    AgentReport,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EvidenceRecord {
    pub id: EvidenceId,
    pub project_id: ProjectId,
    pub change_id: ChangeId,
    pub attempt_id: AttemptId,
    pub observer_session: Option<SessionId>,
    #[serde(default)]
    pub source: EvidenceSource,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_action_execution: Option<ActionExecutionId>,
    pub kind: EvidenceKind,
    pub content_hash: String,
    #[serde(deserialize_with = "review::present_option")]
    pub summary: Option<String>,
    pub content: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<EvidenceOrigin>,
    #[serde(
        default,
        rename = "requirementKey",
        skip_serializing_if = "Option::is_none"
    )]
    legacy_requirement_key: Option<String>,
    #[serde(
        default,
        rename = "candidateBasis",
        skip_serializing_if = "Option::is_none"
    )]
    legacy_basis: Option<String>,
    #[serde(default, rename = "limitations", skip_serializing_if = "Vec::is_empty")]
    legacy_limitations: Vec<String>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EvidenceInput {
    pub summary: String,
    pub kind: EvidenceKind,
    pub content: String,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvidenceSnapshot {
    pub kind: EvidenceKind,
    pub summary: String,
    pub content: String,
    pub origin: Option<EvidenceOrigin>,
}
impl From<EvidenceInput> for EvidenceSnapshot {
    fn from(input: EvidenceInput) -> Self {
        Self {
            kind: input.kind,
            summary: input.summary,
            content: input.content,
            origin: None,
        }
    }
}
impl EvidenceSnapshot {
    fn legacy_input(&self) -> EvidenceInput {
        EvidenceInput {
            summary: self.summary.clone(),
            kind: self.kind,
            content: self.content.clone(),
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EvidenceBindingInput {
    pub requirement_key: String,
    pub applicability_rationale: String,
    #[serde(default)]
    pub limitations: Vec<String>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EvidenceBinding {
    pub id: EvidenceBindingId,
    pub evidence_id: EvidenceId,
    pub requirement_key: String,
    pub applicability_rationale: String,
    pub limitations: Vec<String>,
    pub source: EvidenceSource,
    pub material_basis: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_action_execution: Option<ActionExecutionId>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvidenceProvenance {
    pub source: EvidenceSource,
    pub source_action_execution: Option<ActionExecutionId>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EvidenceSubmissionResult {
    pub evidence: EvidenceRecord,
    pub bindings: Vec<EvidenceBinding>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EvidenceError {
    DuplicateCommand(String),
    CommandPayloadMismatch(String),
    EmptyContent,
    InvalidSummary,
    InvalidImageDataUri,
    EmptyRequirement,
    EmptyCandidateBasis,
    EmptyRationale,
    EvidenceNotFound(EvidenceId),
    EvidenceAuthorityMismatch,
    TrustedSourceRequiresActionExecution,
    Persistence(String),
}
impl EvidenceError {
    pub fn into_admission_input(self) -> crate::error::ErrorInput {
        match self {
            Self::Persistence(_) => crate::error::ErrorInput::source(self),
            _ => crate::error::ErrorInput::source(crate::error::OperationRejection::from_source(
                self,
            )),
        }
    }
}
impl std::fmt::Display for EvidenceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::DuplicateCommand(x) => write!(f, "evidence command already applied: {x}"),
            Self::CommandPayloadMismatch(x) => write!(f, "evidence command payload changed: {x}"),
            Self::InvalidImageDataUri => f.write_str(
                "Image submission requires an original image data URI (data:image/<type>;base64,...)",
            ),
            Self::InvalidSummary => write!(
                f,
                "summary must contain 1 to 160 Unicode characters on one line"
            ),
            Self::EmptyContent => write!(f, "evidence content cannot be empty"),
            Self::EmptyRequirement => write!(f, "requirement key cannot be empty"),
            Self::EmptyCandidateBasis => write!(f, "material basis cannot be empty"),
            Self::EmptyRationale => write!(f, "binding applicability rationale cannot be empty"),
            Self::EvidenceNotFound(x) => write!(f, "evidence not found: {}", x.as_str()),
            Self::EvidenceAuthorityMismatch => {
                write!(
                    f,
                    "evidence does not belong to the current Project, Change, and Attempt"
                )
            }
            Self::TrustedSourceRequiresActionExecution => {
                write!(f, "trusted binding requires a source ActionExecution")
            }
            Self::Persistence(x) => write!(f, "evidence persistence failed: {x}"),
        }
    }
}
impl std::error::Error for EvidenceError {}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) enum Outcome {
    Layout10(storage_v10::evidence::Outcome),
    Submission(EvidenceSubmissionResult),
    Bindings(Vec<EvidenceBinding>),
    Evidence(EvidenceRecord),
    Batch(Vec<EvidenceRecord>),
}
impl Outcome {
    pub(crate) fn projected(&self) -> Self {
        match self {
            Self::Layout10(original) => original.current(),
            value => value.clone(),
        }
    }
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EvidenceStore {
    #[serde(default)]
    pub(crate) reviews: BTreeMap<SessionId, review::EvidenceReview>,
    pub(crate) evidence: BTreeMap<EvidenceId, EvidenceRecord>,
    #[serde(default)]
    pub(crate) bindings: BTreeMap<EvidenceBindingId, EvidenceBinding>,
    #[serde(default)]
    pub(crate) command_payloads: BTreeMap<String, String>,
    #[serde(default)]
    pub(crate) command_outcomes: BTreeMap<String, Outcome>,
    #[serde(default)]
    pub(crate) command_scopes: BTreeMap<String, (ProjectId, ChangeId)>,
}

pub mod resources;
pub mod review;
pub(crate) mod storage_v10;

impl EvidenceStore {
    #[cfg(test)]
    pub fn submit(
        &mut self,
        p: &ProjectId,
        c: &ChangeId,
        a: &AttemptId,
        key: String,
        basis: String,
        session: Option<SessionId>,
        kind: EvidenceKind,
        content: String,
        limitations: Vec<String>,
        command: String,
    ) -> Result<EvidenceRecord, EvidenceError> {
        self.submit_evidence(
            p,
            c,
            a,
            session,
            EvidenceInput {
                kind,
                content,
                summary: "Evidence observation".into(),
            },
            vec![EvidenceBindingInput {
                requirement_key: key,
                applicability_rationale: "Agent-proposed applicability".into(),
                limitations,
            }],
            basis,
            EvidenceProvenance {
                source: EvidenceSource::AgentReport,
                source_action_execution: None,
            },
            command,
        )
        .map(|x| x.evidence)
    }
    #[cfg(test)]
    pub fn submit_with_provenance(
        &mut self,
        p: &ProjectId,
        c: &ChangeId,
        a: &AttemptId,
        key: String,
        basis: String,
        session: Option<SessionId>,
        kind: EvidenceKind,
        content: String,
        limitations: Vec<String>,
        provenance: EvidenceProvenance,
        command: String,
    ) -> Result<EvidenceRecord, EvidenceError> {
        self.submit_evidence(
            p,
            c,
            a,
            session,
            EvidenceInput {
                kind,
                content,
                summary: "Evidence observation".into(),
            },
            vec![EvidenceBindingInput {
                requirement_key: key,
                applicability_rationale: "Legacy applicability".into(),
                limitations,
            }],
            basis,
            provenance,
            command,
        )
        .map(|x| x.evidence)
    }
    #[cfg(test)]
    pub fn load(path: &Path) -> Result<Self, EvidenceError> {
        match fs::read_to_string(path) {
            Ok(x) => {
                let s: Self = serde_json::from_str(&x)
                    .map_err(|e| EvidenceError::Persistence(e.to_string()))?;
                for evidence in s.evidence.values() {
                    if resources::content_hash(evidence.kind, &evidence.content)?
                        != evidence.content_hash
                    {
                        return Err(EvidenceError::Persistence(format!(
                            "evidence content hash mismatch: {}",
                            evidence.id.as_str()
                        )));
                    }
                }
                Ok(s)
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(EvidenceError::Persistence(e.to_string())),
        }
    }
    #[cfg(test)]
    pub fn persist(&self, path: &Path) -> Result<(), EvidenceError> {
        if let Some(p) = path.parent() {
            fs::create_dir_all(p).map_err(|e| EvidenceError::Persistence(e.to_string()))?
        }
        let tmp = path.with_extension("json.tmp");
        fs::write(
            &tmp,
            serde_json::to_string(self).map_err(|e| EvidenceError::Persistence(e.to_string()))?,
        )
        .map_err(|e| EvidenceError::Persistence(e.to_string()))?;
        fs::rename(tmp, path).map_err(|e| EvidenceError::Persistence(e.to_string()))
    }
    pub fn submission_receipt(&self, command: &str) -> Option<EvidenceSubmissionResult> {
        match self.command_outcomes.get(command).map(Outcome::projected) {
            Some(Outcome::Submission(result)) => Some(result),
            _ => None,
        }
    }

    pub fn submit_evidence(
        &mut self,
        p: &ProjectId,
        c: &ChangeId,
        a: &AttemptId,
        session: Option<SessionId>,
        input: EvidenceInput,
        bindings: Vec<EvidenceBindingInput>,
        basis: String,
        provenance: EvidenceProvenance,
        command: String,
    ) -> Result<EvidenceSubmissionResult, EvidenceError> {
        self.submit_snapshot(
            p,
            c,
            a,
            session,
            input.into(),
            bindings,
            basis,
            provenance,
            command,
        )
    }

    pub fn submit_snapshot(
        &mut self,
        p: &ProjectId,
        c: &ChangeId,
        a: &AttemptId,
        session: Option<SessionId>,
        mut input: EvidenceSnapshot,
        bindings: Vec<EvidenceBindingInput>,
        basis: String,
        provenance: EvidenceProvenance,
        command: String,
    ) -> Result<EvidenceSubmissionResult, EvidenceError> {
        input.summary = normalize_summary(&input.summary)?;
        if input.content.trim().is_empty() {
            return Err(EvidenceError::EmptyContent);
        }
        validate(&bindings, &basis, &provenance)?;
        let payload = match &input.origin {
            None => format!(
                "{p:?}{c:?}{a:?}{session:?}{:?}{bindings:?}{basis}",
                input.legacy_input()
            ),
            Some(_) => {
                format!("{p:?}{c:?}{a:?}{session:?}{input:?}{bindings:?}{basis}")
            }
        };
        if let Some(o) = self.replay(&command, &payload)? {
            return match o {
                Outcome::Submission(x) => Ok(x),
                _ => Err(EvidenceError::DuplicateCommand(command)),
            };
        }
        let mut next = self.clone();
        let id = EvidenceId(stable(&format!("{command}|{}", stable(&payload))));
        let record = EvidenceRecord {
            id: id.clone(),
            project_id: p.clone(),
            change_id: c.clone(),
            attempt_id: a.clone(),
            observer_session: session,
            source: provenance.source,
            source_action_execution: provenance.source_action_execution.clone(),
            kind: input.kind,
            content_hash: resources::content_hash(input.kind, &input.content)?,
            summary: Some(input.summary),
            content: input.content,
            origin: input.origin,
            legacy_requirement_key: None,
            legacy_basis: None,
            legacy_limitations: vec![],
        };
        next.evidence.insert(id.clone(), record.clone());
        let made = next.make_bindings(&id, bindings, basis, provenance, &command);
        let result = EvidenceSubmissionResult {
            evidence: record,
            bindings: made,
        };
        next.record(command, payload, Outcome::Submission(result.clone()), p, c);
        *self = next;
        Ok(result)
    }
    pub fn bind_evidence(
        &mut self,
        p: &ProjectId,
        c: &ChangeId,
        a: &AttemptId,
        id: &EvidenceId,
        bindings: Vec<EvidenceBindingInput>,
        basis: String,
        provenance: EvidenceProvenance,
        command: String,
    ) -> Result<Vec<EvidenceBinding>, EvidenceError> {
        let evidence = self
            .evidence
            .get(id)
            .ok_or_else(|| EvidenceError::EvidenceNotFound(id.clone()))?;
        if &evidence.project_id != p || &evidence.change_id != c || &evidence.attempt_id != a {
            return Err(EvidenceError::EvidenceAuthorityMismatch);
        }
        validate(&bindings, &basis, &provenance)?;
        let payload = format!("{id:?}{bindings:?}{basis}{provenance:?}");
        if let Some(o) = self.replay(&command, &payload)? {
            return match o {
                Outcome::Bindings(x) => Ok(x),
                _ => Err(EvidenceError::DuplicateCommand(command)),
            };
        }
        let mut next = self.clone();
        let made = next.make_bindings(id, bindings, basis, provenance, &command);
        next.record(command, payload, Outcome::Bindings(made.clone()), p, c);
        *self = next;
        Ok(made)
    }
    fn make_bindings(
        &mut self,
        id: &EvidenceId,
        inputs: Vec<EvidenceBindingInput>,
        basis: String,
        p: EvidenceProvenance,
        command: &str,
    ) -> Vec<EvidenceBinding> {
        inputs
            .into_iter()
            .enumerate()
            .map(|(n, x)| {
                let b = EvidenceBinding {
                    id: EvidenceBindingId(stable(&format!(
                        "{}|{}|{}|{command}|{n}",
                        id.as_str(),
                        x.requirement_key,
                        basis
                    ))),
                    evidence_id: id.clone(),
                    requirement_key: x.requirement_key,
                    applicability_rationale: x.applicability_rationale,
                    limitations: x.limitations,
                    source: p.source,
                    material_basis: basis.clone(),
                    source_action_execution: p.source_action_execution.clone(),
                };
                self.bindings.insert(b.id.clone(), b.clone());
                b
            })
            .collect()
    }
    pub fn evidence_for_change(&self, p: &ProjectId, c: &ChangeId) -> Vec<EvidenceRecord> {
        self.evidence
            .values()
            .filter(|e| &e.project_id == p && &e.change_id == c)
            .cloned()
            .collect()
    }
    pub fn evidence_for_project(&self, p: &ProjectId) -> Vec<EvidenceRecord> {
        self.evidence
            .values()
            .filter(|e| &e.project_id == p)
            .cloned()
            .collect()
    }
    pub fn bindings_for_change(&self, p: &ProjectId, c: &ChangeId) -> Vec<EvidenceBinding> {
        let ids = self
            .evidence_for_change(p, c)
            .into_iter()
            .map(|e| e.id)
            .collect::<Vec<_>>();
        self.bindings
            .values()
            .filter(|b| ids.contains(&b.evidence_id))
            .cloned()
            .collect()
    }
    pub fn bindings_for_project(&self, p: &ProjectId) -> Vec<EvidenceBinding> {
        let ids = self
            .evidence_for_project(p)
            .into_iter()
            .map(|e| e.id)
            .collect::<Vec<_>>();
        self.bindings
            .values()
            .filter(|b| ids.contains(&b.evidence_id))
            .cloned()
            .collect()
    }
    pub fn delete_for_change(&mut self, p: &ProjectId, c: &ChangeId) -> usize {
        let commands: Vec<_> = self
            .command_scopes
            .iter()
            .filter(|(_, (project, change))| project == p && change == c)
            .map(|(key, _)| key.clone())
            .collect();
        for key in commands {
            self.command_payloads.remove(&key);
            self.command_outcomes.remove(&key);
            self.command_scopes.remove(&key);
        }
        self.reviews
            .retain(|_, review| &review.input.project_id != p || &review.input.change_id != c);
        let ids = self
            .evidence_for_change(p, c)
            .into_iter()
            .map(|e| e.id)
            .collect::<Vec<_>>();
        self.evidence.retain(|id, _| !ids.contains(id));
        self.bindings.retain(|_, b| !ids.contains(&b.evidence_id));
        self.remove_command_outcomes_for_evidence(&ids);
        ids.len()
    }

    pub fn prune_orphaned_changes(
        &mut self,
        valid_changes: &BTreeSet<(ProjectId, ChangeId)>,
    ) -> usize {
        self.reviews.retain(|_, review| {
            valid_changes.contains(&(
                review.input.project_id.clone(),
                review.input.change_id.clone(),
            ))
        });
        let mut ids = self
            .evidence
            .values()
            .filter(|evidence| {
                !valid_changes.contains(&(evidence.project_id.clone(), evidence.change_id.clone()))
            })
            .map(|evidence| evidence.id.clone())
            .collect::<BTreeSet<_>>();
        for outcome in self.command_outcomes.values() {
            match outcome {
                Outcome::Submission(submission) => {
                    let evidence = &submission.evidence;
                    if !valid_changes
                        .contains(&(evidence.project_id.clone(), evidence.change_id.clone()))
                    {
                        ids.insert(evidence.id.clone());
                    }
                }
                Outcome::Evidence(evidence) => {
                    if !valid_changes
                        .contains(&(evidence.project_id.clone(), evidence.change_id.clone()))
                    {
                        ids.insert(evidence.id.clone());
                    }
                }
                Outcome::Batch(evidence) => {
                    ids.extend(
                        evidence
                            .iter()
                            .filter(|record| {
                                !valid_changes.contains(&(
                                    record.project_id.clone(),
                                    record.change_id.clone(),
                                ))
                            })
                            .map(|record| record.id.clone()),
                    );
                }
                Outcome::Bindings(_) => {}
                Outcome::Layout10(original) => ids.extend(
                    original
                        .observation_owners()
                        .into_iter()
                        .filter(|(project, change, _)| {
                            !valid_changes.contains(&(project.clone(), change.clone()))
                        })
                        .map(|(_, _, id)| id),
                ),
            }
        }
        self.evidence.retain(|id, _| !ids.contains(id));
        self.bindings
            .retain(|_, binding| !ids.contains(&binding.evidence_id));
        self.remove_command_outcomes_for_evidence(&ids.iter().cloned().collect::<Vec<_>>());
        ids.len()
    }

    fn remove_command_outcomes_for_evidence(&mut self, ids: &[EvidenceId]) {
        self.command_outcomes.retain(|_, outcome| match outcome {
            Outcome::Submission(submission) => !ids.contains(&submission.evidence.id),
            Outcome::Bindings(bindings) => bindings
                .iter()
                .all(|binding| !ids.contains(&binding.evidence_id)),
            Outcome::Evidence(evidence) => !ids.contains(&evidence.id),
            Outcome::Batch(evidence) => evidence.iter().all(|record| !ids.contains(&record.id)),
            Outcome::Layout10(original) => original
                .evidence_references()
                .iter()
                .all(|id| !ids.contains(id)),
        });
        self.command_payloads
            .retain(|command_id, _| self.command_outcomes.contains_key(command_id));
        self.command_scopes
            .retain(|command_id, _| self.command_outcomes.contains_key(command_id));
    }
    fn replay(&self, id: &str, payload: &str) -> Result<Option<Outcome>, EvidenceError> {
        match self.command_payloads.get(id) {
            None => Ok(None),
            Some(x) if x == &stable(payload) => {
                Ok(self.command_outcomes.get(id).map(Outcome::projected))
            }
            Some(_) => Err(EvidenceError::CommandPayloadMismatch(id.into())),
        }
    }
    fn record(
        &mut self,
        id: String,
        payload: String,
        out: Outcome,
        project: &ProjectId,
        change: &ChangeId,
    ) {
        self.command_scopes
            .insert(id.clone(), (project.clone(), change.clone()));
        self.command_payloads.insert(id.clone(), stable(&payload));
        self.command_outcomes.insert(id, out);
    }
}
fn validate(
    xs: &[EvidenceBindingInput],
    basis: &str,
    p: &EvidenceProvenance,
) -> Result<(), EvidenceError> {
    if !xs.is_empty() && basis.trim().is_empty() {
        return Err(EvidenceError::EmptyCandidateBasis);
    }
    if p.source != EvidenceSource::AgentReport && p.source_action_execution.is_none() {
        return Err(EvidenceError::TrustedSourceRequiresActionExecution);
    }
    for x in xs {
        if x.requirement_key.trim().is_empty() {
            return Err(EvidenceError::EmptyRequirement);
        }
        if x.applicability_rationale.trim().is_empty() {
            return Err(EvidenceError::EmptyRationale);
        }
    }
    Ok(())
}
fn hash(x: &str) -> String {
    let mut d = Sha256::new();
    d.update(x.as_bytes());
    format!("sha256:{:x}", d.finalize())
}
fn stable(x: &str) -> String {
    let mut d = Sha256::new();
    d.update(x.as_bytes());
    format!("evidence:{:x}", d.finalize())
}
pub fn normalize_summary(value: &str) -> Result<String, EvidenceError> {
    let value = value.trim();
    if value.is_empty()
        || value.chars().count() > 160
        || value
            .chars()
            .any(|c| matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}'))
    {
        return Err(EvidenceError::InvalidSummary);
    }
    Ok(value.to_owned())
}

#[cfg(test)]
mod binding_tests;
#[cfg(test)]
mod snapshot_tests;
