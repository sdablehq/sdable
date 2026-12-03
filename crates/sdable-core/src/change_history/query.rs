use super::*;
use crate::authority_storage::AuthorityRepository;

pub(super) const SUMMARY_COLUMNS: &str = "event_id,project_id,change_id,sequence,kind,schema_version,source_json,occurred_at_ms,recorded_at_ms";
type RawSummary = (
    String,
    String,
    String,
    u64,
    String,
    u32,
    String,
    Option<u64>,
    u64,
);
pub(super) fn number(row: &rusqlite::Row<'_>, index: usize) -> rusqlite::Result<u64> {
    let value: i64 = row.get(index)?;
    u64::try_from(value).map_err(|_| rusqlite::Error::IntegralValueOutOfRange(index, value))
}
pub(super) fn optional_number(
    row: &rusqlite::Row<'_>,
    index: usize,
) -> rusqlite::Result<Option<u64>> {
    let value: Option<i64> = row.get(index)?;
    value
        .map(|value| {
            u64::try_from(value).map_err(|_| rusqlite::Error::IntegralValueOutOfRange(index, value))
        })
        .transpose()
}
pub(super) fn row(r: &rusqlite::Row<'_>) -> rusqlite::Result<RawSummary> {
    Ok((
        r.get(0)?,
        r.get(1)?,
        r.get(2)?,
        number(r, 3)?,
        r.get(4)?,
        r.get(5)?,
        r.get(6)?,
        optional_number(r, 7)?,
        number(r, 8)?,
    ))
}
pub(super) fn row_payload(r: &rusqlite::Row<'_>) -> rusqlite::Result<(RawSummary, String)> {
    Ok((row(r)?, r.get(9)?))
}
pub(super) fn decode_payload(raw: (RawSummary, String)) -> Result<HistorySummary, AuthorityError> {
    let summary = decode(raw.0)?;
    let data = event_data(&summary, &raw.1)?;
    if data.kind() != summary.kind {
        return Err(AuthorityError::ContentDecode(format!(
            "History event kind disagrees: {}",
            summary.event_id
        )));
    }
    Ok(summary)
}
pub(super) fn decode(raw: RawSummary) -> Result<HistorySummary, AuthorityError> {
    Ok(HistorySummary {
        event_id: raw.0,
        project_id: ProjectId::from(raw.1),
        change_id: ChangeId::from(raw.2),
        sequence: raw.3,
        kind: raw.4,
        schema_version: raw.5,
        source: serde_json::from_str(&raw.6).map_err(error)?,
        occurred_at_ms: raw.7,
        recorded_at_ms: raw.8,
    })
}
fn event_data(summary: &HistorySummary, raw: &str) -> Result<HistoryData, AuthorityError> {
    if summary.schema_version != SCHEMA_VERSION {
        return Err(AuthorityError::ContentDecode(format!(
            "Unsupported history schema {} for event {}",
            summary.schema_version, summary.event_id
        )));
    }
    serde_json::from_str(raw).map_err(|cause| {
        AuthorityError::ContentDecode(format!("Unreadable history event {}", summary.event_id))
            .with_cause(cause)
    })
}

