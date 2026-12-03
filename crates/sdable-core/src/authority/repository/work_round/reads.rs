use super::*;

impl AuthorityRepository {
    pub fn latest_work_round(
        &self,
        project: &ProjectId,
        change: &ChangeId,
        attempt: &AttemptId,
    ) -> Result<Option<WorkRound>, ErrorInput> {
        self.verify_project_owner(project)?;
        let record: Option<String> = self.db.query_row(
            "SELECT record_json FROM work_rounds WHERE change_id=?1 AND attempt_id=?2 ORDER BY round_ordinal DESC,id DESC LIMIT 1",
            (change.as_str(), attempt.as_str()), |row| row.get(0),
        ).optional()?;
        record
            .map(|json| serde_json::from_str(&json).map_err(ErrorInput::from))
            .transpose()
    }

    pub fn worker_result_handed_off(
        &self,
        project: &ProjectId,
        change: &ChangeId,
        attempt: &AttemptId,
        worker: &SessionId,
        source_turn: &TurnId,
        source_started_at_ms: u64,
    ) -> Result<bool, ErrorInput> {
        self.verify_project_owner(project)?;
        let accepted = self
            .db
            .query_row(
                "SELECT request.id IS NOT NULL
             FROM work_rounds r
             LEFT JOIN work_round_submissions request
               ON request.id=json_extract(r.record_json,'$.submissionId')
              AND request.change_id=r.change_id
              AND json_extract(request.record_json,'$.roundId')=r.id
              AND json_extract(request.record_json,'$.requesterSessionId')=r.session_id
             WHERE r.change_id=?1 AND r.attempt_id=?2 AND r.session_id=?3
               AND (json_extract(request.record_json,'$.requesterTurnId')=?4
                    OR (json_extract(r.record_json,'$.createdAtMs')<=?5
                        AND COALESCE(json_extract(r.record_json,'$.closedAtMs'),?5)>=?5))
             ORDER BY (json_extract(request.record_json,'$.requesterTurnId') IS ?4) DESC,
                      r.round_ordinal DESC LIMIT 1",
                (
                    change.as_str(),
                    attempt.as_str(),
                    worker.as_str(),
                    source_turn.as_str(),
                    i64::try_from(source_started_at_ms).map_err(ErrorInput::source)?,
                ),
                |row| row.get::<_, bool>(0),
            )
            .optional()?;
        Ok(accepted.unwrap_or(false))
    }

    pub fn pending_worker_handoff(
        &self,
        project: &ProjectId,
        round: &WorkRound,
    ) -> Result<Option<(WorkRound, RoundHandoff)>, ErrorInput> {
        self.verify_project_owner(project)?;
        let record: Option<(String, String)> = self.db.query_row(
            "SELECT r.record_json,h.record_json FROM work_round_handoffs h JOIN work_rounds r ON r.id=json_extract(h.record_json,'$.roundId') WHERE h.change_id=?1 AND r.change_id=?1 AND r.attempt_id=?2 AND r.round_ordinal<?3 AND json_extract(h.record_json,'$.delivered')=0 ORDER BY json_extract(h.record_json,'$.createdAtMs') DESC,h.id DESC LIMIT 1",
            (round.change_id.as_str(), round.attempt_id.as_str(), round.ordinal), |row| Ok((row.get(0)?, row.get(1)?)),
        ).optional()?;
        record
            .map(|(source, handoff)| {
                Ok((
                    serde_json::from_str(&source)?,
                    serde_json::from_str(&handoff)?,
                ))
            })
            .transpose()
    }
}
