use super::*;
use sdable_core::error::{ErrorInput, ErrorScope, ScopedError};
use sdable_core::evidence::review::{CodebaseVerdict, EvidenceReview, ReviewInput};

pub(crate) mod presentation;
pub(crate) mod recovery;

pub(super) fn review_materials(
    input: &ReviewInput,
    directory: &std::path::Path,
) -> Result<(serde_json::Value, Vec<String>), ErrorInput> {
    let mut text = serde_json::to_value(input).map_err(ErrorInput::from)?;
    if let Some(fields) = text.as_object_mut() {
        fields.remove("frozenDefinitionRevision");
    }
    let mut images = Vec::new();
    let records = text["evidence"]
        .as_array_mut()
        .ok_or("Invalid Evidence projection")?;
    records.retain(|record| {
        input
            .bindings
            .iter()
            .any(|binding| record["id"].as_str() == Some(binding.evidence_id.as_str()))
    });
    for record in records {
        if record["kind"] == "image" {
            if let Some(reference) = record["content"].as_str() {
                images.push(sdable_core::evidence::resources::read_from(
                    directory, reference,
                )?);
                let ordinal = images.len();
                record["content"] =
                    serde_json::json!(format!("Original image attachment {ordinal}"));
                record["imageAttachmentOrdinal"] = serde_json::json!(ordinal);
            }
        }
    }
    Ok((text, images))
}

pub(super) use sdable_core::evidence::review::ReviewReceipt;

pub(super) struct ReviewOutcome {
    pub codebase: CodebaseVerdict,
    pub review: ReviewReceipt,
}

pub(super) enum ReviewGate {
    Review(ReviewOutcome),
    Paused,
    Waiting,
    Unavailable,
}

impl ReviewOutcome {
    fn completed(review: &EvidenceReview) -> Self {
        let result = review
            .result
            .as_ref()
            .expect("completed review has a result");
        Self {
            codebase: result.codebase.clone(),
            review: review.into(),
        }
    }
}

fn review_change(
    authority: &sdable_core::authority::AuthorityStore,
    project: &ProjectId,
    id: &sdable_core::authority::ChangeId,
) -> Result<ChangeRecord, ErrorInput> {
    authority
        .changes()
        .find(|change| &change.id == id && &change.project_id == project)
        .cloned()
        .ok_or_else(|| sdable_core::authority::AuthorityError::ChangeNotFound(id.clone()).into())
}

fn workflow_paused(state: &RegistryState, change: &ChangeRecord) -> Result<bool, ErrorInput> {
    state
        .change
        .authority
        .read_owned(&change.project_id, |repository| {
            Ok(repository
                .read_workflow_control(&change.project_id, &change.id)?
                .is_some_and(|control| !control.playing))
        })
}

fn current_input(
    state: &RegistryState,
    change: &ChangeRecord,
    attempt: &sdable_core::authority::AttemptId,
    basis: &str,
) -> Result<ReviewInput, ErrorInput> {
    let input = state
        .change
        .request_review_input(&change.project_id, &change.id, basis)?;
    if &input.attempt_id != attempt {
        return Err(ErrorScope::named("evidenceReviewStale")
            .rejection("Review Attempt changed before input was bound")
            .into());
    }
    Ok(input)
}

fn record_failure(
    state: &RegistryState,
    change: &ChangeRecord,
    session: &sdable_core::session::SessionId,
    turn: &sdable_core::session::TurnId,
    mut primary: ScopedError,
) -> ErrorInput {
    let outcome = state
        .sessions
        .with_change_owned(&change.project_id, &change.id, |sessions| {
            if !sessions.turns_for_session(session).is_empty()
                && !sdable_core::authority_storage::AuthorityRepository::review_turn_is_current(
                    sessions, session, turn,
                )
            {
                return Ok(false);
            }
            state
                .change
                .authority
                .write_owned(&change.project_id, |repository| {
                    if sessions.turn(turn).is_some() {
                        repository.fail_evidence_review_for_turn(
                            &change.project_id,
                            &change.id,
                            session,
                            turn,
                            sessions,
                            &primary,
                        )
                    } else {
                        repository.fail_evidence_review_before_first_turn(
                            &change.project_id,
                            &change.id,
                            session,
                            sessions,
                            &primary,
                        )
                    }
                })?;
            Ok(true)
        });
    match outcome {
        Ok(false) => return primary.into(),
        Ok(true) => {}
        Err(handling) => {
            primary.handling_failed(ErrorScope::named("errorHandlingFailed").capture(handling));
        }
    }
    emit_change_resource_projection_invalidation(state, &change.project_id, &change.id);
    state.publish_change_summaries(&change.project_id, std::slice::from_ref(&change.id));
    primary.into()
}

