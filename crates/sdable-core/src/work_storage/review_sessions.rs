use super::*;
use crate::{
    authority::AttemptId,
    evidence::review::{ReviewResultStatus, review_result_status},
    session::SessionId,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewSessionSummary {
    pub session_id: SessionId,
    pub change_id: ChangeId,
    pub attempt_id: AttemptId,
    pub ready_request_id: Option<String>,
    pub requester_session_id: Option<SessionId>,
    pub request_created_at_ms: Option<u64>,
    pub status: ReviewResultStatus,
    pub codebase_approved: Option<bool>,
    pub policy_digest: String,
    pub material_basis: String,
}

const REVIEW_SUMMARY_LIMIT: i64 = 50;

pub(crate) fn read(db: &Connection) -> Result<Vec<ReviewSessionSummary>, ErrorInput> {
    read_selected(db, None)
}

pub(crate) fn read_for_sessions(
    db: &Connection,
    ids: &[SessionId],
) -> Result<Vec<ReviewSessionSummary>, ErrorInput> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    read_selected(
        db,
        Some(serde_json::to_string(ids).map_err(ErrorInput::source)?),
    )
}

fn read_selected(
    db: &Connection,
    ids: Option<String>,
) -> Result<Vec<ReviewSessionSummary>, ErrorInput> {
    let selection = if ids.is_some() {
        " AND review.id IN (SELECT value FROM json_each(?2))"
    } else {
        ""
    };
    let mut statement = db
        .prepare(&format!(
            "SELECT review.id, review.change_id,
                json_extract(review.record_json, '$.input.attemptId'),
                request.id,
                json_extract(request.record_json, '$.requesterSessionId'),
                json_extract(request.record_json, '$.createdAtMs'),
                json_type(review.record_json, '$.failure') = 'text',
                json_extract(review.record_json, '$.result.codebase.approved'),
                json_type(review.record_json, '$.verdicts') = 'array',
                json_extract(review.record_json, '$.policyDigest'),
                json_extract(review.record_json, '$.input.materialBasis')
         FROM work_reviews AS review
         LEFT JOIN work_round_submissions AS request
           ON request.change_id = review.change_id
          AND request.action_id = review.action_id
          AND request.id = json_extract(review.record_json, '$.readyRequestId')
         WHERE 1{selection}
         ORDER BY json_extract(request.record_json, '$.createdAtMs') DESC, review.id ASC
         LIMIT ?1"
        ))
        .map_err(ErrorInput::source)?;
    let mut parameters: Vec<&dyn rusqlite::ToSql> = vec![&REVIEW_SUMMARY_LIMIT];
    if let Some(ids) = &ids {
        parameters.push(ids);
    }
    statement
        .query_map(parameters.as_slice(), |row| {
            let failure: bool = row.get(6)?;
            let codebase_approved: Option<bool> = row.get(7)?;
            let has_historical_verdicts: bool = row.get(8)?;
            Ok(ReviewSessionSummary {
                session_id: SessionId::from(row.get::<_, String>(0)?),
                change_id: ChangeId::from(row.get::<_, String>(1)?),
                attempt_id: AttemptId::from(row.get::<_, String>(2)?),
                ready_request_id: row.get(3)?,
                requester_session_id: row.get::<_, Option<String>>(4)?.map(SessionId::from),
                request_created_at_ms: row
                    .get::<_, Option<i64>>(5)?
                    .map(u64::try_from)
                    .transpose()
                    .map_err(|error| {
                        rusqlite::Error::FromSqlConversionFailure(
                            5,
                            rusqlite::types::Type::Integer,
                            Box::new(error),
                        )
                    })?,
                status: review_result_status(codebase_approved, failure, has_historical_verdicts),
                codebase_approved,
                policy_digest: row.get(9)?,
                material_basis: row.get(10)?,
            })
        })
        .map_err(ErrorInput::source)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(ErrorInput::source)
}

#[cfg(test)]
mod tests;