pub fn query(
    db: &Connection,
    project: &ProjectId,
    change: &ChangeId,
    input: &HistoryQuery,
) -> Result<HistoryPage, AuthorityError> {
    if db.is_autocommit() {
        let tx = db.unchecked_transaction().map_err(error)?;
        let result = query_snapshot(&tx, project, change, input)?;
        tx.commit().map_err(error)?;
        return Ok(result);
    }
    query_snapshot(db, project, change, input)
}
fn query_snapshot(
    db: &Connection,
    project: &ProjectId,
    change: &ChangeId,
    input: &HistoryQuery,
) -> Result<HistoryPage, AuthorityError> {
    if !(1..=MAX_PAGE_SIZE).contains(&input.limit) {
        return Err(error("History page size must be between 1 and 100"));
    }
    let (meta, first_visible) = paging::metadata(
        db,
        project,
        change,
        input.cursor.as_ref().map(|c| c.history_version),
    )?;
    if let Some(cursor) = &input.cursor {
        if &cursor.project_id != project || &cursor.change_id != change {
            return Err(AuthorityError::ProjectMismatch);
        }
    }
    let history_version = meta.history_version;
    let after = input.cursor.as_ref().map(|c| c.after_sequence).unwrap_or(0);
    let mut statement=db.prepare(&format!("SELECT {SUMMARY_COLUMNS},payload_json FROM change_history_events WHERE project_id=?1 AND change_id=?2 AND sequence>?3 ORDER BY sequence LIMIT ?4")).map_err(error)?;
    let mut items = statement
        .query_map(
            (
                project.as_str(),
                change.as_str(),
                sql_number(after.max(first_visible - 1))?,
                input.limit + 1,
            ),
            row_payload,
        )
        .map_err(error)?
        .map(|v| decode_payload(v.map_err(error)?))
        .collect::<Result<Vec<_>, AuthorityError>>()?;
    let more = items.len() > input.limit as usize;
    items.truncate(input.limit as usize);
    let next_cursor = if more {
        items.last().map(|last| HistoryCursor {
            project_id: project.clone(),
            change_id: change.clone(),
            history_version,
            after_sequence: last.sequence,
        })
    } else {
        None
    };
    Ok(HistoryPage {
        project_id: project.clone(),
        change_id: change.clone(),
        history_version,
        complete_from_sequence: meta.complete_from_sequence,
        has_earlier_gap: meta.has_earlier_gap,
        observed_last_sequence: meta.observed_last_sequence,
        has_raw_events: meta.has_raw_events,
        end_cursor: items
            .last()
            .map(|last| HistoryCursor {
                project_id: project.clone(),
                change_id: change.clone(),
                history_version,
                after_sequence: last.sequence,
            })
            .or_else(|| input.cursor.clone()),
        items,
        next_cursor,
        current_revision: meta.current_revision,
        current_definition_revision: meta.current_definition_revision,
        current_candidate_basis: meta.current_candidate_basis,
    })
}

pub(super) fn summary_by_id(
    db: &Connection,
    project: &ProjectId,
    change: &ChangeId,
    event: &str,
) -> Result<HistorySummary, AuthorityError> {
    let raw=db.query_row(&format!("SELECT {SUMMARY_COLUMNS} FROM change_history_events WHERE event_id=?1 AND project_id=?2 AND change_id=?3"),(event,project.as_str(),change.as_str()),row).optional().map_err(error)?.ok_or_else(||error("History event is missing from the requested Change"))?;
    decode(raw)
}

pub fn detail(
    db: &Connection,
    project: &ProjectId,
    change: &ChangeId,
    event: &str,
    history_version: u64,
) -> Result<HistoryEvent, AuthorityError> {
    if db.is_autocommit() {
        let tx = db.unchecked_transaction().map_err(error)?;
        let result = detail_snapshot(&tx, project, change, event, history_version)?;
        tx.commit().map_err(error)?;
        return Ok(result);
    }
    detail_snapshot(db, project, change, event, history_version)
}
fn detail_snapshot(
    db: &Connection,
    project: &ProjectId,
    change: &ChangeId,
    event: &str,
    history_version: u64,
) -> Result<HistoryEvent, AuthorityError> {
    identity(db, project, change)?;
    let stream = stream::read(db, project, change, Some(history_version))?;
    let (summary, raw) = db
        .query_row(
            &format!(
                "SELECT {SUMMARY_COLUMNS},payload_json FROM change_history_events
                  WHERE event_id=?1 AND project_id=?2 AND change_id=?3 AND sequence>=?4"
            ),
            (
                event,
                project.as_str(),
                change.as_str(),
                sql_number(stream.first_visible)?,
            ),
            row_payload,
        )
        .optional()
        .map_err(error)?
        .ok_or_else(|| error("History event is missing from the requested Change"))?;
    let summary = decode(summary)?;
    let data = event_data(&summary, &raw)?;
    if data.kind() != summary.kind {
        return Err(error("History event kind and payload disagree"));
    }
    if let HistoryData::EvidenceRecorded { record } = &data {
        let actual = crate::evidence::resources::content_hash(record.kind, &record.content)
            .map_err(|reason| {
                error(crate::error::ErrorInput::message(format!(
                    "Unreadable history material {event}: {reason}"
                )))
            })?;
        if actual != record.content_hash {
            return Err(error(crate::error::ErrorInput::message(format!(
                "History material digest mismatch for event {event}"
            ))));
        }
    }
    let applicability = applicability(db, change, &summary, &data)?;
    Ok(HistoryEvent {
        history_version,
        summary,
        data,
        applicability,
    })
}

