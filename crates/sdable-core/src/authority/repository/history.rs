use super::*;
use crate::change_history::{
    self as history, DefinitionContent, DraftField, HistoryData as Data, HistoryFact,
    HistorySource as Source,
};

pub(super) fn persist(
    db: &Connection,
    before: &AuthorityStore,
    after: &AuthorityStore,
) -> Result<(), AuthorityError> {
    let mut grouped: BTreeMap<(ProjectId, ChangeId), Vec<HistoryFact>> = BTreeMap::new();
    for (id, old) in &before.changes {
        let Some(new) = after.changes.get(id) else {
            history::remove(db, &old.project_id, id)?;
            continue;
        };
        if old.stage != Stage::Cancelled && new.stage == Stage::Cancelled {
            let request = after
                .cleanup_progress
                .iter()
                .find(|(_, p)| {
                    &p.change_id == id
                        && p.kind == crate::authority::cleanup::CleanupKind::Delete
                        && p.result.is_some()
                })
                .map(|(key, _)| key)
                .ok_or_else(|| error("Delete must complete its original cleanup request"))?;
            history::delete(db, &new.project_id, id, request, new.stage_entered_at_ms)?;
            continue;
        }
        if new.stage == Stage::Cancelled {
            continue;
        }
        let command = change_command(before, after, new);
        let source = Source::Change {
            revision: new.revision,
            command_id: command,
        };
        let facts = grouped
            .entry((new.project_id.clone(), id.clone()))
            .or_default();
        if old.stage == Stage::Draft {
            let fields = draft_fields(old, new);
            if !fields.is_empty() {
                facts.push(fact(source.clone(), None, Data::DraftUpdated { fields }));
            }
        }
        if old.frozen_definition != new.frozen_definition
            && let Some(frozen) = &new.frozen_definition
        {
            facts.push(fact(
                source.clone(),
                None,
                Data::DefinitionConfirmed {
                    content: DefinitionContent {
                        frozen: frozen.clone(),
                        description: new.description.clone(),
                        documents: new.definition_documents.clone(),
                        requirements: new.requirements.clone(),
                        supersedes_revision: old.frozen_definition.as_ref().map(|f| f.revision),
                    },
                },
            ));
        }
        if old.definition_revision != new.definition_revision {
            facts.push(fact(
                source.clone(),
                None,
                Data::DefinitionRevisionRecorded {
                    pending: new.definition_revision.clone(),
                },
            ));
        }
        if old.stage != new.stage {
            facts.push(fact(
                source.clone(),
                new.stage_entered_at_ms,
                Data::ChangeStageChanged {
                    from: old.stage,
                    to: new.stage,
                },
            ));
        }
        if old.execution_state != new.execution_state {
            facts.push(fact(
                source.clone(),
                None,
                Data::ExecutionStateChanged {
                    from: old.execution_state,
                    to: new.execution_state,
                },
            ));
        }
        if old.candidate_basis != new.candidate_basis
            && let Some(previous) = &old.candidate_basis
        {
            facts.push(fact(
                source,
                None,
                Data::ProofApplicabilityChanged {
                    previous_candidate_basis: previous.clone(),
                    current_candidate_basis: new.candidate_basis.clone(),
                },
            ));
        }
    }
    for (id, new) in &after.attempts {
        let previous = before.attempts.get(id);
        if previous.is_some_and(|old| {
            old.state == new.state
                && old.workspace_id == new.workspace_id
                && old.target_ref == new.target_ref
        }) {
            continue;
        }
        let data = match new.state {
            AttemptState::Allocating => Data::AttemptAllocated {
                attempt: new.clone(),
            },
            AttemptState::Bound => Data::AttemptBound {
                attempt: new.clone(),
            },
            AttemptState::Failed => Data::AttemptFailed {
                attempt: new.clone(),
            },
            AttemptState::Retired => Data::AttemptRetired {
                attempt: new.clone(),
            },
        };
        add(
            &mut grouped,
            &new.project_id,
            &new.change_id,
            fact(
                Source::Attempt {
                    attempt_id: id.clone(),
                },
                None,
                data,
            ),
        );
    }
    for (id, new) in &after.receipts {
        let Some(change) = &new.change_id else {
            continue;
        };
        if before
            .receipts
            .get(id)
            .is_some_and(|old| old.state == new.state)
        {
            continue;
        }
        let data = if new.state == ReceiptState::Prepared {
            Data::EffectPrepared { state: new.state }
        } else {
            Data::EffectSettled { state: new.state }
        };
        add(
            &mut grouped,
            &new.project_id,
            change,
            fact(
                Source::Effect {
                    receipt_id: id.clone(),
                },
                None,
                data,
            ),
        );
    }
    decisions(&mut grouped, before, after)?;
    accept(&mut grouped, before, after);
    cleanup(&mut grouped, before, after);
    for ((project, change), facts) in grouped {
        if after
            .changes
            .get(&change)
            .is_some_and(|c| c.stage == Stage::Cancelled)
            || (before.changes.contains_key(&change) && !after.changes.contains_key(&change))
        {
            continue;
        }
        history::append(db, &project, &change, &facts)?;
    }
    Ok(())
}
fn fact(source: Source, occurred_at_ms: Option<u64>, data: Data) -> HistoryFact {
    HistoryFact {
        source,
        occurred_at_ms,
        data,
    }
}
fn add(
    map: &mut BTreeMap<(ProjectId, ChangeId), Vec<HistoryFact>>,
    p: &ProjectId,
    c: &ChangeId,
    f: HistoryFact,
) {
    map.entry((p.clone(), c.clone())).or_default().push(f);
}
fn change_command(
    before: &AuthorityStore,
    after: &AuthorityStore,
    change: &ChangeRecord,
) -> Option<CommandId> {
    let mut matches = after
        .command_outcomes
        .iter()
        .filter(|(id, result)| before.command_outcomes.get(*id) != Some(*result))
        .filter_map(|(id, result)| {
            let record = match result {
                CommandOutcome::Change(c) => Some(c),
                CommandOutcome::AttentionResolution(c) => Some(&c.change),
                _ => None,
            };
            record
                .filter(|c| c.id == change.id && c.revision == change.revision)
                .map(|_| id.clone())
        });
    let one = matches.next()?;
    matches.next().is_none().then_some(one)
}
fn draft_fields(old: &ChangeRecord, new: &ChangeRecord) -> Vec<DraftField> {
    let mut fields = vec![];
    macro_rules! changed {
        ($field:ident,$variant:ident) => {
            if old.$field != new.$field {
                fields.push(DraftField::$variant(new.$field.clone()));
            }
        };
    }
    changed!(title, Title);
    changed!(description, Description);
    changed!(spec_keys, SpecKeys);
    changed!(spec_impacts, SpecImpacts);
    changed!(requirements, Requirements);
    changed!(principle_keys, PrincipleKeys);
    changed!(context_change_ids, ContextChangeIds);
    changed!(destination_ref, DestinationRef);
    changed!(definition_documents, DefinitionDocuments);
    changed!(definition_fingerprint, DefinitionFingerprint);
    fields
}
fn decisions(
    map: &mut BTreeMap<(ProjectId, ChangeId), Vec<HistoryFact>>,
    before: &AuthorityStore,
    after: &AuthorityStore,
) -> Result<(), AuthorityError> {
    for (command, (payload, review)) in &after.reviews.commands {
        if before.reviews.commands.contains_key(command) {
            continue;
        }
        let (project, change, _, _, _): (
            ProjectId,
            ChangeId,
            String,
            Revision,
            review::ReviewComments,
        ) = serde_json::from_str(payload).map_err(error)?;
        let prior = before
            .reviews
            .drafts
            .get(&change)
            .filter(|r| r.candidate_basis == review.candidate_basis);
        if prior.is_some_and(|r| r.comments == review.comments) {
            continue;
        }
        add(
            map,
            &project,
            &change,
            fact(
                Source::Review {
                    command_id: command.clone(),
                    revision: review.revision,
                    candidate_basis: review.candidate_basis.clone(),
                },
                None,
                Data::ReviewSaved {
                    review: review.clone(),
                    supersedes_revision: prior.map(|r| r.revision),
                },
            ),
        );
    }
    for (command, outcome) in &after.command_outcomes {
        if before.command_outcomes.contains_key(command) {
            continue;
        }
        let CommandOutcome::AttentionResolution(commit) = outcome else {
            continue;
        };
        let decisions::HumanDecision {
            execution_id,
            resolution,
            original_blockers,
            ..
        } = &commit.decision;
        add(
            map,
            &commit.change.project_id,
            &commit.change.id,
            fact(
                Source::Change {
                    revision: commit.change.revision,
                    command_id: Some(command.clone()),
                },
                None,
                Data::HumanDecisionRecorded {
                    execution_id: crate::action::ActionExecutionId::from(execution_id.clone()),
                    command_id: command.clone(),
                    resolution: resolution.clone(),
                    original_blockers: original_blockers.clone(),
                    definition_revision: commit
                        .change
                        .frozen_definition
                        .as_ref()
                        .map(|d| d.revision),
                },
            ),
        );
    }
    Ok(())
}
fn accept(
    map: &mut BTreeMap<(ProjectId, ChangeId), Vec<HistoryFact>>,
    before: &AuthorityStore,
    after: &AuthorityStore,
) {
    for (change, new) in &after.accept_progress {
        let old = before
            .accept_progress
            .get(change)
            .filter(|p| p.command_id == new.command_id);
        let source = Source::Accept {
            command_id: new.command_id.clone(),
        };
        if old.is_none() {
            add(
                map,
                &new.project_id,
                change,
                fact(
                    source.clone(),
                    None,
                    Data::AcceptRequested {
                        revision: new.revision,
                        candidate_basis: after
                            .changes
                            .get(change)
                            .and_then(|c| c.candidate_basis.clone()),
                        presented_basis: new.presented_basis.clone(),
                    },
                ),
            );
        }
        for step in &new.steps {
            if old
                .and_then(|p| p.steps.iter().find(|s| s.step == step.step))
                .is_none_or(|prior| {
                    prior.state != step.state || prior.receipt_id != step.receipt_id
                })
                && step.state != crate::acceptance::AcceptStepState::Pending
            {
                add(
                    map,
                    &new.project_id,
                    change,
                    fact(
                        source.clone(),
                        None,
                        Data::AcceptStepRecorded {
                            step: step.step,
                            state: step.state,
                            receipt_id: step.receipt_id.clone(),
                        },
                    ),
                );
            }
        }
        if (new.done || new.failed)
            && old.is_none_or(|p| p.done != new.done || p.failed != new.failed)
        {
            add(
                map,
                &new.project_id,
                change,
                fact(
                    source,
                    None,
                    Data::AcceptSettled {
                        done: new.done,
                        failed: new.failed,
                    },
                ),
            );
        }
    }
}
fn cleanup(
    map: &mut BTreeMap<(ProjectId, ChangeId), Vec<HistoryFact>>,
    before: &AuthorityStore,
    after: &AuthorityStore,
) {
    for (key, new) in &after.cleanup_progress {
        if new.kind == crate::authority::cleanup::CleanupKind::Remove || new.result.is_some() {
            continue;
        }
        let old = before.cleanup_progress.get(key);
        let source = Source::Cleanup {
            request_key: key.clone(),
        };
        if old.is_none() {
            add(
                map,
                &new.project_id,
                &new.change_id,
                fact(
                    source.clone(),
                    None,
                    Data::CleanupRequested {
                        cleanup_kind: new.kind,
                        expected_revision: new.expected_revision,
                    },
                ),
            );
        }
        for step in &new.completed {
            if old.is_none_or(|p| !p.completed.contains(step)) {
                add(
                    map,
                    &new.project_id,
                    &new.change_id,
                    fact(
                        source.clone(),
                        None,
                        Data::CleanupStepRecorded { step: *step },
                    ),
                );
            }
        }
        if old.and_then(|p| p.failure.as_ref()) != new.failure.as_ref() {
            let failure_digest = new
                .failure
                .as_ref()
                .map(|f| format!("sha256:{:x}", Sha256::digest(f.as_bytes())));
            add(
                map,
                &new.project_id,
                &new.change_id,
                fact(source, None, Data::CleanupFailed { failure_digest }),
            );
        }
    }
}
