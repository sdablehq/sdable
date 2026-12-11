use super::*;
use sdable_core::error::ErrorInput;
use sdable_core::evidence::{EvidenceInput, EvidenceKind};
use sha2::{Digest, Sha256};

#[derive(Deserialize)]
#[serde(untagged)]
pub(super) enum SubmissionInput {
    Capture(CaptureReference),
    Code(CodeReference),
    Terminal(TerminalReference),
    Inline(InlineObservation),
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct InlineObservation {
    kind: EvidenceKind,
    summary: String,
    content: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct CodeReference {
    kind: CodeKind,
    summary: String,
    path: String,
    #[serde(default)]
    commit: Option<String>,
    #[serde(default)]
    range: Option<RangeInput>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct TerminalReference {
    kind: TerminalKind,
    summary: String,
    capture_id: String,
    #[serde(default)]
    range: Option<RangeInput>,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "camelCase")]
enum CodeKind {
    Code,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "camelCase")]
enum TerminalKind {
    Terminal,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RangeInput {
    start_line: u32,
    end_line: u32,
}

impl RangeInput {
    fn to_evidence_range(self) -> sdable_core::evidence::EvidenceRange {
        sdable_core::evidence::EvidenceRange {
            start_line: self.start_line,
            end_line: self.end_line,
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct CaptureReference {
    capture_id: String,
    summary: String,
}

pub(super) fn image_digest(bytes: &[u8]) -> String {
    format!("sha256:{:x}", Sha256::digest(bytes))
}

pub(super) fn context_documents(
    store: &sdable_core::runtime::RuntimeStore,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
    attempt: &sdable_core::authority::AttemptId,
) -> Result<Vec<sdable_core::session_context::ContextDocument>, ErrorInput> {
    let mut documents = Vec::new();
    for record in store.captures_for_attempt(project, attempt) {
        if &record.change_id != change {
            continue;
        }
        documents.push(sdable_core::session_context::ContextDocument {
            kind: "previewCapture".into(), key: record.capture.id.clone(), path: String::new(),
            content: serde_json::to_string(&serde_json::json!({
                "capture": record.capture, "source": {"serviceId":record.source_service_id,
                    "runtimeRevision":record.source_runtime_revision,"runtimeBasisDigest":record.source_runtime_basis_digest,
                    "bundle":record.source_bundle},
                "instruction":"Registered observation; it does not determine Requirement status. Inspect capture-time basis, time and source; do not infer it belongs to the current process. Submit the exact captureId and an author summary through sdable_submit_evidence; Host validates current basis and original digest."
            })).map_err(ErrorInput::from)?,
        });
    }
    Ok(documents)
}

pub(super) fn current_basis(
    state: &RegistryState,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
) -> Result<String, ErrorInput> {
    let runtime = load_change_runtime(state, project, change)?;
    basis_for_change(state, &runtime.change)
}

pub(super) fn basis_for_change(
    state: &RegistryState,
    change: &ChangeRecord,
) -> Result<String, ErrorInput> {
    state
        .git
        .execute_sync(|git| basis_for_change_with_git(state, git, change))
}

pub(super) fn basis_for_change_with_git(
    state: &RegistryState,
    git: &crate::git::GitSession,
    change: &ChangeRecord,
) -> Result<String, ErrorInput> {
    basis_for_change_with_git_and_continuation(state, git, change, None)
}

pub(super) fn basis_for_change_with_git_and_continuation(
    state: &RegistryState,
    git: &crate::git::GitSession,
    change: &ChangeRecord,
    permit: Option<&crate::control_plane::project_handle::ProjectContinuation>,
) -> Result<String, ErrorInput> {
    let source = registered_project_source(state, &change.project_id)?;
    let workspace = verified_change_workspace(git, &source, change)?.path;
    attempt_verification_basis_with_continuation(
        state,
        &change.project_id,
        change
            .attempt_id
            .as_ref()
            .ok_or_else(|| agents::tool_rejection("Evidence requires a bound Attempt"))?,
        git.material_fingerprint(&workspace)
            .map_err(ErrorInput::source)?,
        permit,
    )
}

pub(super) fn read_for_admission(
    state: &RegistryState,
    project: &ProjectId,
    attempt: &sdable_core::authority::AttemptId,
    capture_id: &str,
    basis: &str,
) -> Result<(sdable_core::runtime::PreviewCapture, Vec<u8>), ErrorInput> {
    let (capture, bytes) =
        super::capture_files::read_registered(state, project, attempt, capture_id)?;
    validate_original(&capture, basis, &bytes)?;
    Ok((capture, bytes))
}

fn validate_original(
    capture: &sdable_core::runtime::PreviewCapture,
    basis: &str,
    bytes: &[u8],
) -> Result<(), ErrorInput> {
    let captured_basis = capture.verification_basis.as_deref().ok_or_else(|| {
        agents::tool_rejection("Capture has no recorded verification basis; capture again")
    })?;
    crate::git::GitMaterialError::check_material_basis(
        captured_basis,
        basis,
        "Capture was collected on a different verification basis",
    )
    .map_err(ErrorInput::source)?;
    let expected = capture.image_sha256.as_deref().ok_or_else(|| {
        agents::tool_rejection("Capture has no original image digest; capture again")
    })?;
    if image_digest(bytes) != expected {
        return Err(agents::tool_rejection(
            "Capture original image has changed; capture again",
        ));
    }
    Ok(())
}

#[cfg(test)]
fn read_original(
    capture: &sdable_core::runtime::PreviewCapture,
    basis: &str,
) -> Result<Vec<u8>, ErrorInput> {
    let bytes = std::fs::read(&capture.file_path)
        .map_err(|error| ErrorInput::from(error).context("could not read Capture original"))?;
    validate_original(capture, basis, &bytes)?;
    Ok(bytes)
}

pub(super) fn submit(
    state: &RegistryState,
    project_id: String,
    change_id: String,
    input: SubmissionInput,
    bindings: Vec<sdable_core::evidence::EvidenceBindingInput>,
    command: String,
    observer: Option<sdable_core::session::SessionId>,
) -> Result<serde_json::Value, ErrorInput> {
    let reference = match input {
        SubmissionInput::Inline(input) => {
            if requires_source_reference(input.kind) {
                return Err(agents::tool_rejection(
                    "Code and terminal Evidence require a source reference; use kind=code with path or kind=terminal with captureId",
                ));
            }
            return submit_evidence_inner(
                state,
                project_id,
                change_id,
                EvidenceInput {
                    kind: input.kind,
                    summary: input.summary,
                    content: input.content,
                },
                bindings,
                command,
                observer,
            )
            .and_then(|r| serde_json::to_value(r).map_err(ErrorInput::from));
        }
        SubmissionInput::Code(input) => ReferenceSubmission::code(input)?,
        SubmissionInput::Terminal(input) => ReferenceSubmission::terminal(input),
        SubmissionInput::Capture(reference) => {
            return submit_capture(
                state, project_id, change_id, reference, bindings, command, observer,
            );
        }
    };
    submit_reference(
        state, project_id, change_id, reference, bindings, command, observer,
    )
}

fn requires_source_reference(kind: EvidenceKind) -> bool {
    matches!(kind, EvidenceKind::Code | EvidenceKind::Terminal)
}

const EVIDENCE_COMMIT_FIELD: &str = "evidence.commit";

fn commit_field_rejection(message: String) -> ErrorInput {
    agents::tool_rejection_data(
        message.clone(),
        serde_json::json!({"issues": [{"path": EVIDENCE_COMMIT_FIELD, "message": message}]}),
    )
}

fn require_complete_commit(commit: &str) -> Result<(), ErrorInput> {
    if crate::git::valid_oid(commit) {
        return Ok(());
    }
    Err(commit_field_rejection(format!(
        "{EVIDENCE_COMMIT_FIELD} must be the complete 40- or 64-character hexadecimal Git commit identity and cannot be all zeros; received {commit:?}. Provide the full commit hash, or omit {EVIDENCE_COMMIT_FIELD} to read the admission-time worktree."
    )))
}

/// Git accepts object names case-insensitively but reports the canonical lowercase identity.
pub(super) fn normalize_commit(commit: &str) -> String {
    commit.to_ascii_lowercase()
}

/// Rejects an input that Git proved to be a prefix of a complete object identity.
pub(super) fn abbreviated_commit_rejection(supplied: &str, resolved: &str) -> ErrorInput {
    commit_field_rejection(format!(
        "{EVIDENCE_COMMIT_FIELD} {supplied:?} is not the complete commit identity; Git resolved it to {resolved}. Provide the full commit hash, or omit {EVIDENCE_COMMIT_FIELD} to read the admission-time worktree."
    ))
}

struct ReferenceSubmission {
    kind: EvidenceKind,
    summary: String,
    reference: sdable_core::evidence::EvidenceReference,
}

impl ReferenceSubmission {
    fn code(input: CodeReference) -> Result<Self, ErrorInput> {
        match input.kind {
            CodeKind::Code => {}
        }
        let CodeReference {
            kind: _,
            summary,
            path,
            commit,
            range,
        } = input;
        if let Some(commit) = commit.as_deref() {
            require_complete_commit(commit)?;
        }
        let commit = commit.map(|commit| normalize_commit(&commit));
        let range = range.map(RangeInput::to_evidence_range);
        Ok(Self {
            kind: EvidenceKind::Code,
            summary,
            reference: match commit {
                Some(commit) => sdable_core::evidence::EvidenceReference::CommitFile {
                    path,
                    commit,
                    range,
                },
                None => sdable_core::evidence::EvidenceReference::WorktreeFile { path, range },
            },
        })
    }

    fn terminal(input: TerminalReference) -> Self {
        match input.kind {
            TerminalKind::Terminal => {}
        }
        let TerminalReference {
            kind: _,
            summary,
            capture_id,
            range,
        } = input;
        Self {
            kind: EvidenceKind::Terminal,
            summary,
            reference: sdable_core::evidence::EvidenceReference::TerminalCapture {
                capture_id,
                range: range.map(RangeInput::to_evidence_range),
            },
        }
    }
}

fn submit_reference(
    state: &RegistryState,
    project_id: String,
    change_id: String,
    submission: ReferenceSubmission,
    bindings: Vec<sdable_core::evidence::EvidenceBindingInput>,
    command: String,
    observer: Option<sdable_core::session::SessionId>,
) -> Result<serde_json::Value, ErrorInput> {
    let summary = sdable_core::evidence::normalize_summary(&submission.summary)
        .map_err(sdable_core::evidence::EvidenceError::into_admission_input)?;
    let project = ProjectId::from(project_id.clone());
    let change = sdable_core::authority::ChangeId::from(change_id.clone());
    ensure_registered_project(state, &project)?;
    let runtime = load_change_runtime(state, &project, &change)?;
    let attempt = runtime
        .attempt
        .as_ref()
        .ok_or_else(|| agents::tool_rejection("Evidence requires a bound Attempt"))?
        .id
        .clone();
    if let Some(receipt) = state.change.authority.read_owned(&project, |repository| {
        repository.replay_referenced_evidence(
            &project,
            &change,
            submission.kind,
            &submission.reference,
            &summary,
            &bindings,
            &command,
        )
    })? {
        return serde_json::to_value(receipt).map_err(ErrorInput::from);
    }
    let running = load_bound_running_runtime(state, &project, &change)?;
    let source = registered_project_source(state, &project)?;
    let workspace = state
        .git
        .execute_sync(|git| verified_change_workspace(git, &source, &running.change))?;
    let workspace_id = running
        .change
        .workspace
        .id
        .as_ref()
        .ok_or_else(|| agents::tool_rejection("Change has no Workspace identity"))?
        .clone();
    let (content, origin) = super::evidence_reference_source::resolve(
        &super::evidence_reference_source::ReferenceContext {
            state,
            project: &project,
            attempt: &attempt,
            source: &source,
            workspace: &workspace.path,
            workspace_id: workspace_id.as_str(),
            head: workspace.head.as_deref(),
        },
        &submission.reference,
    )?;
    submit_snapshot_inner(
        state,
        project_id,
        change_id,
        sdable_core::evidence::EvidenceSnapshot {
            kind: submission.kind,
            summary,
            content,
            origin: Some(origin),
        },
        bindings,
        command,
        observer,
    )
    .and_then(|result| serde_json::to_value(result).map_err(ErrorInput::from))
}

fn submit_capture(
    state: &RegistryState,
    project_id: String,
    change_id: String,
    reference: CaptureReference,
    bindings: Vec<sdable_core::evidence::EvidenceBindingInput>,
    _command: String,
    observer: Option<sdable_core::session::SessionId>,
) -> Result<serde_json::Value, ErrorInput> {
    let summary = sdable_core::evidence::normalize_summary(&reference.summary)
        .map_err(sdable_core::evidence::EvidenceError::into_admission_input)?;
    let project = ProjectId::from(project_id);
    let change = sdable_core::authority::ChangeId::from(change_id);
    ensure_registered_project(state, &project)?;
    let runtime = load_change_runtime(state, &project, &change)?;
    let attempt = &runtime
        .attempt
        .as_ref()
        .ok_or_else(|| agents::tool_rejection("Capture requires a bound Attempt"))?
        .id;
    let command = submission_key(&project, &change, attempt, &reference.capture_id, &bindings)?;
    let snapshot = state.change.evidence_for_change(&project, &change)?;
    if let (Some(image), Some(facts)) = (
        snapshot.submission_receipt(&format!("{command}:image")),
        snapshot.submission_receipt(&format!("{command}:facts")),
    ) {
        return replay_pair(image, facts, &summary, &command);
    }
    load_bound_running_runtime(state, &project, &change)?;
    let record = state
        .runtime
        .snapshot(&project)?
        .capture(&project, attempt, &reference.capture_id)
        .filter(|record| record.change_id == change)
        .ok_or_else(|| {
            agents::tool_rejection("Capture is not registered in the current Attempt")
        })?;
    let basis = current_basis(state, &project, &change)?;
    let (capture, bytes) = read_for_admission(
        state,
        &project,
        &record.attempt_id,
        &reference.capture_id,
        &basis,
    )?;
    use base64::Engine;
    let image_reference = state.change.retain_image(
        &project,
        &format!(
            "data:image/png;base64,{}",
            base64::engine::general_purpose::STANDARD.encode(&bytes)
        ),
    )?;
    let source = registered_project_source(state, &project)?;
    let workspace = state
        .git
        .execute_sync(|git| verified_change_workspace(git, &source, &runtime.change))?
        .path;
    let material_fingerprint = state.git.execute_sync(|git| {
        git.material_fingerprint(&workspace)
            .map_err(ErrorInput::source)
    })?;
    let (image, facts) = state.change.authority.write_owned(&project, |authority| {
        authority.submit_capture_evidence(
            &project,
            &change,
            attempt,
            observer,
            &capture,
            &image_reference,
            &summary,
            bindings,
            &basis,
            &command,
            |_| {
                let current =
                    attempt_verification_basis(state, &project, attempt, material_fingerprint)?;
                crate::git::GitMaterialError::check_material_basis(
                    &basis,
                    &current,
                    "Verification basis changed before Evidence admission",
                )
                .map_err(ErrorInput::source)?;
                Ok(current)
            },
        )
    })?;
    let result = pair_receipt(image, facts);
    emit_change_projection_invalidation(state, &project);
    state.publish_change_summaries(&project, std::slice::from_ref(&change));
    Ok(result)
}

fn submission_key(
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
    attempt: &sdable_core::authority::AttemptId,
    capture: &str,
    bindings: &[sdable_core::evidence::EvidenceBindingInput],
) -> Result<String, ErrorInput> {
    let payload = serde_json::to_vec(&(project, change, attempt, capture, bindings))
        .map_err(ErrorInput::from)?;
    Ok(format!("capture-submission:{:x}", Sha256::digest(payload)))
}

#[allow(clippy::too_many_arguments)]
#[cfg(test)]
fn submit_pair(
    store: &mut sdable_core::evidence::EvidenceStore,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
    attempt: &sdable_core::authority::AttemptId,
    observer: Option<sdable_core::session::SessionId>,
    capture: &sdable_core::runtime::PreviewCapture,
    image_reference: &str,
    summary: &str,
    bindings: Vec<sdable_core::evidence::EvidenceBindingInput>,
    basis: &str,
    command: &str,
) -> Result<serde_json::Value, ErrorInput> {
    let (image, facts) =
        sdable_core::authority_storage::AuthorityRepository::capture_pair_for_test(
            store,
            project,
            change,
            attempt,
            observer,
            capture,
            image_reference,
            summary,
            bindings,
            basis,
            command,
        )?;
    Ok(pair_receipt(image, facts))
}

fn replay_pair(
    image: sdable_core::evidence::EvidenceSubmissionResult,
    facts: sdable_core::evidence::EvidenceSubmissionResult,
    summary: &str,
    command: &str,
) -> Result<serde_json::Value, ErrorInput> {
    if image.evidence.summary.as_deref() != Some(summary)
        || facts.evidence.summary.as_deref() != Some(summary)
    {
        return Err(
            sdable_core::evidence::EvidenceError::CommandPayloadMismatch(command.into())
                .into_admission_input(),
        );
    }
    Ok(pair_receipt(image, facts))
}

fn pair_receipt(
    image: sdable_core::evidence::EvidenceSubmissionResult,
    facts: sdable_core::evidence::EvidenceSubmissionResult,
) -> serde_json::Value {
    let mut receipt = serde_json::json!({"image": image, "facts": facts});
    receipt["image"]["evidence"]
        .as_object_mut()
        .expect("Evidence record")
        .remove("content");
    receipt
}

#[cfg(test)]
mod tests;
