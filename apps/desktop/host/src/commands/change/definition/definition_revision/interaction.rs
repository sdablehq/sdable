use super::*;

#[cfg(test)]
mod tests;

pub(crate) fn plan_version_for(
    plans: Option<&sdable_core::session::DefinitionPlanRepository>,
    item: &sdable_core::session::SessionInteraction,
) -> Result<Option<sdable_core::session::RevisionPlanVersion>, ErrorInput> {
    let agent_runtime::capabilities::InteractionPayload::DefinitionRevision(reference) =
        serde_json::from_value(item.payload.clone()).map_err(ErrorInput::from)?
    else {
        return Ok(None);
    };
    let Some(plans) = plans else {
        return Ok(None);
    };
    let (Some(plan), Some(version)) = (
        reference.plan_id.as_deref(),
        reference.version_id.as_deref(),
    ) else {
        return Ok(None);
    };
    plans
        .revision_plan_version(plan, version)
        .map_err(ErrorInput::source)
}

pub(crate) fn plan_data_for(
    state: &RegistryState,
    project: &ProjectId,
    item: &sdable_core::session::SessionInteraction,
) -> Result<
    Option<(
        sdable_core::session::RevisionPlanVersion,
        Option<(String, Option<String>)>,
        bool,
    )>,
    ErrorInput,
> {
    let database = super::super::definition_instructions::project_database_path(state, project)?;
    let plans = sdable_core::session::DefinitionPlanRepository::open(&database, project)
        .map_err(ErrorInput::source)?;
    let Some(version) = plan_version_for(Some(&plans), item)? else {
        return Ok(None);
    };
    let decision = plans
        .revision_plan_decision(&version.version_id)
        .map_err(ErrorInput::source)?;
    let current = plans
        .eligible_revision_plan_version(
            &version.content.change_id,
            &version.plan_id,
            &version.version_id,
            &version.fingerprint,
        )
        .map_err(ErrorInput::source)?
        .is_some();
    Ok(Some((version, decision, current)))
}

pub(crate) fn proposal_content(
    authority: &sdable_core::authority_storage::AuthorityRepository,
    item: &sdable_core::session::SessionInteraction,
    plan: Option<(
        &sdable_core::session::RevisionPlanVersion,
        Option<(String, Option<String>)>,
        bool,
    )>,
) -> Result<Option<serde_json::Value>, ErrorInput> {
    let agent_runtime::capabilities::InteractionPayload::DefinitionRevision(reference) =
        serde_json::from_value(item.payload.clone()).map_err(ErrorInput::from)?
    else {
        return Ok(None);
    };
    let Some(change) = item.change_id.as_ref() else {
        return Ok(None);
    };
    if let Some((version, decision, is_current_version)) = plan {
        if version.fingerprint != reference.proposal_fingerprint {
            return Ok(None);
        }
        return authority.with_read_snapshot(|authority| {
            let before = authority.change(&item.project_id, change)?;
            let mut content = render_plan_review(
                &before,
                version,
                is_current_version,
                decision.is_some() || item.result.is_some(),
            )?;
            if let Some((action, result)) = decision.as_ref() {
                content["decision"] = serde_json::json!(action);
                if let Some(result) = result
                    && let Ok(saved) = serde_json::from_str::<serde_json::Value>(result)
                    && let Some(stage) = saved.get("stage")
                {
                    content["resultStage"] = stage.clone();
                }
            }
            content["canContinueDraft"] = serde_json::json!(
                before.stage == sdable_core::authority::Stage::Draft
                    && item.source_session_id.is_some()
                    && matches!(
                        &item.result,
                        Some(sdable_core::session::InteractionResult::Answered { response })
                            if response["action"] == "accept"
                    )
            );
            Ok(Some(content))
        });
    }
    authority.with_read_snapshot(|authority| {
    let before = authority.change(&item.project_id, change)?;
    let review = authority.definition_proposal_review_at_revision(
        &item.project_id,
        change,
        reference.proposal_revision,
    )?;
    let known_proposal = before
        .definition_revision
        .as_ref()
        .filter(|pending| pending.revision == reference.proposal_revision)
        .and_then(|pending| pending.proposal.clone());
    let decision = authority.definition_decision(&item.project_id, change, reference.proposal_revision)?;
    let result = decision.as_ref().and_then(|(action,saved)| (*action == "accept").then_some(saved));
    let Some(review) = review.or_else(|| {
        known_proposal.map(
            |proposal| sdable_core::authority::DefinitionRevisionReview {
                proposal,
            },
        )
    }) else {
        return Ok(None);
    };
    let mut content = review_content(&before, &reference, decision.is_some() || item.result.is_some(), review)?;
    if let (Some(content), Some((action, _))) = (content.as_mut(), decision.as_ref()) {
        content["decision"] = serde_json::json!(action);
    }
    if let (Some(content), Some(result)) = (content.as_mut(), result) {
        use sdable_core::authority::Stage;
        content["resultStage"] = serde_json::json!(result.stage);
        content["canContinueDraft"] = serde_json::json!(result.stage == Stage::Draft
            && before.stage == Stage::Draft && item.source_session_id.is_some()
            && matches!(&item.result, Some(sdable_core::session::InteractionResult::Answered { response })
                if response["action"] == "accept"));
    }
    Ok(content)
    })
}

