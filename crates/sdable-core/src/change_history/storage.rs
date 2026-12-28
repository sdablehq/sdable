use super::*;

pub fn initialize_schema(db: &Connection) -> Result<(), AuthorityError> {
    db.execute_batch(include_str!("schema.sql"))
        .map_err(error)?;
    db.execute_batch(include_str!("projection_schema.sql"))
        .map_err(error)
}

pub fn append(
    db: &Connection,
    project: &ProjectId,
    change: &ChangeId,
    facts: &[HistoryFact],
) -> Result<Vec<HistorySummary>, AuthorityError> {
    transaction_required(db)?;
    if facts.is_empty() {
        return Ok(Vec::new());
    }
    if identity(db, project, change)? == "Cancelled" {
        return Err(error("Cancelled Change history cannot receive late work"));
    }
    for fact in facts {
        validate_fact(project, change, fact)?;
    }
    ensure_stream(
        db,
        project,
        change,
        matches!(facts[0].data, HistoryData::ChangeCreated { .. }),
    )?;
    db.execute("UPDATE change_history_streams SET complete_from_sequence=COALESCE(complete_from_sequence,last_sequence+1) WHERE change_id=?1", [change.as_str()]).map_err(error)?;
    let recorded = now_ms()?;
    facts
        .iter()
        .map(|fact| insert(db, project, change, fact, recorded))
        .collect()
}

fn ensure_stream(
    db: &Connection,
    project: &ProjectId,
    change: &ChangeId,
    complete: bool,
) -> Result<(), AuthorityError> {
    db.execute("INSERT INTO change_history_streams VALUES (?1,?2,1,0,?3,?4) ON CONFLICT(change_id) DO NOTHING", (change.as_str(), project.as_str(), complete.then_some(1), !complete)).map_err(error)?;
    let stream = stream::read(db, project, change, None)?;
    if stream.pending_cutover {
        db.execute(
            "DELETE FROM change_history_nodes WHERE change_id=?1",
            [change.as_str()],
        )
        .map_err(error)?;
        db.execute(
            "UPDATE change_history_streams SET history_version=?2,complete_from_sequence=?3,has_earlier_gap=1 WHERE change_id=?1",
            (change.as_str(), sql_number(stream.version)?, sql_number(stream.first_visible)?),
        )
        .map_err(error)?;
    }
    Ok(())
}
fn insert(
    db: &Connection,
    project: &ProjectId,
    change: &ChangeId,
    fact: &HistoryFact,
    recorded: u64,
) -> Result<HistorySummary, AuthorityError> {
    let event_id: String = db
        .query_row("SELECT 'event:' || lower(hex(randomblob(16)))", [], |r| {
            r.get(0)
        })
        .map_err(error)?;
    let sequence: i64 = db.query_row("UPDATE change_history_streams SET last_sequence=last_sequence+1 WHERE change_id=?1 AND project_id=?2 RETURNING last_sequence", (change.as_str(), project.as_str()), |r|r.get(0)).map_err(error)?;
    let summary = HistorySummary {
        event_id,
        project_id: project.clone(),
        change_id: change.clone(),
        sequence: u64::try_from(sequence).map_err(error)?,
        kind: fact.data.kind().into(),
        schema_version: SCHEMA_VERSION,
        source: fact.source.clone(),
        occurred_at_ms: fact.occurred_at_ms,
        recorded_at_ms: recorded,
    };
    insert_record(db, &summary, &fact.data)?;
    Ok(summary)
}

fn insert_record(
    db: &Connection,
    summary: &HistorySummary,
    data: &HistoryData,
) -> Result<(), AuthorityError> {
    let prior: Option<(String,String,i64,String,i64,String,Option<i64>,i64,String)> = db.query_row("SELECT project_id,change_id,sequence,kind,schema_version,source_json,occurred_at_ms,recorded_at_ms,payload_json FROM change_history_events WHERE event_id=?1", [&summary.event_id], |r| Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?,r.get(5)?,r.get(6)?,r.get(7)?,r.get(8)?))).optional().map_err(error)?;
    let current = (
        summary.project_id.as_str().to_string(),
        summary.change_id.as_str().to_string(),
        sql_number(summary.sequence)?,
        summary.kind.clone(),
        i64::from(summary.schema_version),
        json(&summary.source)?,
        summary.occurred_at_ms.map(sql_number).transpose()?,
        sql_number(summary.recorded_at_ms)?,
        json(data)?,
    );
    if let Some(prior) = prior {
        return if prior == current {
            Ok(())
        } else {
            Err(error(
                "History event identity conflicts with stored content",
            ))
        };
    }
    db.execute(
        "INSERT INTO change_history_events VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
        rusqlite::params![
            summary.event_id,
            current.1,
            current.0,
            current.2,
            current.3,
            current.4,
            current.5,
            current.6,
            current.7,
            current.8
        ],
    )
    .map_err(error)?;
    read_projection::maintain(db, summary, data)
}

