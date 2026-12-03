use super::*;
use crate::{
    error::ErrorInput,
    evidence::review::ReviewResult,
    work_round::{SubmissionStatus, WorkRound},
};
use std::collections::BTreeMap;

#[derive(Clone)]
pub struct RoundSubmissionDisplay {
    pub status: SubmissionStatus,
    pub request_key: String,
    pub result_reason: Option<String>,
    pub created_at_ms: u64,
}

pub struct WorkRoundHistoryItem {
    pub round: WorkRound,
    pub submission: Option<RoundSubmissionDisplay>,
    pub review: Option<ReviewResult>,
    pub handoff_reason: Option<String>,
    pub handoff_delivered: Option<bool>,
}

pub struct WorkRoundHistory {
    pub active_round_id: Option<String>,
    pub items: Vec<WorkRoundHistoryItem>,
}

impl AuthorityRepository {
    pub fn work_round_history(
        &self,
        project: &ProjectId,
        change: &ChangeId,
        round_ids: Option<&[String]>,
    ) -> Result<WorkRoundHistory, ErrorInput> {
        self.with_read_snapshot(|repository| {
            let active_round_id = repository.current_work_round(project, change)?.map(|round| round.round_id);
            let requested = round_ids.map(|ids| {
                let ids = ids.iter().chain(active_round_id.iter()).collect::<Vec<_>>();
                serde_json::to_string(&ids)
            }).transpose()?;
            let (source, selection) = if requested.is_some() {
                ("(SELECT DISTINCT value FROM json_each(?2)) selected CROSS JOIN work_rounds r", "AND r.id=selected.value")
            } else {
                ("work_rounds r", "")
            };
            let mut statement = repository.db.prepare(&format!(
                "SELECT r.id,r.record_json FROM {source}
                 WHERE r.change_id=?1 {selection} ORDER BY r.round_ordinal,r.id",
            ))?;
            let mut rows = if let Some(requested) = requested.as_deref() {
                statement.query((change.as_str(), requested))?
            } else {
                statement.query([change.as_str()])?
            };
            let mut rounds = Vec::new();
            while let Some(row) = rows.next()? {
                let id: String = row.get(0)?;
                let round: WorkRound = serde_json::from_str(&row.get::<_, String>(1)?)?;
                if round.round_id != id || &round.change_id != change {
                    return Err("WorkRound history differs from its indexed identity".into());
                }
                rounds.push(round);
            }
            let submissions = linked_rows(
                &repository.db, change,
                rounds.iter().filter_map(|round| round.submission_id.as_deref()),
                "SELECT id,json_extract(record_json,'$.status'),json_extract(record_json,'$.requestKey'),
                        json_extract(record_json,'$.createdAtMs'),json_extract(record_json,'$.result.reason')
                 FROM work_round_submissions WHERE change_id=?1 AND id IN (SELECT value FROM json_each(?2))",
                |row| {
                    let status: String = row.get(1)?;
                    Ok(RoundSubmissionDisplay {
                        status: serde_json::from_value(Value::String(status))?,
                        request_key: row.get(2)?,
                        result_reason: row.get(4)?,
                        created_at_ms: u64::try_from(row.get::<_, i64>(3)?).map_err(ErrorInput::source)?,
                    })
                },
            )?;
            let reviews = linked_rows(
                &repository.db, change,
                rounds.iter().filter_map(|round| round.review_session_id.as_ref().map(crate::session::SessionId::as_str)),
                "SELECT id,json_extract(record_json,'$.result') FROM work_reviews
                 WHERE change_id=?1 AND json_type(record_json,'$.result')='object'
                   AND id IN (SELECT value FROM json_each(?2))",
                |row| Ok(serde_json::from_str::<ReviewResult>(&row.get::<_, String>(1)?)?),
            )?;
            let handoffs = linked_rows(
                &repository.db, change,
                rounds.iter().filter_map(|round| round.handoff_id.as_deref()),
                "SELECT id,json_extract(record_json,'$.reason'),json_extract(record_json,'$.delivered')
                 FROM work_round_handoffs WHERE change_id=?1 AND id IN (SELECT value FROM json_each(?2))",
                |row| Ok((row.get::<_, String>(1)?, row.get::<_, bool>(2)?)),
            )?;
            let items = rounds.into_iter().map(|round| {
                let submission = round.submission_id.as_ref().and_then(|id| submissions.get(id)).cloned();
                let review = round.review_session_id.as_ref().and_then(|id| reviews.get(id.as_str())).cloned();
                let handoff = round.handoff_id.as_ref().and_then(|id| handoffs.get(id));
                WorkRoundHistoryItem {
                    round,
                    submission,
                    review,
                    handoff_reason: handoff.map(|(reason, _)| reason.clone()),
                    handoff_delivered: handoff.map(|(_, delivered)| *delivered),
                }
            }).collect();
            Ok(WorkRoundHistory { active_round_id, items })
        })
    }
}

fn linked_rows<'a, T>(
    db: &Connection,
    change: &ChangeId,
    keys: impl Iterator<Item = &'a str>,
    query: &str,
    decode: impl Fn(&rusqlite::Row<'_>) -> Result<T, ErrorInput>,
) -> Result<BTreeMap<String, T>, ErrorInput> {
    let mut records = BTreeMap::new();
    let keys: Vec<_> = keys.collect();
    if keys.is_empty() {
        return Ok(records);
    }
    let keys = serde_json::to_string(&keys)?;
    let mut statement = db.prepare(query)?;
    let mut rows = statement.query((change.as_str(), keys.as_str()))?;
    while let Some(row) = rows.next()? {
        records.insert(row.get(0)?, decode(row)?);
    }
    Ok(records)
}
