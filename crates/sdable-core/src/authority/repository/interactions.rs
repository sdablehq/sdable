use super::*;
use crate::{
    action::ActionStore, error::ErrorInput, session::SessionStore, work_round::RoundStore,
};

impl AuthorityRepository {
    pub fn update_change_with_sessions<T>(
        &mut self,
        project: &ProjectId,
        change: &ChangeId,
        commands: &[CommandId],
        previous_sessions: &SessionStore,
        update: impl FnOnce(&mut AuthorityStore, &mut SessionStore) -> Result<T, ErrorInput>,
    ) -> Result<(T, SessionStore), ErrorInput> {
        let mut transaction = self
            .begin_change(project, change, commands, &[])
            .map_err(ErrorInput::source)?;
        let mut next = previous_sessions.clone();
        let result = update(&mut transaction, &mut next)?;
        next.persist_owned_project_delta_in(&transaction.tx, project, previous_sessions)
            .map_err(ErrorInput::source)?;
        transaction.commit().map_err(ErrorInput::from)?;
        Ok((result, next))
    }
}

impl AuthorityTransaction<'_> {
    pub fn stop_change(
        &mut self,
        project: &ProjectId,
        change: &ChangeId,
        command: CommandId,
        revision: Revision,
    ) -> Result<(ChangeRecord, Vec<String>), AuthorityError> {
        let at = self.after.command_time_ms()?;
        let result = self.after.stop_change(project, change, command, revision)?;
        let changed_rounds = self.edit_domains(
            change,
            |_, (actions, rounds): &mut (ActionStore, RoundStore)| {
                let mut changed_rounds = actions.cancel_submissions(rounds, project, change, None, at)?;
                for round in rounds.rounds.values_mut() {
                    if &round.change_id == change && round.is_open() {
                        round.close(crate::work_round::WorkRoundOutcome::Stopped, at);
                        changed_rounds.push(round.round_id.clone());
                    }
                }
                Ok(changed_rounds)
            },
        )
        .map_err(error)?;
        crate::work_storage::save_workflow_control(
            &self.tx,
            project,
            &crate::work_round::WorkflowControl::paused(change.clone(), "humanStopped", at),
        )
        .map_err(error)?;
        Ok((result, changed_rounds))
    }
}
impl AuthorityRepository {
    pub fn cancel_session_submissions(
        &mut self,
        project: &ProjectId,
        change: &ChangeId,
        source: &crate::session::SessionId,
        at: u64,
    ) -> Result<Vec<String>, ErrorInput> {
        self.edit_change_domains(
            project,
            change,
            &[],
            &[],
            |_, (actions, rounds): &mut (ActionStore, RoundStore)| {
                actions.cancel_submissions(rounds, project, change, Some(source), at)
            },
        )
    }
}
