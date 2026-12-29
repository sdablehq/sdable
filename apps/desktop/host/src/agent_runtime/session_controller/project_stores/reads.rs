use super::*;

impl SessionController {
    pub(crate) fn read_in(
        repository: &sdable_core::authority_storage::AuthorityRepository,
        project: &ProjectId,
        scope: &SessionReadScope,
    ) -> Result<SessionStore, ErrorInput> {
        repository.read_session_scope(project, scope)
    }

    pub(crate) fn change_activity_source_in<'a>(
        repository: &'a sdable_core::authority_storage::AuthorityRepository,
        project: &'a ProjectId,
    ) -> impl sdable_core::session::SessionSummarySource + 'a {
        repository.session_summary_source(project)
    }

    pub(crate) fn verify_project_snapshot(
        path: &Path,
        project: &ProjectId,
    ) -> Result<(), sdable_core::session::SessionError> {
        SessionStore::read_project_snapshot(path, project).map(|_| ())
    }

    pub(super) fn handles(
        &self,
    ) -> Result<Vec<(ProjectId, ProjectHandle<ProjectSessionStore>)>, ErrorInput> {
        Ok(self
            .stores
            .lock()
            .map_err(|_| "Session registry lock poisoned")?
            .iter()
            .map(|(id, channels)| (id.clone(), channels.reader.clone()))
            .collect())
    }
    pub(super) fn reader_handle(
        &self,
        project: &ProjectId,
    ) -> Result<ProjectHandle<ProjectSessionStore>, ErrorInput> {
        self.stores
            .lock()
            .map_err(|_| "Session registry lock poisoned")?
            .get(project)
            .map(|channels| channels.reader.clone())
            .ok_or_else(|| {
                ErrorInput::message(format!(
                    "Project Session store is unavailable: {}",
                    project.as_str()
                ))
            })
    }
    pub fn read(&self, project: &ProjectId) -> Result<SessionStore, ErrorInput> {
        self.read_scope(project, &SessionReadScope::Project)
    }
    pub(crate) fn read_scope(
        &self,
        project: &ProjectId,
        scope: &SessionReadScope,
    ) -> Result<SessionStore, ErrorInput> {
        let entry = self.reader_handle(project)?.lock()?;
        SessionStore::read_project_scope_owned(&entry.path, project, scope)
            .map_err(owner_read_failure)
    }
    pub(crate) fn read_recovery(
        &self,
        project: &ProjectId,
        scope: &SessionReadScope,
        lifecycle: &Arc<crate::control_plane::project_handle::ProjectLifecycle>,
    ) -> Result<SessionStore, ErrorInput> {
        let entry = self.reader_handle(project)?.lock_recovery(lifecycle)?;
        SessionStore::read_project_scope_owned(&entry.path, project, scope)
            .map_err(owner_read_failure)
    }
    pub(crate) fn read_continuation_scope(
        &self,
        project: &ProjectId,
        scope: &SessionReadScope,
        permit: &crate::control_plane::project_handle::ProjectContinuation,
    ) -> Result<SessionStore, ErrorInput> {
        let entry = self.reader_handle(project)?.lock_continuation(permit)?;
        SessionStore::read_project_scope_owned(&entry.path, project, scope)
            .map_err(owner_read_failure)
    }
    pub(crate) fn read_ideas(
        &self,
        project: &ProjectId,
        query: sdable_core::session::IdeaQuery,
    ) -> Result<serde_json::Value, ErrorInput> {
        let entry = self.reader_handle(project)?.lock()?;
        SessionStore::read_ideas(&entry.path, project, query).map_err(owner_read_failure)
    }

    pub(crate) fn read_exploration(
        &self,
        project: &ProjectId,
        query: sdable_core::session::ExplorationQuery,
    ) -> Result<serde_json::Value, ErrorInput> {
        let entry = self.reader_handle(project)?.lock()?;
        SessionStore::exploration_read(&entry.path, project, query).map_err(owner_read_failure)
    }
    pub(crate) fn read_experience(
        &self,
        session: &AgentSession,
    ) -> Result<Option<sdable_core::session::Experience>, ErrorInput> {
        let entry = self.reader_handle(&session.project_id)?.lock()?;
        SessionStore::experience(
            &entry.path,
            &session.project_id,
            &session.id,
            session.provider_session_id.is_none(),
        )
        .map_err(owner_read_failure)
    }
    pub(in crate::agent_runtime::session_controller) fn read_local_history(
        &self,
        project: &ProjectId,
        session: &SessionId,
        before: Option<usize>,
        limit: usize,
    ) -> Result<sdable_core::session::HistoryWindow, ErrorInput> {
        let entry = self.reader_handle(project)?.lock()?;
        SessionStore::read_history_window(&entry.path, project, session, before, limit)
            .map_err(owner_read_failure)
    }
    pub(crate) fn read_session(&self, session: &SessionId) -> Result<SessionStore, ErrorInput> {
        self.read_optional_session(session)?.ok_or_else(|| {
            ErrorInput::message(format!("Session is unavailable: {}", session.as_str()))
        })
    }
    pub(crate) fn read_queue_projection(
        &self,
        session: &SessionId,
    ) -> Result<SessionStore, ErrorInput> {
        let owner = self.session_owner(session)?;
        let store = self.read_scope(&owner, &SessionReadScope::Queue(session.clone()))?;
        Self::validate_session_route(&store, session, &owner)?;
        Ok(store)
    }
    pub(crate) fn read_optional_session(
        &self,
        session: &SessionId,
    ) -> Result<Option<SessionStore>, ErrorInput> {
        let Some(owner) = self.owners.lock().session_project(session) else {
            return Ok(None);
        };
        let store = self.read_scope(&owner, &SessionReadScope::Session(session.clone()))?;
        Self::validate_session_route(&store, session, &owner)?;
        Ok(Some(store))
    }
    pub(crate) fn read_latest_turn_for_session(
        &self,
        session: &SessionId,
    ) -> Result<Option<SessionStore>, ErrorInput> {
        let Some(owner) = self.owners.lock().session_project(session) else {
            return Ok(None);
        };
        let store = self.read_scope(&owner, &SessionReadScope::LatestTurn(session.clone()))?;
        Self::validate_session_route(&store, session, &owner)?;
        Ok(Some(store))
    }
    pub(crate) fn read_family(&self, session: &SessionId) -> Result<SessionStore, ErrorInput> {
        let owner = self.owners.lock().session_project(session).ok_or_else(|| {
            ErrorInput::message(format!("Session is unavailable: {}", session.as_str()))
        })?;
        self.read_scope(&owner, &SessionReadScope::Family(session.clone()))
    }
    pub(super) fn validate_session_route(
        store: &SessionStore,
        session: &SessionId,
        owner: &ProjectId,
    ) -> Result<(), ErrorInput> {
        if store
            .session(session)
            .is_none_or(|stored| &stored.project_id != owner)
        {
            return Err("Session routing identity is stale".into());
        }
        Ok(())
    }
    pub(crate) fn read_turn(
        &self,
        turn: &sdable_core::session::TurnId,
    ) -> Result<SessionStore, ErrorInput> {
        let (owner, scope) = self.turn_session_scope(turn)?;
        let store = self.read_scope(&owner, &scope)?;
        Self::validate_turn_route(&store, turn)?;
        Ok(store)
    }
    pub(crate) fn project_session_list(
        &self,
        project: &ProjectId,
        cursor: Option<&sdable_core::session::SessionNavigationCursor>,
    ) -> Result<sdable_core::session::ProjectSessionListPage, ErrorInput> {
        let entry = self.reader_handle(project)?.lock()?;
        sdable_core::authority_storage::read_owned(
            &entry.path,
            project,
            sdable_core::authority_storage::READ_DEADLINE,
            |repository| repository.project_session_list(project, cursor),
        )
    }

    pub(crate) fn read_turn_in_project(
        &self,
        project: &ProjectId,
        turn: &sdable_core::session::TurnId,
    ) -> Result<Option<sdable_core::session::AgentTurn>, ErrorInput> {
        Ok(self
            .read_scope(project, &SessionReadScope::Turn(turn.clone()))?
            .turn(turn))
    }

    pub(crate) fn read_turn_state(
        &self,
        turn: &sdable_core::session::TurnId,
    ) -> Result<SessionStore, ErrorInput> {
        let owner = self.owners.lock().turn_project(turn).ok_or_else(|| {
            ErrorInput::message(format!("Turn is unavailable: {}", turn.as_str()))
        })?;
        self.read_scope(&owner, &SessionReadScope::Turn(turn.clone()))
    }
    pub(crate) fn read_interaction(
        &self,
        session: &SessionId,
        interaction: &str,
    ) -> Result<SessionStore, ErrorInput> {
        let owner = self.owners.lock().session_project(session).ok_or_else(|| {
            ErrorInput::message(format!("Session is unavailable: {}", session.as_str()))
        })?;
        self.read_scope(
            &owner,
            &SessionReadScope::Interaction {
                session: session.clone(),
                interaction: interaction.into(),
            },
        )
    }
}
