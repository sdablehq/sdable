use super::*;
use sdable_core::error::ErrorInput;
use sdable_core::evidence::{EvidenceInput, EvidenceKind};
use sha2::{Digest, Sha256};

#[derive(Deserialize)]
#[serde(untagged)]
pub(super) enum SubmissionInput {
    Capture(CaptureReference),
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
        captured_basis, basis, "Capture was collected on a different verification basis",
    ).map_err(ErrorInput::source)?;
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
    let SubmissionInput::Capture(reference) = input else {
        let SubmissionInput::Inline(input) = input else {
            unreachable!()
        };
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
    };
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
                let current = attempt_verification_basis(state, &project, attempt, material_fingerprint)?;
                crate::git::GitMaterialError::check_material_basis(
                    &basis,
                    &current,
                    "Verification basis changed before Evidence admission",
                ).map_err(ErrorInput::source)?;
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