pub fn import_fact(
    db: &Connection,
    project: &ProjectId,
    change: &ChangeId,
    source_id: &str,
    fact: &HistoryFact,
) -> Result<HistorySummary, AuthorityError> {
    transaction_required(db)?;
    identity(db, project, change)?;
    if source_id.is_empty() {
        return Err(error(
            "History import requires a nonempty original source identity",
        ));
    }
    validate_fact(project, change, fact)?;
    let raw = json(fact)?;
    let prior: Option<(String, String)> = db
        .query_row(
            "SELECT event_id,fact_json FROM change_history_imports WHERE source_id=?1",
            [source_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(error)?;
    if let Some((event, prior)) = prior {
        if prior != raw {
            return Err(error("Imported history source changed"));
        }
        return query::summary_by_id(db, project, change, &event);
    }
    ensure_stream(db, project, change, false)?;
    let summary = insert(db, project, change, fact, now_ms()?)?;
    db.execute(
        "INSERT INTO change_history_imports VALUES (?1,?2,?3)",
        (source_id, &summary.event_id, raw),
    )
    .map_err(error)?;
    Ok(summary)
}

pub fn delete(
    db: &Connection,
    project: &ProjectId,
    change: &ChangeId,
    request_key: &str,
    occurred_at_ms: Option<u64>,
) -> Result<HistorySummary, AuthorityError> {
    transaction_required(db)?;
    if identity(db, project, change)? != "Cancelled" {
        return Err(error("History Delete requires the final Cancelled object"));
    }
    if request_key.is_empty() {
        return Err(error(
            "History Delete requires the original cleanup request",
        ));
    }
    let existing: Option<(String,String)> = db.query_row("SELECT event_id,payload_json FROM change_history_events WHERE change_id=?1 AND kind='changeDeleted'", [change.as_str()], |r| Ok((r.get(0)?,r.get(1)?))).optional().map_err(error)?;
    if let Some((event, payload)) = existing {
        match serde_json::from_str::<HistoryData>(&payload).map_err(error)? {
            HistoryData::ChangeDeleted {
                request_key: original,
            } if original == request_key => {
                return query::summary_by_id(db, project, change, &event);
            }
            _ => return Err(error("History has a different completed Delete request")),
        }
    }
    ensure_stream(db, project, change, false)?;
    db.execute(
        "DELETE FROM change_history_nodes WHERE change_id=?1",
        [change.as_str()],
    )
    .map_err(error)?;
    db.execute("DELETE FROM change_history_imports WHERE event_id IN (SELECT event_id FROM change_history_events WHERE change_id=?1)", [change.as_str()]).map_err(error)?;
    db.execute(
        "DELETE FROM change_history_events WHERE change_id=?1",
        [change.as_str()],
    )
    .map_err(error)?;
    db.execute("UPDATE change_history_streams SET history_version=history_version+1,complete_from_sequence=last_sequence+1,has_earlier_gap=1 WHERE change_id=?1", [change.as_str()]).map_err(error)?;
    insert(
        db,
        project,
        change,
        &HistoryFact {
            source: HistorySource::Cleanup {
                request_key: request_key.into(),
            },
            occurred_at_ms,
            data: HistoryData::ChangeDeleted {
                request_key: request_key.into(),
            },
        },
        now_ms()?,
    )
}

pub fn remove(
    db: &Connection,
    project: &ProjectId,
    change: &ChangeId,
) -> Result<(), AuthorityError> {
    transaction_required(db)?;
    let owner: Option<String> = db
        .query_row(
            "SELECT project_id FROM change_history_streams WHERE change_id=?1",
            [change.as_str()],
            |r| r.get(0),
        )
        .optional()
        .map_err(error)?;
    if owner.as_deref().is_some_and(|p| p != project.as_str()) {
        return Err(AuthorityError::ProjectMismatch);
    }
    db.execute(
        "DELETE FROM change_history_nodes WHERE change_id=?1",
        [change.as_str()],
    )
    .map_err(error)?;
    db.execute("DELETE FROM change_history_imports WHERE event_id IN (SELECT event_id FROM change_history_events WHERE change_id=?1)", [change.as_str()]).map_err(error)?;
    db.execute(
        "DELETE FROM change_history_events WHERE change_id=?1",
        [change.as_str()],
    )
    .map_err(error)?;
    db.execute(
        "DELETE FROM change_history_streams WHERE change_id=?1",
        [change.as_str()],
    )
    .map_err(error)?;
    Ok(())
}

fn validate_fact(
    project: &ProjectId,
    change: &ChangeId,
    fact: &HistoryFact,
) -> Result<(), AuthorityError> {
    use HistoryData as D;
    use HistorySource as S;
    let valid = match (&fact.source, &fact.data) {
        (
            S::Change { .. },
            D::ImportedNote { .. }
            | D::ImportedBaseline { .. }
            | D::ChangeCreated { .. }
            | D::DraftUpdated { .. }
            | D::DefinitionConfirmed { .. }
            | D::DefinitionRevisionRecorded { .. }
            | D::ChangeStageChanged { .. }
            | D::ExecutionStateChanged { .. }
            | D::ProofApplicabilityChanged { .. },
        ) => true,
        (
            S::Attempt { attempt_id },
            D::AttemptAllocated { attempt }
            | D::AttemptBound { attempt }
            | D::AttemptFailed { attempt }
            | D::AttemptRetired { attempt },
        ) => {
            attempt_id == &attempt.id
                && project == &attempt.project_id
                && change == &attempt.change_id
        }
        (S::Action { .. }, D::ActionStarted { .. } | D::ActionStepRecorded { .. }) => true,
        (
            S::Action {
                execution_id,
                revision,
            },
            D::ActionObservationPreserved { execution },
        ) => {
            execution_id == &execution.id
                && *revision > execution.revision
                && project == &execution.project_id
                && execution.change_id.as_ref() == Some(change)
                && execution.kind == crate::action::ActionKey::DefineChange
                && execution.validate().is_ok()
        }
        (
            S::Action {
                execution_id,
                revision,
            },
            D::ActionSettled { receipt },
        ) => {
            execution_id == &receipt.action_execution_id
                && revision == &receipt.revision
                && project == &receipt.project_id
                && receipt.change_id.as_ref() == Some(change)
        }
        (
            S::Action {
                execution_id: id, ..
            },
            D::HumanAttentionRaised { execution_id, .. },
        ) => id == execution_id,
        (
            S::Change {
                command_id: Some(id),
                ..
            },
            D::HumanDecisionRecorded { command_id, .. },
        ) => id == command_id,
        (
            S::Review {
                revision,
                candidate_basis,
                ..
            },
            D::ReviewSaved { review, .. },
        ) => revision == &review.revision && candidate_basis == &review.candidate_basis,
        (S::Evidence { evidence_id }, D::EvidenceRecorded { record }) => {
            evidence_id == &record.id
                && project == &record.project_id
                && change == &record.change_id
        }
        (S::Evidence { evidence_id }, D::EvidenceAdmitted { binding }) => {
            evidence_id == &binding.evidence_id
        }
        (
            S::EvidenceReview {
                session_id,
                execution_id,
            },
            D::EvidenceReviewRecorded { review },
        ) => {
            session_id == &review.session_id
                && execution_id == &review.execution_id
                && project == &review.input.project_id
                && change == &review.input.change_id
        }
        (S::Candidate { candidate_id }, D::CandidateSealed { record }) => {
            candidate_id == &record.id
                && project == &record.project_id
                && change == &record.change_id
        }
        (
            S::Gate {
                execution_id,
                material_basis,
                configuration_basis,
            },
            D::GateResultRecorded { result },
        ) => {
            execution_id == &result.action_execution_id
                && material_basis == &result.material_basis
                && configuration_basis == &result.configuration_basis
                && project == &result.project_id
                && change == &result.change_id
        }
        (S::Effect { .. }, D::EffectPrepared { .. } | D::EffectSettled { .. }) => true,
        (
            S::Accept { .. },
            D::AcceptRequested { .. } | D::AcceptStepRecorded { .. } | D::AcceptSettled { .. },
        ) => true,
        (
            S::Cleanup { .. },
            D::CleanupRequested { .. } | D::CleanupStepRecorded { .. } | D::CleanupFailed { .. },
        ) => true,
        _ => false,
    };
    if !valid {
        return Err(error(
            "History fact source or ownership does not match its typed content",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod collision_tests;
