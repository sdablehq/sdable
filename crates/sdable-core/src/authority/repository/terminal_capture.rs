use super::*;
use crate::{
    authority::AttemptId,
    error::ErrorInput,
    project_storage::{
        BeginWritePolicy,
        terminal_capture::{
            self, TerminalCaptureRegistration, find_by_capture, registrations_for_attempt,
            remove_for_capture,
        },
    },
};

impl AuthorityRepository {
    pub fn reserve_terminal_capture(
        &mut self,
        project: &ProjectId,
        attempt: &AttemptId,
        request_key: &str,
        workspace_id: &str,
        capture_id: &str,
    ) -> Result<TerminalCaptureRegistration, ErrorInput> {
        let tx = self.begin_project_write(project, BeginWritePolicy::ORDINARY)?;
        let registration =
            terminal_capture::reserve(&tx, attempt, request_key, workspace_id, capture_id)?;
        tx.commit().map_err(ErrorInput::source)?;
        Ok(registration)
    }

    pub fn mark_terminal_capture_ready(
        &mut self,
        project: &ProjectId,
        attempt: &AttemptId,
        request_key: &str,
    ) -> Result<(), ErrorInput> {
        let tx = self.begin_project_write(project, BeginWritePolicy::ORDINARY)?;
        terminal_capture::mark_ready(&tx, attempt, request_key)?;
        tx.commit().map_err(ErrorInput::source)
    }

    pub fn terminal_capture_by_id(
        &self,
        project: &ProjectId,
        attempt: &AttemptId,
        capture_id: &str,
    ) -> Result<Option<TerminalCaptureRegistration>, ErrorInput> {
        self.verify_project_owner(project)?;
        let tx = crate::project_storage::read_transaction(&self.db).map_err(ErrorInput::source)?;
        let registration = find_by_capture(&tx, attempt, capture_id)?;
        tx.commit().map_err(ErrorInput::source)?;
        Ok(registration)
    }

    pub fn terminal_captures_for_attempt(
        &self,
        project: &ProjectId,
        attempt: &AttemptId,
    ) -> Result<Vec<TerminalCaptureRegistration>, ErrorInput> {
        self.verify_project_owner(project)?;
        let tx = crate::project_storage::read_transaction(&self.db).map_err(ErrorInput::source)?;
        let registrations = registrations_for_attempt(&tx, attempt)?;
        tx.commit().map_err(ErrorInput::source)?;
        Ok(registrations)
    }

    pub fn remove_terminal_captures(
        &mut self,
        project: &ProjectId,
        attempt: &AttemptId,
        capture_ids: &[String],
    ) -> Result<(), ErrorInput> {
        let tx = self.begin_project_write(project, BeginWritePolicy::ORDINARY)?;
        for capture_id in capture_ids {
            remove_for_capture(&tx, attempt, capture_id)?;
        }
        tx.commit().map_err(ErrorInput::source)
    }

    pub fn remove_terminal_captures_for_attempt(
        &mut self,
        project: &ProjectId,
        attempt: &AttemptId,
    ) -> Result<usize, ErrorInput> {
        let tx = self.begin_project_write(project, BeginWritePolicy::ORDINARY)?;
        let removed = terminal_capture::remove_for_attempt(&tx, attempt)?;
        tx.commit().map_err(ErrorInput::source)?;
        Ok(removed)
    }
}