pub(super) fn settle_turn_failure(
    state: &RegistryState,
    session: &sdable_core::session::AgentSession,
    turn: &sdable_core::session::TurnId,
    failure: ErrorInput,
    rejection: Option<ErrorInput>,
) -> Result<(), ErrorInput> {
    let change = state.sessions.with_session_owned(&session.id, |sessions| {
    if !sdable_core::authority_storage::AuthorityRepository::review_turn_is_current(
        sessions,
        &session.id,
        turn,
    ) {
        return Ok(None);
    }
    let change_id = session.change_id().ok_or("Reviewer has no Change")?;
    state
        .change
        .authority
        .write_owned(&session.project_id, |repository| {
            let authority = repository.authority_for_change(&session.project_id, change_id)?;
            let work = repository.review_facts(&session.project_id, change_id)?;
            let change = review_change(&authority, &session.project_id, change_id)?;
            if work
                .evidence
                .review_for_session(&session.id)
                .is_some_and(|review| review.result.is_some() || review.verdicts.is_some())
            {
                return Ok(None);
            }
            let rejected = failure.is_rejection();
            let mut diagnostic = ErrorScope::named("evidenceReviewResultMissing").capture(failure);
            diagnostic.context["turnId"] = serde_json::json!(turn.as_str());
            diagnostic.context["ordinaryRejection"] = serde_json::json!(rejected);
            if let Some(rejection) = rejection {
                let rejection =
                    ErrorScope::named("evidenceReviewResultMissing").capture(rejection);
                diagnostic.context["lastSubmissionRejection"] = serde_json::json!({
                    "code": rejection.code, "data": rejection.diagnostic_data(), "message": rejection.technical_detail,
                });
            }
            repository.fail_evidence_review_for_turn(
                &change.project_id,
                &change.id,
                &session.id,
                turn,
                &sessions,
                &diagnostic,
            )?;
            Ok(Some(change))
        })
    })?;
    let Some(change) = change else {
        return Ok(());
    };
    emit_change_resource_projection_invalidation(state, &change.project_id, &change.id);
    state.publish_change_summaries(&change.project_id, std::slice::from_ref(&change.id));
    Ok(())
}

pub(super) fn settle_result(
    store: &sdable_core::evidence::EvidenceStore,
    session: &sdable_core::session::SessionId,
    current: &ReviewInput,
    transport: Result<(), ErrorInput>,
) -> Result<ReviewOutcome, ErrorInput> {
    let review = store.review_for_session(session).ok_or_else(|| {
        ErrorScope::named("evidenceReviewSession").message("Review record is unavailable")
    })?;
    if review.result.is_some() {
        if !store.review_is_applicable(review, current) {
            return Err(ErrorScope::named("evidenceReviewStale")
                .rejection("The saved review no longer applies to the current semantic input")
                .into());
        }
        return Ok(ReviewOutcome::completed(review));
    }
    transport?;
    if let Some(diagnostic) = &review.failure_diagnostic
        && let (Some(code), Some(data), Some(message)) = (
            diagnostic.get("code").and_then(serde_json::Value::as_u64),
            diagnostic.get("data"),
            diagnostic
                .get("message")
                .and_then(serde_json::Value::as_str),
        )
        && (10_001..=99_999).contains(&code)
        && let Ok(code) = u32::try_from(code)
    {
        let original: ErrorInput = ScopedError::from_diagnostics(
            sdable_core::action::ErrorCode::new(code),
            data.clone(),
            message,
        )
        .into();
        return if data
            .pointer("/context/ordinaryRejection")
            .and_then(serde_json::Value::as_bool)
            == Some(true)
        {
            Err(ErrorInput::source(
                sdable_core::error::OperationRejection::from_input(original),
            ))
        } else {
            Err(original)
        };
    }
    Err(ErrorScope::named("evidenceReviewResultMissing")
        .rejection("Reviewer ended without submitting a formal result through sdable_submit_evidence_review; chat text is not a review result").into())
}

