use super::*;
use crate::work_storage::WorkChange;
use std::collections::BTreeMap;

pub fn append_work_changes(
    db: &Connection,
    project: &ProjectId,
    changes: &[WorkChange],
) -> Result<(), AuthorityError> {
    transaction_required(db)?;
    let mut grouped: BTreeMap<ChangeId, Vec<HistoryFact>> = BTreeMap::new();
    let mut push = |change: &ChangeId, source: HistorySource, data: HistoryData| {
        grouped
            .entry(change.clone())
            .or_default()
            .push(HistoryFact {
                source,
                occurred_at_ms: None,
                data,
            });
    };
    for change in changes {
        match change {
            WorkChange::Evidence(delta) => {
                if let Some(record) = &delta.after {
                    if &record.project_id != project {
                        return Err(AuthorityError::ProjectMismatch);
                    }
                    push(
                        &record.change_id,
                        HistorySource::Evidence {
                            evidence_id: record.id.clone(),
                        },
                        HistoryData::EvidenceRecorded {
                            record: record.clone(),
                        },
                    );
                }
            }
            WorkChange::Binding(delta) => {
                if let Some(binding) = &delta.after {
                    let owner: String = db
                        .query_row(
                            "SELECT change_id FROM work_evidence WHERE id=?1",
                            [binding.evidence_id.as_str()],
                            |r| r.get(0),
                        )
                        .map_err(error)?;
                    push(
                        &ChangeId::from(owner),
                        HistorySource::Evidence {
                            evidence_id: binding.evidence_id.clone(),
                        },
                        HistoryData::EvidenceAdmitted {
                            binding: binding.clone(),
                        },
                    );
                }
            }
            WorkChange::Review(delta) => {
                if let Some(prior) = &delta.before
                    && prior.failure.is_some()
                    && delta
                        .after
                        .as_ref()
                        .is_some_and(|next| next.failure.is_none())
                {
                    push(
                        &prior.input.change_id,
                        HistorySource::EvidenceReview {
                            session_id: prior.session_id.clone(),
                            execution_id: prior.execution_id.clone(),
                        },
                        HistoryData::EvidenceReviewRecorded {
                            review: prior.clone(),
                        },
                    );
                }
                if let Some(review) = &delta.after {
                    if &review.input.project_id != project {
                        return Err(AuthorityError::ProjectMismatch);
                    }
                    push(
                        &review.input.change_id,
                        HistorySource::EvidenceReview {
                            session_id: review.session_id.clone(),
                            execution_id: review.execution_id.clone(),
                        },
                        HistoryData::EvidenceReviewRecorded {
                            review: review.clone(),
                        },
                    );
                }
            }
            WorkChange::Candidate(delta) => {
                if let Some(record) = &delta.after {
                    if &record.project_id != project {
                        return Err(AuthorityError::ProjectMismatch);
                    }
                    if record.sealed {
                        push(
                            &record.change_id,
                            HistorySource::Candidate {
                                candidate_id: record.id.clone(),
                            },
                            HistoryData::CandidateSealed {
                                record: record.clone(),
                            },
                        );
                    }
                }
            }
            WorkChange::GateResult(delta) => {
                if let Some(result) = &delta.after {
                    if &result.project_id != project {
                        return Err(AuthorityError::ProjectMismatch);
                    }
                    push(
                        &result.change_id,
                        HistorySource::Gate {
                            execution_id: result.action_execution_id.clone(),
                            material_basis: result.material_basis.clone(),
                            configuration_basis: result.configuration_basis.clone(),
                        },
                        HistoryData::GateResultRecorded {
                            result: result.clone(),
                        },
                    );
                }
            }
            _ => {}
        }
    }
    for change in changes {
        if let WorkChange::Action(delta) = change
            && let Some(action) = &delta.after
        {
            if &action.project_id != project {
                return Err(AuthorityError::ProjectMismatch);
            }
            if let Some(id) = &action.change_id {
                grouped
                    .entry(id.clone())
                    .or_default()
                    .extend(action_facts(delta.before.as_ref(), action));
            }
        }
    }
    for (change, facts) in grouped {
        append(db, project, &change, &facts)?;
    }
    Ok(())
}