fn applicability(
    db: &Connection,
    change: &ChangeId,
    summary: &HistorySummary,
    data: &HistoryData,
) -> Result<HistoryApplicability, AuthorityError> {
    use HistoryApplicability as A;
    let (current_definition, current_candidate): (Option<u64>, Option<String>) = db.query_row(
        "SELECT json_extract(frozen_definition_json,'$.revision'),candidate_basis FROM changes WHERE id=?1",
        [change.as_str()],
        |row| Ok((optional_number(row, 0)?, row.get(1)?)),
    ).map_err(error)?;
    match data {
        HistoryData::ActionObservationPreserved { .. } => Ok(A::Historical),
        HistoryData::DefinitionConfirmed { content } => {
            Ok(if Some(content.frozen.revision) == current_definition {
                A::Current
            } else {
                A::Historical
            })
        }
        HistoryData::ReviewSaved { review, .. } => {
            if current_candidate.as_deref() != Some(review.candidate_basis.as_str()) {
                return Ok(A::Historical);
            }
            let current: bool = db.query_row(
                "SELECT EXISTS(SELECT 1 FROM change_reviews WHERE change_id=?1 AND kind='draft' AND candidate_basis=?2 AND revision=?3 AND comments_json=?4)",
                (change.as_str(), review.candidate_basis.as_str(), sql_number(review.revision)?, json(&review.comments)?),
                |row| row.get(0),
            ).map_err(error)?;
            Ok(if current { A::Current } else { A::Historical })
        }
        HistoryData::HumanDecisionRecorded {
            definition_revision,
            ..
        } => {
            if *definition_revision != current_definition {
                return Ok(A::Historical);
            }
            let superseded: bool = db.query_row(
                "SELECT EXISTS(SELECT 1 FROM change_history_events WHERE change_id=?1 AND sequence>?2 AND kind IN ('humanDecisionRecorded','actionStarted'))",
                (change.as_str(), sql_number(summary.sequence)?), |row| row.get(0),
            ).map_err(error)?;
            Ok(if superseded {
                A::Historical
            } else {
                A::Unknown
            })
        }
        HistoryData::CandidateSealed { record } => Ok(
            if current_candidate.as_deref() == Some(record.candidate_basis.as_str()) {
                A::Unknown
            } else {
                A::Historical
            },
        ),
        HistoryData::EvidenceRecorded { .. }
        | HistoryData::EvidenceAdmitted { .. }
        | HistoryData::EvidenceReviewRecorded { .. }
        | HistoryData::GateResultRecorded { .. }
        | HistoryData::ProofApplicabilityChanged { .. } => Ok(A::Unknown),
        _ => Ok(A::NotApplicable),
    }
}

impl AuthorityRepository {
    pub fn change_history(
        &self,
        project: &ProjectId,
        change: &ChangeId,
        input: &HistoryQuery,
    ) -> Result<HistoryPage, AuthorityError> {
        query(&self.db, project, change, input)
    }
    pub fn change_history_detail(
        &self,
        project: &ProjectId,
        change: &ChangeId,
        event: &str,
        history_version: u64,
    ) -> Result<HistoryEvent, AuthorityError> {
        detail(&self.db, project, change, event, history_version)
    }
}