pub(super) fn settle_current_review_for_turn(
    authority: &sdable_core::authority::AuthorityStore,
    work: &sdable_core::authority::ReviewFacts,
    sessions: &sdable_core::session::SessionStore,
    session: &sdable_core::session::AgentSession,
    turn: &sdable_core::session::TurnId,
    original: &ChangeRecord,
    basis: &str,
    transport: Result<(), ErrorInput>,
) -> Result<ReviewOutcome, ErrorInput> {
    let current_change = review_change(authority, &original.project_id, &original.id)?;
    current_change.check_reviewed_definition(original.revision)?;
    let current = sdable_core::authority_storage::AuthorityRepository::review_input_for_settlement(
        session, turn, sessions, authority, work, basis,
    )?;
    settle_result(&work.evidence, &session.id, &current, transport)
}

fn completed_before_ready(
    actions: &sdable_core::action::ActionStore,
    evidence: &sdable_core::evidence::EvidenceStore,
    candidates: &sdable_core::candidate::CandidateStore,
    change: &ChangeRecord,
    input: &ReviewInput,
) -> Result<Option<ReviewOutcome>, ErrorInput> {
    Ok(
        sdable_core::work_storage::ReviewSelection::new(actions, evidence, candidates)
            .completed_review_for_input(change, input)?
            .map(ReviewOutcome::completed),
    )
}

#[allow(clippy::too_many_arguments)]
async fn bind_round_reviewer(
    app: &tauri::AppHandle,
    request: &sdable_core::action::ready_request::ReadyRequest,
    change: &ChangeRecord,
    reviewer: &sdable_core::session::SessionId,
) -> Result<(), ErrorInput> {
    let Some(round_id) = request.round_id.as_deref() else {
        return Ok(());
    };
    let bind_app = app.clone();
    let bind_project = change.project_id.clone();
    let bind_change = change.id.clone();
    let bind_round = round_id.to_owned();
    let reviewer = reviewer.clone();
    control_plane::blocking::run("WorkRound reviewer binding", move || {
        let state = bind_app.state::<RegistryState>();
        state
            .change
            .authority
            .write_owned(&bind_project, |repository| {
                repository.set_round_review_session(
                    &bind_project,
                    &bind_change,
                    &bind_round,
                    &reviewer,
                    control_plane::now_ms()?,
                )
            })?;
        super::work_round::publish_round_change(
            &state,
            &bind_project,
            &bind_change,
            std::slice::from_ref(&bind_round),
            Some(&reviewer),
        );
        Ok(())
    })
    .await
}

