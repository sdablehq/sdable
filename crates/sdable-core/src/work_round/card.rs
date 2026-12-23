use crate::authority::{HUMAN_DECISION_WAIT_SQL, HumanDecisionWait};
use crate::{
    ProjectId,
    authority::{ChangeId, Revision},
    authority_storage::AuthorityRepository,
    error::ErrorInput,
    session::SessionId,
    work_storage::round_blockers::PENDING_SUMMARY_SQL,
};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkRoundCardStatus {
    pub playing: bool,
    pub working: bool,
    pub awaiting_human: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub executor_wait: Option<super::WorkRoundExecutorWait>,
    pub pending_blockers: Option<super::PendingWorkRoundBlockers>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkRoundCardObservation {
    pub change_revision: Revision,
    pub status: WorkRoundCardStatus,
}

impl AuthorityRepository {
    pub fn work_round_card_statuses(
        &self,
        project: &ProjectId,
        changes: &[ChangeId],
        role_filter: impl Fn(&SessionId) -> bool,
        working: impl Fn(&SessionId) -> bool,
        current_role_required: bool,
    ) -> Result<BTreeMap<ChangeId, WorkRoundCardStatus>, ErrorInput> {
        self.read_work_round_card_facts(
            project,
            changes,
            role_filter,
            working,
            current_role_required,
            |_, _, status| status,
        )
    }

    pub fn work_round_card_observations(
        &self,
        project: &ProjectId,
        changes: &[ChangeId],
        role_filter: impl Fn(&SessionId) -> bool,
        working: impl Fn(&SessionId) -> bool,
        current_role_required: bool,
    ) -> Result<
        BTreeMap<ChangeId, (WorkRoundCardObservation, Option<WorkRoundActivityScope>)>,
        ErrorInput,
    > {
        self.read_work_round_card_facts(
            project,
            changes,
            role_filter,
            working,
            current_role_required,
            |change_revision, scope, status| {
                (
                    WorkRoundCardObservation {
                        change_revision,
                        status,
                    },
                    scope,
                )
            },
        )
    }

    fn read_work_round_card_facts<T>(
        &self,
        project: &ProjectId,
        changes: &[ChangeId],
        role_filter: impl Fn(&SessionId) -> bool,
        working: impl Fn(&SessionId) -> bool,
        current_role_required: bool,
        project_status: impl Fn(Revision, Option<WorkRoundActivityScope>, WorkRoundCardStatus) -> T,
    ) -> Result<BTreeMap<ChangeId, T>, ErrorInput> {
        if changes.is_empty() {
            return Ok(BTreeMap::new());
        }
        self.verify_project_owner(project)?;
        let marks = vec!["?"; changes.len()].join(",");
        let mut statement = self.db.prepare(&format!(
            "SELECT c.id, c.revision, COALESCE(w.playing, 1), COALESCE(r.review_session_id, r.session_id),
                    {PENDING_SUMMARY_SQL}, r.id, {HUMAN_DECISION_WAIT_SQL}, CASE WHEN w.playing THEN w.reason END
             FROM changes c
             LEFT JOIN work_round_workflows w ON w.change_id=c.id
             LEFT JOIN work_rounds r ON r.id=(
                 SELECT a.id FROM work_rounds a
                 WHERE a.change_id=c.id
                   AND a.attempt_id=c.current_attempt_id AND a.round_outcome IS NULL
                 ORDER BY a.round_ordinal DESC, a.id DESC LIMIT 1
             )
             WHERE c.stage='Running' AND c.id IN ({marks})"
        ))?;
        let mut rows = statement.query(rusqlite::params_from_iter(
            changes.iter().map(ChangeId::as_str),
        ))?;
        let mut statuses = BTreeMap::new();
        while let Some(row) = rows.next()? {
            let role = row.get::<_, Option<String>>(3)?.map(SessionId::from);
            if current_role_required && !role.as_ref().is_some_and(&role_filter) {
                continue;
            }
            let pending_blockers = row
                .get::<_, Option<String>>(4)?
                .map(|record| serde_json::from_str(&record))
                .transpose()?;
            let round_id = row.get::<_, Option<String>>(5)?;
            let waiting: HumanDecisionWait = serde_json::from_str(&row.get::<_, String>(6)?)?;
            let scope =
                round_id
                    .zip(role.clone())
                    .map(|(round_id, session_id)| WorkRoundActivityScope {
                        round_id,
                        session_id,
                    });
            statuses.insert(
                ChangeId::from(row.get::<_, String>(0)?),
                project_status(
                    u64::try_from(row.get::<_, i64>(1)?).map_err(ErrorInput::source)?,
                    scope,
                    WorkRoundCardStatus {
                        playing: row.get(2)?,
                        working: role.as_ref().is_some_and(&working),
                        awaiting_human: waiting.is_waiting(),
                        executor_wait: row
                            .get::<_, Option<String>>(7)?
                            .as_deref()
                            .and_then(super::WorkRoundExecutorWait::from_reason),
                        pending_blockers,
                    },
                ),
            );
        }
        Ok(statuses)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkRoundActivityScope {
    pub round_id: String,
    pub session_id: SessionId,
}

#[cfg(test)]
mod tests;