pub(super) fn review_content(
    current: &ChangeRecord,
    reference: &agent_runtime::capabilities::DefinitionRevisionArgs,
    processed: bool,
    review: sdable_core::authority::DefinitionRevisionReview,
) -> Result<Option<serde_json::Value>, ErrorInput> {
    if review.proposal.fingerprint()? != reference.proposal_fingerprint {
        return Ok(None);
    }
    render_review(current, reference.proposal_revision, processed, review).map(Some)
}

pub(super) fn render_plan_review(
    current: &ChangeRecord,
    version: &sdable_core::session::RevisionPlanVersion,
    is_current_version: bool,
    processed: bool,
) -> Result<serde_json::Value, ErrorInput> {
    let unavailable_reason = if processed {
        Some(PROCESSED_REVIEW.into())
    } else {
        eligibility::plan_unavailable_reason(current, version, is_current_version)
    };
    render_review_with_reason(
        current,
        unavailable_reason,
        sdable_core::authority::DefinitionRevisionReview {
            proposal: version.content.proposal.clone(),
        },
    )
}

const PROCESSED_REVIEW: &str = "此提案已处理；这里只展示原提案与真实处理结果。";

pub(super) fn render_review(
    current: &ChangeRecord,
    revision: u64,
    processed: bool,
    review: sdable_core::authority::DefinitionRevisionReview,
) -> Result<serde_json::Value, ErrorInput> {
    let unavailable_reason = if processed {
        Some(PROCESSED_REVIEW.into())
    } else {
        current
            .check_definition_revision_confirmation(revision)
            .err()
            .map(|error| error.as_error().to_string())
    };
    render_review_with_reason(current, unavailable_reason, review)
}

fn render_review_with_reason(
    current: &ChangeRecord,
    unavailable_reason: Option<String>,
    review: sdable_core::authority::DefinitionRevisionReview,
) -> Result<serde_json::Value, ErrorInput> {
    let basis_stage = review
        .proposal
        .preparation
        .as_ref()
        .and_then(|preparation| preparation.revision_basis.as_ref())
        .and_then(|basis| {
            if basis.draft_revision.is_some() {
                Some("Draft")
            } else if basis.frozen_revision.is_some() {
                Some("Frozen")
            } else {
                None
            }
        });
    let prepared_title = review
        .proposal
        .preparation
        .as_ref()
        .and_then(|preparation| preparation.revision_basis.as_ref())
        .and_then(|basis| basis.title.clone());
    let mut content = serde_json::to_value(review).map_err(ErrorInput::from)?;
    if let Some(basis_stage) = basis_stage {
        content["basisStage"] = serde_json::json!(basis_stage);
    }
    if let Some(prepared_title) = prepared_title {
        content["preparedTitle"] = serde_json::json!(prepared_title);
    }
    content["changeId"] = serde_json::json!(current.id);
    content["actionable"] = serde_json::json!(unavailable_reason.is_none());
    content["observedChangeRevision"] = serde_json::json!(current.revision);
    if unavailable_reason.is_none() {
        content["stage"] = serde_json::json!(current.stage);
    }
    content["unavailableReason"] = serde_json::json!(unavailable_reason);
    Ok(content)
}

pub(crate) fn process_interaction(
    state: &RegistryState,
    item: &sdable_core::session::SessionInteraction,
    response: serde_json::Value,
) -> Result<Option<sdable_core::session::SessionEvent>, ErrorInput> {
    use agent_runtime::capabilities::{ElicitationAction, ElicitationResponse, InteractionPayload};
    let InteractionPayload::DefinitionRevision(reference) =
        serde_json::from_value::<InteractionPayload>(item.payload.clone())
            .map_err(ErrorInput::from)?
    else {
        return Err("Not a DefinitionRevision interaction".into());
    };
    let answer: ElicitationResponse = serde_json::from_value(response).map_err(ErrorInput::from)?;
    if answer.content.is_some() {
        return Err("Definition confirmation cannot contain replacement content".into());
    }
    let change = item
        .change_id
        .as_ref()
        .ok_or("Definition interaction Change is unknown")?;
    let action = match answer.action {
        ElicitationAction::Accept => "accept",
        ElicitationAction::Decline => "decline",
        ElicitationAction::Cancel => "cancel",
    };
    decision::decide(
        state,
        &item.project_id,
        change,
        reference.proposal_revision,
        &reference.proposal_fingerprint,
        action,
        match (
            reference.plan_id.as_deref(),
            reference.version_id.as_deref(),
        ) {
            (Some(plan), Some(version)) => Some((plan, version)),
            _ => None,
        },
    )?;
    Ok(None)
}