pub(super) async fn review_before_ready(
    app: &tauri::AppHandle,
    _execution: &sdable_core::action::ActionExecution,
    request: &sdable_core::action::ready_request::ReadyRequest,
    change: &ChangeRecord,
    attempt: &sdable_core::authority::AttemptId,
    basis: &str,
    git: sdable_core::evidence::review::ReviewGitObservation,
    locale: sdable_core::session_context::OutputLocale,
    allow_dispatch: bool,
) -> Result<ReviewGate, ErrorInput> {
    let worker_app = app.clone();
    let worker_change = change.clone();
    let worker_attempt = attempt.clone();
    let basis = basis.to_string();
    let request_message = request
        .commit_message
        .clone()
        .ok_or("Ready request has no commit message")?;
    let (input, completed) = control_plane::blocking::run("Review preparation", move || {
        let state = worker_app.state::<RegistryState>();
        let mut input = current_input(&state, &worker_change, &worker_attempt, &basis)?;
        input.commit_message = Some(request_message);
        let (authority, actions, evidence, candidates) =
            state
                .change
                .authority
                .read_owned(&worker_change.project_id, |repository| {
                    repository.with_read_snapshot(|repo| {
                        let project = &worker_change.project_id;
                        let change = &worker_change.id;
                        Ok((
                            repo.authority_for_change(project, change)?,
                            repo.actions_for_change(project, change)?,
                            repo.evidence_for_change(project, change)?,
                            repo.candidates_for_change(project, change)?,
                        ))
                    })
                })?;
        let change = review_change(&authority, &worker_change.project_id, &worker_change.id)?;
        if let Some(review) =
            completed_before_ready(&actions, &evidence, &candidates, &change, &input)?
        {
            return Ok((input, Some(review)));
        }
        input.preview_context = Some(control_plane::preview::environment::for_attempt(
            &state,
            &worker_change.project_id,
            &worker_change.id,
            Some(&worker_attempt),
        ));
        Ok((input, None))
    })
    .await?;
    if let Some(review) = completed {
        bind_round_reviewer(app, request, change, &review.review.review_session_id).await?;
        return Ok(ReviewGate::Review(review));
    }
    if workflow_paused(&app.state::<RegistryState>(), change)? {
        return Ok(ReviewGate::Paused);
    }
    if !allow_dispatch {
        return Ok(ReviewGate::Unavailable);
    }
    let review_command = format!("{}:evidence-review", request.request_id);
    let review_turn = sdable_core::session::TurnId::from(format!("{review_command}:turn"));
    let session = super::intent_agent_session::ensure_evidence_review_session(
        app.state(),
        super::intent_agent_session::EvidenceReviewAdmission {
            request: request.clone(),
            input: input.clone(),
            git,
        },
    )
    .await?
    .session;
    bind_round_reviewer(app, request, change, &session.id).await?;
    let state = app.state::<RegistryState>();
    if let Some(turn) = state.sessions.read_session(&session.id)?.turn(&review_turn) {
        if !turn.status.is_terminal() || state.sessions.has_active_turn(session.id.as_str()) {
            return Ok(ReviewGate::Paused);
        }
        let saved = state
            .change
            .evidence_for_change(&change.project_id, &change.id)?;
        if let Some(review) = saved.review_for_session(&session.id) {
            crate::git::GitMaterialError::check_material_basis(
                &review.input.material_basis,
                &input.material_basis,
                "Working material changed since the original Review was bound",
            )
            .map_err(ErrorInput::source)?;
        }
        return settle_result(&saved, &session.id, &input, Ok(())).map(ReviewGate::Review);
    }
    if workflow_paused(&state, change)? {
        return Ok(ReviewGate::Paused);
    }
    emit_change_resource_projection_invalidation(
        &app.state::<RegistryState>(),
        &change.project_id,
        &change.id,
    );
    let summary_app = app.clone();
    let summary_project = change.project_id.clone();
    let summary_change = change.id.clone();
    control_plane::blocking::run("Review summary publication", move || {
        summary_app
            .state::<RegistryState>()
            .publish_change_summaries(&summary_project, std::slice::from_ref(&summary_change));
        Ok(())
    })
    .await?;
    let outcome = async {
        let worker_app = app.clone();
        let worker_input = input.clone();
        let project = change.project_id.clone();
        let reviewer = session.clone();
        let (images, round_context) = control_plane::blocking::run("Review materials", move || {
            let state = worker_app.state::<RegistryState>();
            let images = review_materials(&worker_input, &state.change.image_resources(&project)?)?.1;
            let round = super::work_round::role_assignment(&state, &reviewer, &worker_input.change_id, true)?;
            Ok((images, round))
        }).await?;
        let transport = super::agent_turn_submission::send_agent_message_inner_with_actor(
            app.clone(), app.state(), session.id.as_str().into(),
            session.model.clone().unwrap_or_default(), session.reasoning_effort.clone(),
            session.service_tier.clone(), "If context.workRound.previousReview is present, start with its findings and the supplied material differences. Assess the current code and necessary related context alongside every frozen Requirement, including Requirements without selected Evidence. Compare the full commit message against the confirmed Definition, OpenSpec delta and complete diff, including its type, scope, body and breaking changes; report any mismatch in the existing codebase verdict. Follow the supplied review policy for when and how to submit the formal result through the bound tool. Review the code even when the Requirement list is empty.".into(),
            images, Vec::new(), locale, agents::AgentPermissionMode::RequestApproval,
            format!("{review_command}:turn"), None, None, None,
            sdable_core::session::SessionEventKind::SystemNotice,
            Some(crate::i18n::evidence_review_command_title(locale).into()),

            sdable_core::action::ActionActor::Human,
            Some(super::agent_turn_submission::AssignedTurn::Review(round_context)),
            None,
        ).await.map(|_| ()).map_err(ErrorInput::from);
        if let Err(error) = &transport {
            if super::work_round::admission::is_paused(error) {
                return Err(error.clone());
            }
        }
        let worker_app = app.clone();
        let change = change.clone();
        let session = session.clone();
        let review_turn = review_turn.clone();
        control_plane::blocking::run("Review settlement", move || {
        let state = worker_app.state::<RegistryState>();
        let saved = state
            .change
            .evidence_for_change(&change.project_id, &change.id);
        let saved = match saved {
            Ok(saved) => saved,
            Err(read_error) => {
                return Err(match transport {
                    Err(primary) => ErrorInput::combined(
                        "Review delivery and result reading failed",
                        vec![primary, read_error],
                    ),
                    Ok(()) => read_error,
                });
            }
        };
        let no_formal_result = saved
            .review_for_session(&session.id)
            .is_some_and(|review| review.result.is_none());
        if no_formal_result && transport.is_err() {
            return settle_result(&saved, &session.id, &input, transport);
        }
        let basis = match super::capture_evidence::basis_for_change(&state, &change) {
            Ok(basis) => basis,
            Err(error) => return Err(match transport {
                Err(primary) => ErrorInput::combined("Review delivery and material observation failed", vec![primary, error]),
                Ok(()) => error,
            }),
        };
        if transport.is_ok() {
            crate::git::GitMaterialError::check_material_basis(
                &input.material_basis, &basis, "Working material changed after the Review was bound",
            ).map_err(ErrorInput::source)?;
        }
        if no_formal_result {
            return settle_result(&saved, &session.id, &input, transport);
        }
        state.change.authority.read_owned(&change.project_id, |repository| {
            repository.with_read_snapshot(|repository| {
            let sessions = crate::agent_runtime::SessionController::read_in(repository, &session.project_id,
                &sdable_core::session::SessionReadScope::Session(session.id.clone()))?;
            let authority = repository.authority_for_change(&change.project_id, &change.id)?;
            let work = repository.review_facts(&change.project_id, &change.id)?;
            settle_current_review_for_turn(
                &authority, &work, &sessions, &session, &review_turn, &change,
                &basis, transport,
            )
            })
        })
        }).await
    }.await;
    let outcome = match outcome {
        Err(error) if missing_formal_result(&error) => {
            match super::work_round::after_reviewer_turn_missing(
                app,
                change.clone(),
                session.clone(),
            )
            .await?
            {
                super::work_round::ReviewerRecovery::Recovered(review) => {
                    Ok(ReviewOutcome::completed(&review))
                }
                super::work_round::ReviewerRecovery::Paused => return Ok(ReviewGate::Paused),
                super::work_round::ReviewerRecovery::Waiting => return Ok(ReviewGate::Waiting),
                super::work_round::ReviewerRecovery::Unavailable => Err(error),
            }
        }
        other => other,
    };
    match outcome {
        Ok(review) => Ok(ReviewGate::Review(review)),
        Err(error) if super::work_round::admission::is_paused(&error) => Ok(ReviewGate::Paused),
        Err(error) if crate::git::GitMaterialError::material_change(&error).is_some() => Err(error),
        Err(error) => {
            let app = app.clone();
            let change = change.clone();
            control_plane::blocking::run("Review failure persistence", move || {
                Err(record_failure(
                    &app.state::<RegistryState>(),
                    &change,
                    &session.id,
                    &review_turn,
                    ErrorScope::named("agentToolFailed").capture(error),
                ))
            })
            .await
        }
    }
}

