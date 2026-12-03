use super::*;
use sdable_core::authority_storage::AuthorityRepository;
use sdable_core::session::{DefinitionPlanRepository, RevisionPlanVersion};

pub(super) fn decide(
    state: &RegistryState,
    project: &ProjectId,
    change: &ChangeId,
    revision: u64,
    fingerprint: &str,
    action: &str,
    plan: Option<(&str, &str)>,
) -> Result<ChangeRecord, ErrorInput> {
    let command = AuthorityRepository::definition_decision_command(change, revision, action);
    progress::publish(state, project, &command, progress::Stage::Checking);
    let database = super::super::definition_instructions::project_database_path(state, project)?;
    let plans = DefinitionPlanRepository::open(&database, project).map_err(ErrorInput::source)?;
    let plan_version = match plan {
        Some((plan, version)) => {
            let version = plans
                .revision_plan_version(plan, version)
                .map_err(ErrorInput::source)?
                .ok_or("The exact Definition proposal is unavailable")?;
            if &version.content.change_id != change {
                return Err("The Definition Plan targets another Change".into());
            }
            Some(version)
        }
        None => None,
    };
    let saved = match plan_version {
        Some(version) => decide_plan(
            state,
            project,
            change,
            revision,
            fingerprint,
            action,
            &plans,
            version,
        )?,
        None => {
            if plans
                .has_undecided_revision_plan(change)
                .map_err(ErrorInput::source)?
                .is_some()
            {
                return Err(
                    "A newer revision Plan supersedes this proposal; decide the current proposal"
                        .into(),
                );
            }
            decide_embedded(state, project, change, revision, fingerprint, action)?
        }
    };
    let mut saved = saved;
    enrich_pending_revision(state, project, &mut saved)?;
    if let Err(error) = interaction::settle_proposal_interaction(
        &state.sessions,
        project,
        change,
        revision,
        fingerprint,
        action,
    ) {
        report_display_failure(state, error);
    }
    emit_change_projection_invalidation(state, project);
    state.publish_change_summaries(project, std::slice::from_ref(change));
    crate::control_plane::session_realtime::publish_change_definition_material(
        state,
        project,
        change,
        crate::control_plane::session_realtime::DefinitionMaterialCause::RevisionProjection,
        None,
    );
    Ok(saved)
}

fn decide_plan(
    state: &RegistryState,
    project: &ProjectId,
    change: &ChangeId,
    revision: u64,
    fingerprint: &str,
    action: &str,
    plans: &DefinitionPlanRepository,
    version: RevisionPlanVersion,
) -> Result<ChangeRecord, ErrorInput> {
    if version.fingerprint != fingerprint {
        return Err("Definition proposal fingerprint differs".into());
    }
    let command = AuthorityRepository::definition_plan_decision_command(
        change,
        &version.plan_id,
        &version.version_id,
        action,
    );
    state.change.authority.write_owned(project, |repository| {
        let recorded = plans
            .revision_plan_decision(&version.version_id)
            .map_err(ErrorInput::source)?;
        let applied = repository
            .definition_plan_decision(project, change, &version.plan_id, &version.version_id)
            .map_err(ErrorInput::from)?;
        let prior = match (
            recorded.as_ref().map(|(action, _)| action.as_str()),
            applied.as_ref().map(|(action, _)| *action),
        ) {
            (Some(recorded), Some(applied)) if recorded != applied => {
                return Err("The proposal decision records disagree".into());
            }
            (Some(recorded), _) => Some(recorded.to_owned()),
            (None, Some(applied)) => Some(applied.to_owned()),
            (None, None) => None,
        };
        if let Some(prior) = prior {
            if prior != action {
                return Err("The proposal already has a different decision".into());
            }
            let Some((_, saved)) = applied else {
                return Err("The decided proposal has no applied result".into());
            };
            if recorded.is_none() {
                plans
                    .record_revision_plan_decision(
                        command.as_str(),
                        &version.plan_id,
                        &version.version_id,
                        action,
                        Some(&serde_json::json!({"stage": saved.stage}).to_string()),
                        |_| {},
                    )
                    .map_err(ErrorInput::source)?;
            }
            return Ok(if action == "accept" {
                sdable_core::authority::AuthorityStore::definition_approval_result(saved)
            } else {
                saved
            });
        }
        let Some(eligible) = plans
            .eligible_revision_plan_version(
                change,
                &version.plan_id,
                &version.version_id,
                fingerprint,
            )
            .map_err(ErrorInput::source)?
        else {
            return Err("Definition confirmation is stale; review the current proposal".into());
        };
        progress::publish(state, project, &command, progress::Stage::Saving);
        let saved = repository.update_change(
            project,
            change,
            std::slice::from_ref(&command),
            &[],
            |store| {
                store.apply_revision_plan_decision(
                    project,
                    change,
                    revision,
                    Some(&version.plan_id),
                    Some(&version.version_id),
                    Some(eligible.content.proposal.clone()),
                    action,
                    command.clone(),
                )
            },
        )?;
        let result = serde_json::json!({"stage": saved.stage}).to_string();
        if let Err(error) = plans.record_revision_plan_decision(
            command.as_str(),
            &version.plan_id,
            &version.version_id,
            action,
            Some(&result),
            |_| {},
        ) {
            return Err(ErrorInput::combined(
                "Definition decision applied but its Plan receipt could not be recorded",
                vec![ErrorInput::source(error)],
            ));
        }
        Ok(saved)
    })
}

