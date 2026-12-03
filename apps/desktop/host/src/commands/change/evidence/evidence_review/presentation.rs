use super::*;
use sdable_core::authority::{ChangeId, RequirementRecord};
use sdable_core::evidence::{
    EvidenceBinding, EvidenceRecord, EvidenceStore, review::ReviewResultStatus,
};
use sdable_core::session::SessionId;

#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewApplicability {
    state: &'static str,
    reason: Option<String>,
}

#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewSummary {
    project_id: ProjectId,
    change_id: ChangeId,
    review_session_id: SessionId,
    execution_id: sdable_core::action::ActionExecutionId,
    created_at_ms: Option<u64>,
    status: &'static str,
    codebase: Option<sdable_core::evidence::review::CodebaseVerdict>,
    applicability: ReviewApplicability,
    requirement_keys: Vec<String>,
    approved_count: usize,
    requirement_count: usize,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewPage {
    revision: u64,
    reviews: Vec<ReviewSummary>,
    next_cursor: Option<String>,
    code_review: Option<ReviewSummary>,
    review_in_progress: bool,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewDetail {
    #[serde(flatten)]
    summary: ReviewSummary,
    policy_digest: String,
    material_basis: String,
    requirements: Vec<RequirementRecord>,
    evidence: Vec<EvidenceRecord>,
    bindings: Vec<EvidenceBinding>,
    verdicts: Option<Vec<sdable_core::evidence::review::RequirementVerdict>>,
    historical_binding_verdicts: Option<Vec<sdable_core::evidence::review::BindingVerdict>>,
    preview_context: Option<sdable_core::evidence::review::ReviewPreviewContext>,
    failure: Option<String>,
    failure_diagnostic: Option<serde_json::Value>,
    continuation: ReviewContinuation,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct ReviewContinuation {
    can_continue: bool,
    reason: Option<String>,
    diagnostic: Option<serde_json::Value>,
    active: bool,
    stop_requested: bool,
    recovery_available: bool,
}

fn continuation_blocker(
    review: &EvidenceReview,
    active: bool,
    stop_requested: bool,
) -> Option<ErrorInput> {
    if review.result.is_some() {
        Some(ErrorInput::message("该复核已有完整正式结论"))
    } else if active {
        Some(ErrorInput::message(if stop_requested {
            "正在停止该复核，等待实际结束"
        } else {
            "该复核仍在运行或收束"
        }))
    } else {
        None
    }
}

fn current_material(
    state: &RegistryState,
    change: &ChangeRecord,
) -> Result<ReviewInput, ErrorInput> {
    let basis = super::super::capture_evidence::basis_for_change(state, change)?;
    state
        .change
        .current_review_input(&change.project_id, &change.id, &basis)
}

fn current_for_review(
    current: &Result<ReviewInput, ErrorInput>,
    review: &EvidenceReview,
    change: &ChangeRecord,
    actions: &sdable_core::action::ActionStore,
) -> Option<ReviewInput> {
    let mut input = current.as_ref().ok()?.clone();
    if change.stage == sdable_core::authority::Stage::Running {
        if let Some(request) = review
            .ready_request_id
            .as_deref()
            .and_then(|id| actions.submission_by_id(id))
        {
            let same_owner = request.execution_id == review.execution_id
                && actions
                    .execution(&request.execution_id)
                    .is_some_and(|execution| {
                        execution.kind == sdable_core::action::ActionKey::ImplementChange
                            && execution.project_id == review.input.project_id
                            && execution.change_id.as_ref() == Some(&review.input.change_id)
                            && execution.attempt_id.as_ref() == Some(&review.input.attempt_id)
                    });
            let working =
                request.status == sdable_core::action::ready_request::ReadyRequestStatus::Working;
            let failed =
                request.status == sdable_core::action::ready_request::ReadyRequestStatus::Failed;
            let continued = request.status
                == sdable_core::action::ready_request::ReadyRequestStatus::Completed
                && request
                    .result
                    .as_ref()
                    .and_then(|result| result.get("status"))
                    .and_then(serde_json::Value::as_str)
                    == Some("continue");
            if same_owner && (working || failed || continued) {
                input.commit_message = request.commit_message.clone();
            }
        }
    }
    Some(input)
}

fn applicability(
    store: &EvidenceStore,
    review: &EvidenceReview,
    change: &ChangeRecord,
    current: &Result<ReviewInput, ErrorInput>,
) -> ReviewApplicability {
    if change.attempt_id.as_ref() != Some(&review.input.attempt_id) {
        return ReviewApplicability {
            state: "historical",
            reason: Some("Review belongs to an earlier Attempt".into()),
        };
    }
    match current {
        Ok(input)
            if if review.result.is_some() {
                store.review_is_applicable(review, input)
            } else {
                store.review_input_is_current(review, input)
            } =>
        {
            ReviewApplicability {
                state: "current",
                reason: None,
            }
        }
        Ok(_) => ReviewApplicability {
            state: "historical",
            reason: Some(
                "Current requirements, selected evidence, material or Human review differs".into(),
            ),
        },
        Err(error) => ReviewApplicability {
            state: "unknown",
            reason: Some(error.as_error().to_string()),
        },
    }
}

pub(crate) fn review_status(result: ReviewResultStatus, active_turn: bool) -> &'static str {
    match result {
        ReviewResultStatus::Approved => "approved",
        ReviewResultStatus::ChangesRequested => "changesRequested",
        ReviewResultStatus::Failed => "failed",
        ReviewResultStatus::Historical => "incomplete",
        ReviewResultStatus::Pending if active_turn => "working",
        ReviewResultStatus::Pending => "incomplete",
    }
}

fn summary(
    store: &EvidenceStore,
    review: &EvidenceReview,
    change: &ChangeRecord,
    current: &Result<ReviewInput, ErrorInput>,
    turns: &[sdable_core::session::AgentTurn],
) -> ReviewSummary {
    let result = review.result.as_ref();
    let status = review_status(
        review.result_status(),
        turns.iter().any(|turn| !turn.status.is_terminal()),
    );
    ReviewSummary {
        project_id: review.input.project_id.clone(),
        change_id: review.input.change_id.clone(),
        review_session_id: review.session_id.clone(),
        execution_id: review.execution_id.clone(),
        created_at_ms: turns.iter().map(|turn| turn.started_at_ms).min(),
        status,
        codebase: result.map(|result| result.codebase.clone()),
        applicability: applicability(store, review, change, current),
        requirement_keys: review
            .input
            .requirements
            .iter()
            .map(|r| r.id.as_str().to_string())
            .collect(),
        approved_count: result
            .map(|result| {
                result
                    .verdicts
                    .iter()
                    .filter(|verdict| verdict.approved)
                    .count()
            })
            .unwrap_or(0),
        requirement_count: review.input.requirements.len(),
    }
}

fn review_turns_in(
    repository: &sdable_core::authority_storage::AuthorityRepository,
    project: &ProjectId,
    session: &SessionId,
    cleanup: Option<&sdable_core::authority::cleanup::CleanupProgress>,
) -> Result<Vec<sdable_core::session::AgentTurn>, ErrorInput> {
    if cleanup.is_some_and(|progress| {
        progress
            .completed
            .contains(&sdable_core::authority::cleanup::CleanupStep::Sessions)
    }) {
        return Ok(Vec::new());
    }
    let sessions = crate::agent_runtime::SessionController::read_in(
        repository,
        project,
        &sdable_core::session::SessionReadScope::Session(session.clone()),
    )?;
    if sessions.session(session).is_none() {
        return Err(ErrorInput::message(format!(
            "Session is unavailable: {}",
            session.as_str()
        )));
    }
    Ok(sessions.turns_for_session(session))
}

fn page(
    mut reviews: Vec<ReviewSummary>,
    cursor: Option<&str>,
    revision: u64,
    current_result: Option<&SessionId>,
) -> Result<ReviewPage, ErrorInput> {
    reviews.sort_by(|left, right| {
        (right.created_at_ms, &right.review_session_id)
            .cmp(&(left.created_at_ms, &left.review_session_id))
    });
    let active = reviews
        .iter()
        .find(|review| review.applicability.state == "current" && review.status == "working");
    let code_review = current_result
        .and_then(|id| {
            reviews
                .iter()
                .find(|review| &review.review_session_id == id)
        })
        .or(active)
        .or_else(|| {
            reviews
                .iter()
                .find(|review| review.applicability.state == "current")
        })
        .or_else(|| reviews.first())
        .cloned();
    let review_in_progress = active.is_some();
    let after = match cursor {
        None => 0,
        Some(cursor) => reviews
            .iter()
            .position(|review| review.review_session_id.as_str() == cursor)
            .map(|index| index + 1)
            .ok_or("Review page cursor is unavailable in this Change")?,
    };
    let more = reviews.len() > after + 20;
    let reviews = reviews.into_iter().skip(after).take(20).collect::<Vec<_>>();
    let next_cursor = more.then(|| {
        reviews
            .last()
            .expect("nonempty page")
            .review_session_id
            .as_str()
            .to_string()
    });
    Ok(ReviewPage {
        revision,
        reviews,
        next_cursor,
        code_review,
        review_in_progress,
    })
}

#[tauri::command(async, root = "crate")]
pub async fn list_evidence_reviews(
    state: State<'_, RegistryState>,
    project_id: String,
    change_id: String,
    cursor: Option<String>,
) -> Result<ReviewPage, crate::response::CommandError> {
    let worker_app = state.app_handle.clone();
    crate::command_error_scope!("list_evidence_reviews", async {
        crate::control_plane::blocking::run("list_evidence_reviews", move || {
            let state = worker_app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            let change_id = ChangeId::from(change_id);
            ensure_registered_project(&state, &project)?;
            let revision = state
                .projection_invalidation_revision
                .load(std::sync::atomic::Ordering::SeqCst);
            let (change, actions, evidence, candidates, records) =
                state.change.authority.read_owned(&project, |repository| {
                    repository.with_read_snapshot(|repo| {
                        let authority = repo.authority_for_change(&project, &change_id)?;
                        let change = review_change(&authority, &project, &change_id)?;
                        let actions = repo.actions_for_change(&project, &change_id)?;
                        let evidence = repo.evidence_for_change(&project, &change_id)?;
                        let candidates = repo.candidates_for_change(&project, &change_id)?;
                        let records = evidence
                            .reviews_for_change(&project, &change_id)
                            .into_iter()
                            .map(|review| {
                                let turns = review_turns_in(
                                    repo,
                                    &project,
                                    &review.session_id,
                                    authority.pending_cleanup(&change_id),
                                )?;
                                Ok((review, turns))
                            })
                            .collect::<Result<Vec<_>, ErrorInput>>()?;
                        Ok((change, actions, evidence, candidates, records))
                    })
                })?;
            let current = if records.is_empty() {
                Err("No Review input to compare".into())
            } else {
                current_material(&state, &change)
            };
            let mut reviews = Vec::new();
            for (review, turns) in records {
                let review_current =
                    current_for_review(&current, &review, &change, &actions).map(Ok);
                reviews.push(summary(
                    &evidence,
                    &review,
                    &change,
                    review_current.as_ref().unwrap_or(&current),
                    &turns,
                ));
            }
            let selection =
                sdable_core::work_storage::ReviewSelection::new(&actions, &evidence, &candidates);
            let current_result = current
                .as_ref()
                .ok()
                .map(|input| selection.completed_review_for_input(&change, input))
                .transpose()?
                .flatten()
                .map(|review| &review.session_id);
            page(reviews, cursor.as_deref(), revision, current_result)
        })
        .await
    })
}

#[tauri::command(async, root = "crate")]
pub async fn get_evidence_review(
    state: State<'_, RegistryState>,
    project_id: String,
    change_id: String,
    review_session_id: String,
) -> Result<ReviewDetail, crate::response::CommandError> {
    let worker_app = state.app_handle.clone();
    crate::command_error_scope!("get_evidence_review", async {
        crate::control_plane::blocking::run("get_evidence_review", move || {
            let state = worker_app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            let change_id = ChangeId::from(change_id);
            let review_id = SessionId::from(review_session_id);
            ensure_registered_project(&state, &project)?;
            let (authority, work) = state.change.authority.read_owned(&project, |repository| {
                repository.with_read_snapshot(|repo| {
                    Ok((
                        repo.authority_for_change(&project, &change_id)?,
                        repo.review_facts(&project, &change_id)?,
                    ))
                })
            })?;
            let change = review_change(&authority, &project, &change_id)?;
            let evidence = &work.evidence;
            let review = evidence
                .review_for_session(&review_id)
                .filter(|review| {
                    review.input.project_id == project && review.input.change_id == change_id
                })
                .ok_or("Review is unavailable in this Change")?;
            let basis = super::super::capture_evidence::basis_for_change(&state, &change);
            let current = basis.as_ref().map_err(Clone::clone).and_then(|basis| {
                state
                    .change
                    .current_review_input(&project, &change_id, basis)
            });
            let (sessions, live_turn) = state.sessions.inspect_project_session_turn(
                &project,
                &review_id,
                |sessions, live| Ok((sessions.clone(), live.cloned())),
            )?;
            let reviewer = sessions
                .session(&review_id)
                .ok_or("Reviewer Session is unavailable")?;
            let active_turn = sessions.active_turn_for_session(&review_id);
            let active = active_turn.is_some() || live_turn.is_some();
            let stop_requested = active_turn.as_ref().is_some_and(|turn| {
                turn.status == sdable_core::session::AgentTurnStatus::Cancelling
            });
            let eligibility = match (&basis, continuation_blocker(review, active, stop_requested)) {
                (_, Some(blocker)) => Err(blocker),
                (Err(error), None) => Err(error.clone()),
                (Ok(basis), None) => {
                    sdable_core::authority_storage::AuthorityRepository::review_continuation_input(
                        &reviewer, &sessions, &authority, &work, basis,
                    )
                    .map(|_| ())
                    .and_then(|_| {
                        super::super::workspace_resolution::session_execution_workspace(
                            &state, &reviewer,
                        )
                    })
                    .and_then(|workspace| {
                        super::super::agent_provider_route::provider_route(&sessions, &review_id)
                            .and_then(|route| route.dispatch_session_id(&workspace))
                            .map(|_| ())
                    })
                    .and_then(|_| {
                        super::super::agent_connection::require_agent_session_warmable(
                            &state, &reviewer,
                        )
                    })
                    .and_then(|_| {
                        let metadata = state
                            .agent_metadata
                            .lock()
                            .map_err(|_| "Agent metadata cache lock poisoned")?;
                        let entry = metadata.usable_entry(&reviewer.adapter)?;
                        let selection = agents::intents::IntentSelection {
                            agent: reviewer.adapter.clone(),
                            model: reviewer
                                .model
                                .clone()
                                .ok_or("Reviewer has no bound model")?,
                            reasoning_effort: reviewer.reasoning_effort.clone(),
                            service_tier: reviewer.service_tier.clone(),
                            managed_execution_permission: None,
                            runtime_fingerprint: entry.runtime_fingerprint.clone(),
                        };
                        agents::intents::validate_selection(&selection, &metadata).map(|_| ())
                    })
                }
            };
            let recovery_available = !active
                && review.result.is_none()
                && review.verdicts.is_none()
                && basis.as_ref().is_ok_and(|basis| {
                    sdable_core::authority_storage::AuthorityRepository::review_recovery_input(
                        &reviewer, &sessions, &authority, &work, basis,
                    )
                    .is_ok()
                });
            let continuation_failure = eligibility.as_ref().err();
            let continuation = ReviewContinuation {
                can_continue: eligibility.is_ok(),
                reason: continuation_failure.map(|error| error.as_error().to_string()),
                diagnostic: continuation_failure.map(|error| {
                    crate::response::diagnostic("get_evidence_review", (*error).clone())
                }),
                active,
                stop_requested,
                recovery_available,
            };
            let review_current =
                current_for_review(&current, review, &change, &work.actions).map(Ok);
            let summary = summary(
                &evidence,
                review,
                &change,
                review_current.as_ref().unwrap_or(&current),
                &sessions.turns_for_session(&review_id),
            );
            let mut evidence = review.input.evidence.clone();
            for record in &mut evidence {
                if record.kind == sdable_core::evidence::EvidenceKind::Image {
                    record.content = sdable_core::evidence::resources::read_from(
                        &state.change.image_resources(&project)?,
                        &record.content,
                    )?;
                }
            }
            Ok(ReviewDetail {
                summary,
                policy_digest: review.policy_digest.clone(),
                material_basis: review.input.material_basis.clone(),
                requirements: review.input.requirements.clone(),
                evidence,
                bindings: review.input.bindings.clone(),
                verdicts: review.result.as_ref().map(|result| result.verdicts.clone()),
                historical_binding_verdicts: review.verdicts.clone(),
                preview_context: review.input.preview_context.clone(),
                failure: review.failure.clone(),
                failure_diagnostic: review.failure_diagnostic.clone(),
                continuation,
            })
        })
        .await
    })
}

#[cfg(test)]
mod tests;