#[cfg(test)]
mod presentation_tests;
#[cfg(test)]
mod result_tests;

pub(crate) async fn continue_reviewer(
    app: &tauri::AppHandle,
    change: &ChangeRecord,
    session: &sdable_core::session::AgentSession,
    locale: sdable_core::session_context::OutputLocale,
) -> Result<(), ErrorInput> {
    let read_app = app.clone();
    let read_change = change.clone();
    let read_session = session.clone();
    let current = control_plane::blocking::run("Reviewer continuation input", move || {
        let state = read_app.state::<RegistryState>();
        let review = state
            .change
            .authority
            .read_owned(&read_change.project_id, |repo| {
                repo.with_read_snapshot(|repo| {
                    let mut stages = repo.change_stages(
                        &read_change.project_id,
                        std::slice::from_ref(&read_change.id),
                    )?;
                    let stage = stages.remove(&read_change.id).ok_or_else(|| {
                        sdable_core::authority::AuthorityError::ChangeNotFound(
                            read_change.id.clone(),
                        )
                    })?;
                    if stage != sdable_core::authority::Stage::Running {
                        return Ok(None);
                    }
                    let review = repo
                        .review_for_session(
                            &read_change.project_id,
                            &read_change.id,
                            &read_session.id,
                        )?
                        .ok_or("Reviewer continuation has no persisted request")?;
                    Ok(Some(review))
                })
            })?;
        let Some(review) = review else {
            return Ok(None);
        };
        let basis = super::capture_evidence::basis_for_change(&state, &read_change)?;
        crate::git::GitMaterialError::check_material_basis(
            &review.input.material_basis,
            &basis,
            "Working material changed before the Reviewer could continue",
        )
        .map_err(ErrorInput::source)?;
        Ok(Some((review.input, basis)))
    })
    .await?;
    let Some((input, basis)) = current else {
        return Ok(());
    };
    let worker_app = app.clone();
    let project = change.project_id.clone();
    let images = control_plane::blocking::run("Reviewer continuation materials", move || {
        let state = worker_app.state::<RegistryState>();
        Ok(review_materials(&input, &state.change.image_resources(&project)?)?.1)
    })
    .await?;
    let turn_id = super::work_round::admission::reviewer_resume_turn(&change.id, &session.id);
    let transport = super::send_agent_message_inner(
        app.clone(),
        app.state(),
        session.id.as_str().into(),
        session.model.clone().unwrap_or_default(),
        session.reasoning_effort.clone(),
        session.service_tier.clone(),
        "Your previous Turn ended without submitting a formal result. Re-read the same bound review material and follow the supplied review policy to determine whether you can submit through the bound result tool. Chat text is not a result.".into(),
        images,
        Vec::new(),
        locale,
        agents::AgentPermissionMode::RequestApproval,
        turn_id.as_str().to_owned(),
        None,
        None,
        None,
        sdable_core::session::SessionEventKind::SystemNotice,
        Some(crate::i18n::evidence_review_command_title(locale).into()),
        None,
        None,
    )
    .await
    .map(|_| ())
    .map_err(ErrorInput::from);
    if transport
        .as_ref()
        .err()
        .is_some_and(super::work_round::admission::is_paused)
    {
        return transport;
    }
    let primary = transport
        .as_ref()
        .err()
        .map(|error| ErrorScope::named("agentToolFailed").capture(error.clone()));
    let settle_app = app.clone();
    let settle_change = change.clone();
    let settle_session = session.clone();
    let settle_turn = turn_id.clone();
    let settled = control_plane::blocking::run("Reviewer continuation settlement", move || {
        let state = settle_app.state::<RegistryState>();
        state
            .change
            .authority
            .read_owned(&settle_change.project_id, |repository| {
                repository.with_read_snapshot(|repository| {
                    let sessions = crate::agent_runtime::SessionController::read_in(
                        repository,
                        &settle_change.project_id,
                        &sdable_core::session::SessionReadScope::Session(settle_session.id.clone()),
                    )?;
                    let authority = repository
                        .authority_for_change(&settle_change.project_id, &settle_change.id)?;
                    let work =
                        repository.review_facts(&settle_change.project_id, &settle_change.id)?;
                    if sessions.turn(&settle_turn).is_none() {
                        transport?;
                        return Err("Reviewer continuation has no admitted Turn".into());
                    }
                    settle_current_review_for_turn(
                        &authority,
                        &work,
                        &sessions,
                        &settle_session,
                        &settle_turn,
                        &settle_change,
                        &basis,
                        transport,
                    )
                    .map(|_| ())
                })
            })
    })
    .await;
    match (settled, primary) {
        (Err(handling), Some(mut primary)) => {
            let handling = ErrorScope::named("errorHandlingFailed").capture(handling);
            if primary.error_id() != handling.error_id() {
                primary.handling_failed(handling);
            }
            Err(primary.into())
        }
        (settled, _) => settled,
    }
}

fn missing_formal_result(error: &ErrorInput) -> bool {
    let error = ErrorScope::named("agentToolFailed").capture(error.clone());
    error.code
        == ErrorScope::named("evidenceReviewResultMissing")
            .descriptor()
            .code
        && ErrorInput::from(error).is_rejection()
}