fn decide_embedded(
    state: &RegistryState,
    project: &ProjectId,
    change: &ChangeId,
    revision: u64,
    fingerprint: &str,
    action: &str,
) -> Result<ChangeRecord, ErrorInput> {
    let command = AuthorityRepository::definition_decision_command(change, revision, action);
    state.change.authority.write_owned(project, |repository| {
        let review = repository
            .definition_proposal_review_at_revision(project, change, revision)?
            .ok_or("The exact Definition proposal is unavailable")?;
        if review.proposal.fingerprint()? != fingerprint {
            return Err("Definition proposal fingerprint differs".into());
        }
        if let Some((original, record)) =
            repository.definition_decision(project, change, revision)?
        {
            if original != action {
                return Err("The proposal already has a different decision".into());
            }
            return Ok(if action == "accept" {
                sdable_core::authority::AuthorityStore::definition_approval_result(record)
            } else {
                record
            });
        }
        progress::publish(state, project, &command, progress::Stage::Saving);
        repository.update_change(
            project,
            change,
            std::slice::from_ref(&command),
            &[],
            |store| match action {
                "accept" => {
                    store.approve_definition_revision(project, change, revision, command.clone())
                }
                "decline" | "cancel" => {
                    store.discard_definition_revision(project, change, revision, command.clone())
                }
                "withdraw" => {
                    store.withdraw_definition_proposal(project, change, revision, command.clone())
                }
                _ => Err("Unknown Definition decision".into()),
            },
        )
    })
}

