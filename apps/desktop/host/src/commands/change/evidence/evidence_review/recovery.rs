use super::*;
use sdable_core::authority_storage::AuthorityRepository;

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewRecovery {
    status: &'static str,
}

#[tauri::command(async, root = "crate")]
pub async fn recover_evidence_review(
    state: State<'_, RegistryState>,
    project_id: String,
    change_id: String,
    review_session_id: String,
) -> Result<ReviewRecovery, crate::response::CommandError> {
    let worker_app = state.app_handle.clone();
    crate::command_error_scope!("recover_evidence_review", async {
        crate::control_plane::blocking::run("recover_evidence_review", move || {
            let state = worker_app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            let change_id = sdable_core::authority::ChangeId::from(change_id);
            let review_id = sdable_core::session::SessionId::from(review_session_id);
            ensure_registered_project(&state, &project)?;
            let change = state.change.authority.read_owned(&project, |repository| {
                let authority = repository.authority_for_change(&project, &change_id)?;
                let evidence = repository.evidence_for_change(&project, &change_id)?;
                let review = evidence
                    .review_for_session(&review_id)
                    .filter(|review| {
                        review.input.project_id == project && review.input.change_id == change_id
                    })
                    .ok_or("Review is unavailable in this Change")?;
                if review.result.is_some() {
                    return Ok(None);
                }
                review_change(&authority, &project, &change_id).map(Some)
            })?;
            let Some(change) = change else {
                return Ok(ReviewRecovery {
                    status: "resultSaved",
                });
            };
            let basis = super::super::capture_evidence::basis_for_change(&state, &change)?;
            state.sessions.settle_unknown_reviewer_execution(
                &project,
                &review_id,
                |sessions, reviewer| {
                    let (authority, work) =
                        state.change.authority.read_owned(&project, |repository| {
                            repository.with_read_snapshot(|repo| {
                                Ok((
                                    repo.authority_for_change(&project, &change_id)?,
                                    repo.review_facts(&project, &change_id)?,
                                ))
                            })
                        })?;
                    AuthorityRepository::review_recovery_input(
                        reviewer, sessions, &authority, &work, &basis,
                    )
                    .map(|_| ())
                },
            )?;
            let evidence = state.change.evidence_for_change(&project, &change_id)?;
            if evidence
                .review_for_session(&review_id)
                .is_some_and(|review| review.result.is_some())
            {
                return Ok(ReviewRecovery {
                    status: "resultSaved",
                });
            }
            emit_change_resource_projection_invalidation(&state, &project, &change_id);
            Ok(ReviewRecovery { status: "settled" })
        })
        .await
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn recovery_command_error_scope_is_declared() {
        let error = sdable_core::error::ErrorScope::named("recover_evidence_review")
            .message("original execution still active");
        assert_eq!(error.code.domain(), 7);
        assert!(error.technical_detail.contains("original execution"));
    }
}
