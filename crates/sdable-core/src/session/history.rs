use super::*;
use crate::error::ErrorInput;
use std::path::Path;

mod exploration;
pub(super) mod ideas;
pub use exploration::{Experience, ExplorationAction, ExplorationQuery};
mod storage;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentSteeringPosition {
    pub run_id: String,
    pub seq: u64,
    pub offset: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentSteeringBoundary {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<AgentSteeringPosition>,
    pub user_event_id: String,
    pub assistant_event_id: String,
    pub parts: Vec<AgentSteeringPartBoundary>,
}

impl AgentSteeringBoundary {
    pub fn at_output(
        user_event_id: &str,
        assistant_event_id: &str,
        parts: &[SessionMessagePart],
    ) -> Self {
        Self {
            position: None,
            user_event_id: user_event_id.to_owned(),
            assistant_event_id: assistant_event_id.to_owned(),
            parts: parts
                .iter()
                .map(|part| AgentSteeringPartBoundary {
                    part_id: part.id.clone(),
                    text_offset_utf16: part.text.encode_utf16().count(),
                })
                .collect(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentSteeringPartBoundary {
    pub part_id: String,
    pub text_offset_utf16: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub event: SessionEvent,
    pub boundary: Option<AgentSteeringBoundary>,
    pub unverified_position: bool,
    pub input_turn_id: Option<String>,
}

impl HistoryEntry {
    pub fn new(event: SessionEvent) -> Self {
        Self {
            event,
            boundary: None,
            unverified_position: false,
            input_turn_id: None,
        }
    }
}

#[derive(Debug, Clone)]
pub(super) enum HistoryEdit {
    Explore(Box<exploration::Edit>),
    Ideas(Box<ideas::Edit>),
    Publish {
        session: SessionId,
        entry: Box<HistoryEntry>,
        streaming: bool,
    },
    Recover {
        session: SessionId,
        entries: Vec<HistoryEntry>,
        more: bool,
    },
}

pub struct StoredMessage {
    pub entry: HistoryEntry,
    pub revision: u64,
    pub from_provider: bool,
}

pub struct HistoryWindow {
    pub provider_session_id: Option<String>,
    pub workspace: Option<String>,
    pub earlier: usize,
    pub gap: bool,
    pub entries: Vec<StoredMessage>,
}

impl SessionStore {
    pub fn stage_visible_message(
        &mut self,
        id: &SessionId,
        entry: HistoryEntry,
    ) -> Result<(), SessionError> {
        let event = &entry.event;
        if !self.sessions.contains_key(id)
            || event.event_id.is_empty()
            || entry
                .boundary
                .as_ref()
                .is_some_and(|boundary| boundary.user_event_id != event.event_id)
        {
            return Err(SessionError::InvalidSessionTransition);
        }
        self.history_edits.push(HistoryEdit::Publish {
            session: id.clone(),
            entry: Box::new(entry),
            streaming: false,
        });
        Ok(())
    }

    pub fn stage_visible_progress(
        &mut self,
        id: &SessionId,
        turn: &TurnId,
        event: SessionEvent,
    ) -> Result<(), SessionError> {
        if event.kind != SessionEventKind::AssistantMessage
            || !self.turns.get(turn).is_some_and(|t| {
                &t.session_id == id && t.event_id == event.event_id && !t.status.is_terminal()
            })
        {
            return Err(SessionError::InvalidSessionTransition);
        }
        self.history_edits.push(HistoryEdit::Publish {
            session: id.clone(),
            entry: Box::new(HistoryEntry::new(event)),
            streaming: true,
        });
        Ok(())
    }

    pub fn stage_recovered_history(
        &mut self,
        id: &SessionId,
        entries: Vec<HistoryEntry>,
        more: bool,
    ) -> Result<(), SessionError> {
        if !self.sessions.contains_key(id)
            || entries.iter().any(|item| item.event.event_id.is_empty())
        {
            return Err(SessionError::InvalidSessionTransition);
        }
        self.history_edits.push(HistoryEdit::Recover {
            session: id.clone(),
            entries,
            more,
        });
        Ok(())
    }

    pub(super) fn persist_history(&self, db: &rusqlite::Connection) -> Result<(), SessionError> {
        for edit in &self.history_edits {
            storage::apply(db, edit)?;
        }
        Ok(())
    }

    pub fn read_history_window(
        path: &Path,
        project: &ProjectId,
        session: &SessionId,
        before: Option<usize>,
        limit: usize,
    ) -> Result<HistoryWindow, ErrorInput> {
        crate::authority_storage::read_owned(
            path,
            project,
            crate::authority_storage::READ_DEADLINE,
            |repository| {
                let snapshot = crate::project_storage::read_transaction(&repository.db)
                    .map_err(ErrorInput::from)?;
                let window =
                    storage::read(&snapshot, session, before, limit).map_err(ErrorInput::source)?;
                snapshot.commit().map_err(ErrorInput::from)?;
                Ok(window)
            },
        )
    }
}

#[cfg(test)]
mod tests;
