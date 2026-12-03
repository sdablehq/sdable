use crate::{
    ProjectId,
    authority::{ChangeId, Stage},
    session::{AgentSession, SessionError, SessionSpace, SessionStore, SessionSubject},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionTarget {
    pub project_id: ProjectId,
    pub session_space: SessionSpace,
    pub subject: Option<SessionSubject>,
    pub context_change_ids: Vec<ChangeId>,
    pub created_stage: Option<Stage>,
    pub attempt_id: Option<crate::authority::AttemptId>,
    pub adapter: String,
}

impl SessionTarget {
    pub fn open_id(&self, command: &str) -> crate::session::SessionId {
        crate::session::target_open_id(self, command)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnsuredSession {
    pub session: AgentSession,
    pub created: bool,
}

pub struct SessionController<'a> {
    sessions: &'a mut SessionStore,
}

impl<'a> SessionController<'a> {
    pub fn new(sessions: &'a mut SessionStore) -> Self {
        Self { sessions }
    }

    pub fn ensure_session(
        &mut self,
        target: SessionTarget,
        command_id: String,
    ) -> Result<EnsuredSession, SessionError> {
        let session = self.sessions.open_scoped_session(
            &target.project_id,
            target.session_space,
            target.subject,
            target.context_change_ids,
            target.created_stage,
            target.attempt_id,
            target.adapter,
            command_id,
        )?;
        Ok(EnsuredSession {
            session,
            created: true,
        })
    }
}

#[cfg(test)]
mod tests;
