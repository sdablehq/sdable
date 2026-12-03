use super::*;

pub(in crate::commands) fn verify_current_input(
    controller: &ChangeController,
    change: &sdable_core::authority::ChangeRecord,
    progress: &sdable_core::acceptance::AcceptProgress,
    material_basis: &str,
) -> Result<(), ErrorInput> {
    use sdable_core::evidence::review::semantic_input_digest;
    let presented = progress
        .presented_basis
        .as_ref()
        .ok_or("Accept presented basis is missing")?;
    let attempt = change
        .attempt_id
        .as_ref()
        .ok_or("Accept Attempt is missing")?;
    let definition = change
        .frozen_definition
        .as_ref()
        .ok_or("Accept Definition is missing")?;
    let (authority, evidence, candidates) = super::super::acceptance_execution::read_authority(
        controller,
        &change.project_id,
        |repository| {
            repository.with_read_snapshot(|repo| {
                Ok((
                    repo.authority_for_change(&change.project_id, &change.id)?,
                    repo.evidence_for_change(&change.project_id, &change.id)?,
                    repo.candidates_for_change(&change.project_id, &change.id)?,
                ))
            })
        },
    )?;
    let candidate = candidates
        .candidate(&presented.candidate_id)
        .ok_or("Original Accept Candidate is missing")?;
    if candidate.project_id != change.project_id
        || candidate.change_id != change.id
        || &candidate.attempt_id != attempt
        || candidate.candidate_basis != presented.candidate_basis
        || change.candidate_basis.as_deref() != Some(presented.candidate_basis.as_str())
        || candidate.review_basis.as_ref() != Some(&presented.review_basis)
    {
        return Err("Original Accept Candidate identity changed".into());
    }
    let review = evidence
        .review_for_session(&presented.review_basis.review_session_id)
        .ok_or("Original Accept Review is missing")?;
    if semantic_input_digest(&review.input) != presented.review_basis.semantic_input_digest
        || review.policy_digest != presented.review_basis.policy_digest
        || review.result.as_ref() != Some(&presented.review_basis.result)
    {
        return Err("Original Accept Review facts changed".into());
    }
    crate::git::GitMaterialError::check_material_basis(
        &review.input.material_basis, material_basis,
        "The workspace material differs from the original acceptance review",
    ).map_err(ErrorInput::source)?;
    let mut current = evidence.review_input(
        &change.project_id,
        &change.id,
        attempt,
        material_basis,
        change.requirements.clone(),
        definition.revision,
    );
    current.human_review = authority.latest_rework_review(&change.id).cloned();
    current.commit_message = review.input.commit_message.clone();
    if semantic_input_digest(&current) != presented.review_basis.semantic_input_digest {
        return Err("Accept review input changed; do not resume this effect plan".into());
    }
    Ok(())
}