#[tauri::command(async, root = "crate")]
pub async fn decide_definition_revision(
    app: tauri::AppHandle,
    project_id: String,
    change_id: String,
    revision: u64,
    fingerprint: String,
    action: String,
    plan_id: Option<String>,
    version_id: Option<String>,
) -> Result<ChangeRecord, crate::response::CommandError> {
    crate::command_error_scope!("revise_running_definition", async {
        crate::control_plane::blocking::run("Decide Definition revision", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            ensure_registered_project(&state, &project)?;
            if action == "resume" {
                let change = ChangeId::from(change_id);
                let plan_ref = match (plan_id.as_deref(), version_id.as_deref()) {
                    (Some(plan), Some(version)) => Some((plan, version)),
                    _ => None,
                };
                let legacy = match plan_ref {
                    Some((plan, version)) => {
                        let database =
                            super::super::definition_instructions::project_database_path(
                                &state, &project,
                            )?;
                        let plans = DefinitionPlanRepository::open(&database, &project)
                            .map_err(ErrorInput::source)?;
                        let saved = plans
                            .revision_plan_version(plan, version)
                            .map_err(ErrorInput::source)?
                            .ok_or("The exact Definition proposal is unavailable")?;
                        if saved.fingerprint != fingerprint {
                            return Err("Definition proposal fingerprint differs".into());
                        }
                        if plans
                            .revision_plan_decision(version)
                            .map_err(ErrorInput::source)?
                            .is_none_or(|(action, _)| action != "accept")
                        {
                            return Err(
                                "Recovery requires an already approved Definition revision".into(),
                            );
                        }
                        false
                    }
                    None => state.change.authority.read_owned(&project, |repository| {
                        let review = repository
                            .definition_proposal_review_at_revision(&project, &change, revision)?
                            .ok_or("The exact Definition proposal is unavailable")?;
                        if review.proposal.fingerprint()? != fingerprint {
                            return Err("Definition proposal fingerprint differs".into());
                        }
                        let saved = repository.change(&project, &change)?;
                        let legacy = saved.definition_revision.is_some_and(|pending| {
                            pending.approved && pending.revision == revision
                        });
                        if !legacy
                            && !matches!(
                                repository.definition_decision(&project, &change, revision)?,
                                Some(("accept", _))
                            )
                        {
                            return Err(
                                "Recovery requires an already approved Definition revision".into(),
                            );
                        }
                        Ok(legacy)
                    })?,
                };
                consume_projections(
                    &state,
                    &project,
                    &change,
                    legacy,
                    None,
                    Some(revision),
                    plan_ref,
                )?;
                return current(&state, &project, &change);
            }
            if !matches!(action.as_str(), "accept" | "decline" | "cancel") {
                return Err("Unknown Human Definition decision".into());
            }
            decide(
                &state,
                &project,
                &ChangeId::from(change_id),
                revision,
                &fingerprint,
                &action,
                match (plan_id.as_deref(), version_id.as_deref()) {
                    (Some(plan), Some(version)) => Some((plan, version)),
                    _ => None,
                },
            )
        })
        .await
    })
}