pub(super) fn settle_proposal_interaction(
    sessions: &agent_runtime::SessionController,
    project: &ProjectId,
    change: &ChangeId,
    revision: u64,
    fingerprint: &str,
    action: &str,
) -> Result<(), ErrorInput> {
    use sdable_core::session::{InteractionKind, InteractionResult};

    let notification = sessions.with_change_owned(project, change, |store| {
        let Some(item) = store
            .interactions_for_change(change)
            .into_iter()
            .find(|item| {
                let reference = &item.payload["arguments"];
                item.kind == InteractionKind::DefinitionRevision
                    && reference["proposalRevision"].as_u64() == Some(revision)
                    && reference["proposalFingerprint"].as_str() == Some(fingerprint)
            })
        else {
            return Ok(None);
        };
        if item.result.is_none() {
            let mut next = store.clone();
            match action {
                "withdraw" => {
                    let source = item
                        .source_session_id
                        .as_ref()
                        .ok_or("Definition interaction source is unavailable")?;
                    next.withdraw_interaction(&item.interaction_id, source, item.revision)?;
                }
                "cancel" => {
                    next.process_interaction(
                        &item.interaction_id,
                        item.revision,
                        InteractionResult::Ignored,
                    )?;
                }
                _ => {
                    let result = InteractionResult::Answered {
                        response: serde_json::json!({"action": action, "content": null}),
                    };
                    next.process_interaction(&item.interaction_id, item.revision, result)?;
                }
            }
            store.persist(next)?;
        }
        Ok(item
            .source_session_id
            .and_then(|id| store.session(&id))
            .map(|owner| (owner, item.interaction_id)))
    })?;
    if let Some((owner, id)) = notification {
        sessions.publish_interaction(&owner, &id);
    }
    Ok(())
}

pub(crate) fn withdraw_proposal(
    state: &RegistryState,
    source: &sdable_core::session::AgentSession,
    turn: &sdable_core::session::TurnId,
    id: &str,
) -> Result<Option<serde_json::Value>, ErrorInput> {
    let Some(change) = source.change_id() else {
        return Ok(None);
    };
    let prefix = format!("interaction:{}:", source.id.as_str());
    let Some(original) = id.strip_prefix(&prefix) else {
        return Ok(None);
    };
    super::super::command_support::require_bound_tool_turn(
        state,
        source,
        turn,
        "Definition proposal withdrawal",
    )?;
    let item = state
        .sessions
        .read_session(&source.id)?
        .interaction(id)
        .ok_or("Definition proposal interaction is unavailable")?;
    let agent_runtime::capabilities::InteractionPayload::DefinitionRevision(reference) =
        serde_json::from_value(item.payload.clone()).map_err(ErrorInput::from)?
    else {
        return Ok(None);
    };
    if reference.plan_id.is_none() {
        let command: CommandId = format!(
            "definition-submit:{}:{}:{}",
            change.as_str(),
            source.id.as_str(),
            original
        )
        .into();
        let historical: CommandId =
            format!("definition-proposal:{}:{}", source.id.as_str(), original).into();
        let proposed = state
            .change
            .authority
            .read_owned(&source.project_id, |repo| {
                if let Some(record) =
                    repo.definition_revision_result(&source.project_id, change, &command)?
                {
                    return Ok(Some(record));
                }
                repo.definition_revision_result(&source.project_id, change, &historical)
                    .map_err(ErrorInput::from)
            })?;
        let Some(proposed) = proposed else {
            return Ok(None);
        };
        let pending = proposed
            .definition_revision
            .ok_or("Registered Definition revision is missing")?;
        let fingerprint = pending
            .proposal
            .ok_or("Registered Definition proposal is missing")?
            .fingerprint()?;
        decision::decide(
            state,
            &source.project_id,
            change,
            pending.revision,
            &fingerprint,
            "withdraw",
            None,
        )?;
        return Ok(Some(
            serde_json::json!({"interactionId":id,"status":"withdrawn"}),
        ));
    }
    decision::decide(
        state,
        &source.project_id,
        change,
        reference.proposal_revision,
        &reference.proposal_fingerprint,
        "withdraw",
        match (
            reference.plan_id.as_deref(),
            reference.version_id.as_deref(),
        ) {
            (Some(plan), Some(version)) => Some((plan, version)),
            _ => None,
        },
    )?;
    Ok(Some(
        serde_json::json!({"interactionId":id,"status":"withdrawn"}),
    ))
}

#[cfg(test)]
mod reader_tests;
