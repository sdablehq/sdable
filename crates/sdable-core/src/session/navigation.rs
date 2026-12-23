use super::*;
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionNavigationCursor {
    pub started_at_ms: u64,
    pub session_id: SessionId,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSessionListEntry {
    pub id: SessionId,
    pub project_id: ProjectId,
    pub title: Option<String>,
    pub session_space: Option<SessionSpace>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dispatch_origin: Option<SessionId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_error: Option<String>,
}

#[derive(serde::Serialize)]
pub struct ProjectSessionListRow {
    pub session: ProjectSessionListEntry,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<AgentSession>,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSessionListPage {
    pub sessions: Vec<ProjectSessionListRow>,
    pub next_cursor: Option<SessionNavigationCursor>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub active_session_ids: Vec<SessionId>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ChangeSessionRead {
    Card,
    Stop,
}

pub trait SessionSummarySource {
    fn read_change_activity(
        &self,
        project: &ProjectId,
        ids: &[ChangeId],
        scope: ChangeSessionRead,
    ) -> Result<ChangeSessionFacts, crate::error::ErrorInput>;

    fn has_established_change_session(
        &self,
        project: &ProjectId,
        change: &ChangeId,
    ) -> Result<bool, crate::error::ErrorInput>;
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeSessionIdentity {
    pub id: SessionId,
    pub parent_session_id: Option<SessionId>,
    pub title: Option<String>,
}

impl From<&AgentSession> for ChangeSessionIdentity {
    fn from(session: &AgentSession) -> Self {
        Self {
            id: session.id.clone(),
            parent_session_id: session.parent_session_id.clone(),
            title: session.title.clone(),
        }
    }
}

#[derive(Debug, Default)]
pub struct ChangeSessionFacts {
    pub active_turns: BTreeSet<SessionId>,
    pub active_sessions: BTreeMap<ChangeId, Vec<SessionId>>,
    pub pending_interactions: BTreeMap<ChangeId, Vec<String>>,
}

impl SessionSummarySource for SessionStore {
    fn has_established_change_session(
        &self,
        project: &ProjectId,
        change: &ChangeId,
    ) -> Result<bool, crate::error::ErrorInput> {
        Ok(self.sessions.values().any(|session| {
            &session.project_id == project
                && session.change_id() == Some(change)
                && self.is_established_session(&session.id)
        }))
    }

    fn read_change_activity(
        &self,
        project: &ProjectId,
        ids: &[ChangeId],
        scope: ChangeSessionRead,
    ) -> Result<ChangeSessionFacts, crate::error::ErrorInput> {
        let mut facts = ChangeSessionFacts::default();
        let selected =
            |session: &AgentSession| session.change_id().is_some_and(|id| ids.contains(id));
        for session in self
            .sessions
            .values()
            .filter(|session| &session.project_id == project)
        {
            if !selected(session)
                && !session
                    .parent_session_id
                    .as_ref()
                    .and_then(|id| self.sessions.get(id))
                    .is_some_and(selected)
            {
                continue;
            }
            let navigation = self.navigation_facts(session);
            if navigation.active_turn {
                facts.active_turns.insert(session.id.clone());
            }
            if let Some(change) = session.change_id()
                && navigation.established
                && navigation.active_turn
            {
                facts
                    .active_sessions
                    .entry(change.clone())
                    .or_default()
                    .push(session.id.clone());
            }
        }
        if scope == ChangeSessionRead::Stop {
            return Ok(facts);
        }
        for interaction in self
            .interactions
            .values()
            .filter(|item| item.result.is_none())
        {
            if let Some(id) = interaction.change_id.as_ref().filter(|id| ids.contains(id)) {
                facts
                    .pending_interactions
                    .entry(id.clone())
                    .or_default()
                    .push(interaction.interaction_id.clone());
            }
        }
        Ok(facts)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionNavigationFacts {
    pub event_count: usize,
    pub unread_count: usize,
    pub active_turn: bool,
    pub established: bool,
    pub has_definition_history: bool,
    pub latest_started_at_ms: u64,
}

impl SessionStore {
    pub fn session_activity_values(&self) -> BTreeMap<SessionId, bool> {
        let mut nonterminal_turns = BTreeSet::new();
        let mut sessions_with_turns = BTreeSet::new();
        for turn in self.turns.values() {
            sessions_with_turns.insert(turn.session_id.clone());
            if !turn.status.is_terminal() {
                nonterminal_turns.insert(turn.session_id.clone());
            }
        }
        let child_active = |session: &AgentSession| {
            self.child_is_active(
                session,
                nonterminal_turns.contains(&session.id),
                sessions_with_turns.contains(&session.id),
            )
        };
        let mut parents_with_active_child = BTreeSet::new();
        for session in self.sessions.values() {
            if child_active(session)
                && let Some(parent) = session.parent_session_id.as_ref()
            {
                parents_with_active_child.insert(parent.clone());
            }
        }
        self.sessions
            .values()
            .map(|session| {
                let active = if session.parent_session_id.is_some() {
                    child_active(session)
                } else {
                    nonterminal_turns.contains(&session.id)
                        || parents_with_active_child.contains(&session.id)
                };
                (session.id.clone(), active)
            })
            .collect()
    }

    pub fn navigation_facts(&self, session: &AgentSession) -> SessionNavigationFacts {
        self.navigation_summaries
            .get(&session.id)
            .cloned()
            .unwrap_or_else(|| SessionNavigationFacts {
                event_count: self.anchors.get(&session.id).map_or(0, Vec::len),
                unread_count: self.unread_event_count(&session.id),
                active_turn: if session.parent_session_id.is_some() {
                    self.subagent_is_active(&session.id)
                } else {
                    self.active_turn_for_session(&session.id).is_some()
                },
                established: session.parent_session_id.is_some()
                    || self.anchors.get(&session.id).is_some_and(|anchors| {
                        anchors.iter().any(|a| {
                            matches!(
                                a.kind,
                                SessionAnchorKind::UserMessage | SessionAnchorKind::HumanCommand
                            )
                        })
                    }),
                has_definition_history: session.change_id().is_some()
                    && self.interactions.values().any(|item| {
                        item.source_session_id.as_ref() == Some(&session.id)
                            && item.kind == InteractionKind::DefinitionRevision
                    }),
                latest_started_at_ms: self
                    .turns
                    .values()
                    .filter(|t| t.session_id == session.id)
                    .map(|t| t.started_at_ms)
                    .max()
                    .unwrap_or(0),
            })
    }

    pub fn navigation_page(
        &self,
        project: &ProjectId,
        cursor: Option<&SessionNavigationCursor>,
    ) -> (Vec<AgentSession>, Option<SessionNavigationCursor>) {
        let latest = |s: &AgentSession| self.navigation_facts(s).latest_started_at_ms;
        let mut roots: Vec<_> = self
            .sessions
            .values()
            .filter(|s| {
                &s.project_id == project
                    && s.parent_session_id.is_none()
                    && s.change_id().is_none()
                    && s.status != SessionStatus::Archived
                    && self.is_established_session(&s.id)
            })
            .filter(|s| {
                cursor.is_none_or(|c| {
                    latest(s) < c.started_at_ms
                        || latest(s) == c.started_at_ms && s.id > c.session_id
                })
            })
            .collect();
        roots.sort_by(|a, b| latest(b).cmp(&latest(a)).then(a.id.cmp(&b.id)));
        let next = (roots.len() > 50).then(|| SessionNavigationCursor {
            started_at_ms: latest(roots[49]),
            session_id: roots[49].id.clone(),
        });
        let rows = roots
            .into_iter()
            .take(50)
            .flat_map(|s| self.family_sessions(&s.id))
            .collect();
        (rows, next)
    }

    pub fn is_established_session(&self, id: &SessionId) -> bool {
        self.sessions
            .get(id)
            .is_some_and(|session| self.navigation_facts(session).established)
    }

    pub fn navigation_sessions(
        &self,
        project: &ProjectId,
        changes: &BTreeSet<ChangeId>,
        global_limit: usize,
    ) -> Vec<AgentSession> {
        let globals: BTreeSet<_> = self
            .navigation_page(project, None)
            .0
            .into_iter()
            .filter(|s| s.parent_session_id.is_none())
            .take(global_limit.min(50))
            .map(|s| s.id)
            .collect();
        self.sessions
            .values()
            .filter(|s| {
                &s.project_id == project
                    && (s.change_id().is_some_and(|id| changes.contains(id))
                        || globals.contains(&s.id)
                        || s.parent_session_id
                            .as_ref()
                            .is_some_and(|id| globals.contains(id)))
            })
            .cloned()
            .collect()
    }
    pub fn family_sessions(&self, id: &SessionId) -> Vec<AgentSession> {
        let Some(target) = self.sessions.get(id) else {
            return Vec::new();
        };
        let root = target.parent_session_id.as_ref().unwrap_or(id);
        self.session(root)
            .into_iter()
            .chain(self.children_of(root))
            .collect()
    }
}

#[cfg(test)]
#[path = "navigation/activity_tests.rs"]
mod activity_tests;