#[tauri::command(async, root = "crate")]
pub async fn read_definition_revision(
    app: tauri::AppHandle,
    project_id: String,
    change_id: String,
    revision: u64,
    plan_id: Option<String>,
    version_id: Option<String>,
) -> Result<serde_json::Value, crate::response::CommandError> {
    crate::command_error_scope!("get_definition_revision_application", async {
        crate::control_plane::blocking::run("Read Definition revision", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            let change = ChangeId::from(change_id);
            ensure_registered_project(&state, &project)?;
            let database =
                super::super::definition_instructions::project_database_path(&state, &project)?;
            let plans =
                DefinitionPlanRepository::open(&database, &project).map_err(ErrorInput::source)?;
            let explicit_plan = match (plan_id.as_deref(), version_id.as_deref()) {
                (Some(plan), Some(version)) => Some((plan, version)),
                _ => None,
            };
            if explicit_plan.is_none() {
                let embedded = current(&state, &project, &change)?
                    .definition_revision
                    .is_some_and(|pending| {
                        pending.proposal.is_some() && pending.revision == revision
                    });
                if embedded {
                    return read_embedded_definition_revision(&state, &project, &change, revision);
                }
                let legacy = state.change.authority.read_owned(&project, |repository| {
                    Ok(repository
                        .definition_proposal_review_at_revision(&project, &change, revision)?
                        .is_some())
                })?;
                if legacy {
                    return read_embedded_definition_revision(&state, &project, &change, revision);
                }
            }
            let plan_version = match explicit_plan {
                Some((plan, version)) => {
                    let version = plans
                        .revision_plan_version(plan, version)
                        .map_err(ErrorInput::source)?
                        .ok_or("The exact Definition proposal is unavailable")?;
                    if version.content.change_id != change {
                        return Err("The Definition Plan targets another Change".into());
                    }
                    Some(version)
                }
                None => plans
                    .revision_version_at_sequence(
                        &change,
                        i64::try_from(revision).map_err(ErrorInput::from)?,
                    )
                    .map_err(ErrorInput::source)?,
            };
            if let Some(version) = plan_version {
                let decision = plans
                    .revision_plan_decision(&version.version_id)
                    .map_err(ErrorInput::source)?;
                let action = decision.as_ref().map(|(action, _)| action.as_str());
                let current = current(&state, &project, &change)?;
                let projection_pending = action == Some("accept")
                    && state.change.authority.read_owned(&project, |repo| {
                        Ok(!repo
                            .definition_workspace_revisions(&project, &change)?
                            .is_empty())
                    })?;
                let status = match action {
                    Some("accept") if projection_pending => "projectionPending",
                    Some("accept") => "completed",
                    Some(_) => "notAdopted",
                    None => "unconfirmed",
                };
                let mut proposal = interaction::render_review(
                    &current,
                    revision,
                    decision.is_some(),
                    sdable_core::authority::DefinitionRevisionReview {
                        proposal: version.content.proposal.clone(),
                    },
                )?;
                let current_version = plans
                    .eligible_revision_plan_version(
                        &change,
                        &version.plan_id,
                        &version.version_id,
                        &version.fingerprint,
                    )
                    .map_err(ErrorInput::source)?
                    .is_some();
                let eligibility =
                    eligibility::plan_eligibility(&current, &version, current_version);
                let actionable = decision.is_none() && eligibility.actionable;
                proposal["actionable"] = serde_json::json!(actionable);
                if decision.is_none() {
                    proposal["unavailableReason"] = serde_json::json!(eligibility.reason);
                }
                if let Some((_, Some(result))) = &decision
                    && let Ok(saved) = serde_json::from_str::<serde_json::Value>(result)
                    && let Some(stage) = saved.get("stage")
                {
                    proposal["resultStage"] = stage.clone();
                }
                return Ok(serde_json::json!({
                    "proposal": proposal,
                    "fingerprint": version.fingerprint,
                    "decision": action,
                    "status": status,
                    "planId": version.plan_id,
                    "versionId": version.version_id,
                }));
            }
            read_embedded_definition_revision(&state, &project, &change, revision)
        })
        .await
    })
}

fn read_embedded_definition_revision(
    state: &RegistryState,
    project: &ProjectId,
    change: &ChangeId,
    revision: u64,
) -> Result<serde_json::Value, ErrorInput> {
    state.change.authority.read_owned(project, |repo| repo.with_read_snapshot(|repo| {
        let current = repo.change(project, change)?;
        let review = repo.definition_proposal_review_at_revision(project, change, revision)?
            .ok_or("The exact Definition proposal is unavailable")?;
        let fingerprint = review.proposal.fingerprint()?;
        let outcome = repo.definition_decision(project, change, revision)?;
        let action = outcome.as_ref().map(|(action, _)| *action);
        let projection_pending = action == Some("accept") && (current.definition_revision.as_ref()
            .is_some_and(|pending| pending.revision == revision && pending.approved)
            || repo.definition_workspace_revisions(project, change)?.iter().any(|pending| pending.revision == revision));
        let status = match action {
            Some("accept") if projection_pending => "projectionPending",
            Some("accept") => "completed",
            Some(_) => "notAdopted",
            None => "unconfirmed",
        };
        let mut proposal = interaction::render_review(&current, revision, outcome.is_some(), review)?;
        if let Some(("accept", record)) = outcome { proposal["resultStage"] = serde_json::json!(record.stage); }
        Ok(serde_json::json!({"proposal":proposal,"fingerprint":fingerprint,"decision":action,"status":status}))
    }))
}
