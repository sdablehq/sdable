use super::projection::decode;
use super::*;
use crate::authority::Stage;
use rusqlite::OptionalExtension;

const ELIGIBLE_STAGES: [Stage; 2] = [Stage::Running, Stage::Ready];

fn adoption_rejection(message: impl Into<ErrorInput>) -> AuthorityError {
    error(message)
}

impl OrchestrationRepository<'_> {
    pub fn adopt_orchestration_change(
        &mut self,
        project: &ProjectId,
        change: &ChangeId,
        command: &str,
        adopted_at_ms: u64,
    ) -> Result<OrchestrationSubscription, AuthorityError> {
        self.mutate_orchestration(project, Scope::Project, |db, state| {
            let current: crate::authority::ChangeRecord = serde_json::from_value(
                crate::authority_storage::read::project_change(db, change.as_str())?
                    .ok_or_else(|| AuthorityError::ChangeNotFound(change.clone()))?,
            )
            .map_err(error)?;
            if current.project_id != *project {
                return Err(AuthorityError::ProjectMismatch);
            }
            if !ELIGIBLE_STAGES.contains(&current.stage) {
                return Err(adoption_rejection(
                    "Only a non-terminal, non-Draft Change can be adopted",
                ));
            }
            if let Some(existing) = state
                .subscriptions
                .iter()
                .find(|subscription| subscription.change_id == *change && subscription.current())
                .cloned()
            {
                return Ok(existing);
            }
            let initiative_member = db.query_row(
                "SELECT EXISTS(SELECT 1 FROM initiative_membership WHERE change_id=?1)",
                [change.as_str()],
                |row| row.get::<_, bool>(0),
            ).map_err(error)?;
            if initiative_member {
                return Err(adoption_rejection("An active initiative member cannot be adopted separately"));
            }
            if state.backpressure {
                return Err(adoption_rejection("Orchestration backpressure is active"));
            }
            if state.work_count() >= state.configuration.work_limit as usize {
                return Err(adoption_rejection(ErrorInput::message(format!(
                    "No work capacity: occupied {}/{}",
                    state.work_count(),
                    state.configuration.work_limit
                ))));
            }
            let previous_subscription_id: Option<String> = db
                .query_row(
                    "SELECT id FROM orchestration_subscriptions
                     WHERE project_id=?1 AND change_id=?2 ORDER BY rowid DESC LIMIT 1",
                    (project.as_str(), change.as_str()),
                    |row| row.get(0),
                )
                .optional()
                .map_err(error)?;
            let subscription = OrchestrationSubscription {
                id: command.into(),
                project_id: project.clone(),
                change_id: change.clone(),
                source: OrchestrationSource::manual_adoption(
                    command.into(),
                    adopted_at_ms,
                    previous_subscription_id,
                ),
                group: Group::Work,
                waiting_reason: None,
                acceptance_wait: None,
                active_operation_id: None,
                last_operation_id: None,
                continue_intents: Vec::new(),
                handed_over: false,
                settled_reason: None,
                auto_advance: crate::orchestration::AutoAdvance::default(),
            };
            state.subscriptions.push(subscription.clone());
            state.rebalance();
            Ok(subscription)
        })
    }

    pub fn orchestration_subscription_history(
        &self,
        project: &ProjectId,
        change: &ChangeId,
    ) -> Result<Vec<OrchestrationSubscription>, AuthorityError> {
        let mut statement = self
            .authority
            .db
            .prepare(
                "SELECT record_json FROM orchestration_subscriptions
                 WHERE project_id=?1 AND change_id=?2 ORDER BY rowid",
            )
            .map_err(error)?;
        statement
            .query_map((project.as_str(), change.as_str()), |row| {
                row.get::<_, String>(0)
            })
            .map_err(error)?
            .map(|row| decode(row.map_err(error)?))
            .collect()
    }
}
