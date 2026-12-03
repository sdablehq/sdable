use super::*;
use crate::{
    action::{ActionExecution, ActionJournalRecord, ActionStatus, ActionStepStatus},
    authority::{ChangeRecord, CommandId},
};

pub fn created_fact(change: &ChangeRecord, command: CommandId) -> HistoryFact {
    HistoryFact {
        source: HistorySource::Change {
            revision: change.revision,
            command_id: Some(command),
        },
        occurred_at_ms: change.created_at_ms,
        data: HistoryData::ChangeCreated {
            fields: vec![
                DraftField::Title(change.title.clone()),
                DraftField::Description(change.description.clone()),
                DraftField::SpecKeys(change.spec_keys.clone()),
                DraftField::SpecImpacts(change.spec_impacts.clone()),
                DraftField::Requirements(change.requirements.clone()),
                DraftField::PrincipleKeys(change.principle_keys.clone()),
                DraftField::ContextChangeIds(change.context_change_ids.clone()),
                DraftField::DestinationRef(change.destination_ref.clone()),
                DraftField::DefinitionDocuments(change.definition_documents.clone()),
                DraftField::DefinitionFingerprint(change.definition_fingerprint.clone()),
            ],
        },
    }
}

pub fn action_facts(before: Option<&ActionExecution>, after: &ActionExecution) -> Vec<HistoryFact> {
    if after.change_id.is_none() {
        return vec![];
    }
    let source = HistorySource::Action {
        execution_id: after.id.clone(),
        revision: after.revision,
    };
    let mut facts = Vec::new();
    let mut push = |data, occurred_at_ms| {
        facts.push(HistoryFact {
            source: source.clone(),
            occurred_at_ms,
            data,
        })
    };
    if let Some(before) = before
        && before.kind == crate::action::ActionKey::DefineChange
        && ((matches!(
            before.status,
            ActionStatus::Failed | ActionStatus::NeedsInput | ActionStatus::Cancelled
        ) && after.status != before.status)
            || before.steps.iter().any(|step| {
                let next = after.steps.iter().find(|next| next.key == step.key);
                (matches!(
                    step.status,
                    ActionStepStatus::Completed
                        | ActionStepStatus::Skipped
                        | ActionStepStatus::Failed
                ) || next.is_some_and(|next| {
                    next.status == ActionStepStatus::Pending
                        && step.status != ActionStepStatus::Pending
                }) || step.started_at_ms.is_some()
                    && next.is_none_or(|next| next.started_at_ms != step.started_at_ms))
                    && next != Some(step)
            }))
    {
        push(
            HistoryData::ActionObservationPreserved {
                execution: Box::new(before.clone()),
            },
            Some(after.updated_at_ms),
        );
    }
    if before.is_none() {
        push(
            HistoryData::ActionStarted {
                key: after.kind,
                actor: after.actor.clone(),
                session_id: after.session_id.clone(),
                attempt_id: after.attempt_id.clone(),
                supersedes_execution_id: after.supersedes_execution_id.clone(),
                steps: after.steps.iter().map(|s| s.key.clone()).collect(),
            },
            Some(after.started_at_ms),
        );
    }
    for step in &after.steps {
        let old = before.and_then(|b| b.steps.iter().find(|s| s.key == step.key));
        if old.is_some_and(|o| {
            o.status == step.status
                && o.started_at_ms == step.started_at_ms
                && o.finished_at_ms == step.finished_at_ms
        }) || (old.is_none() && step.status == ActionStepStatus::Pending)
        {
            continue;
        }
        push(
            HistoryData::ActionStepRecorded {
                action_key: after.kind,
                key: step.key.clone(),
                status: step.status,
                started_at_ms: step.started_at_ms,
                finished_at_ms: step.finished_at_ms,
            },
            Some(after.updated_at_ms),
        );
    }
    if after.status == ActionStatus::NeedsInput
        && before.is_none_or(|b| {
            b.status != after.status || b.confirmation_basis != after.confirmation_basis
        })
    {
        push(
            HistoryData::HumanAttentionRaised {
                execution_id: after.id.clone(),
                blockers: vec![],
                confirmation_basis: after.confirmation_basis.clone(),
            },
            Some(after.updated_at_ms),
        );
    }
    if matches!(
        after.status,
        ActionStatus::Completed | ActionStatus::Failed | ActionStatus::Cancelled
    ) && before.is_none_or(|b| b.status != after.status)
    {
        push(
            HistoryData::ActionSettled {
                receipt: ActionJournalRecord::from(after),
            },
            Some(after.updated_at_ms),
        );
    }
    facts
}

#[cfg(test)]
mod tests;
