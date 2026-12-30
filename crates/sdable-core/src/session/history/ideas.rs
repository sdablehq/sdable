use super::*;
use crate::session::sqlite::persistence;
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

mod read;
#[cfg(test)]
mod tests;
mod write;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IdeaSource {
    pub event: String,
    pub revision: i64,
    pub quote: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IdeaDraft {
    pub body: String,
    pub sources: Vec<IdeaSource>,
    #[serde(default)]
    pub topics: Vec<String>,
    #[serde(default)]
    pub related: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<IdeaDraft>,
}

/// Local queue fence derived from application settings. No connection credentials.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IdeaQueueState {
    pub generation: String,
    pub needs_review: bool,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
pub enum IdeaWriter {
    Human,
    Agent,
    Observer,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum IdeaAction {
    Capture {
        points: Vec<IdeaDraft>,
    },
    Correct {
        point: String,
        revision: i64,
        body: String,
    },
    Reparent {
        point: String,
        revision: i64,
        #[serde(deserialize_with = "serde::Deserialize::deserialize")]
        parent: Option<String>,
    },
    Delete {
        point: String,
        revision: i64,
    },
    Link {
        point: String,
        other: String,
        linked: bool,
    },
    Topic {
        title: String,
        summary: String,
        members: Vec<String>,
    },
    Revise {
        topic: String,
        revision: i64,
        title: String,
        summary: String,
    },
    Membership {
        topic: String,
        members: Vec<String>,
        linked: bool,
    },
    #[serde(skip)]
    SyncQueue(IdeaQueueState),
    #[serde(skip)]
    Retry,
    #[serde(skip)]
    CheckGrouping {
        snapshot: Value,
        generation: String,
    },
    #[serde(skip)]
    Settle {
        generation: String,
        events: Vec<(String, i64)>,
        failed: bool,
    },
    #[serde(skip)]
    Review {
        generation: String,
        events: Vec<(String, i64)>,
    },
}

#[derive(Debug, Clone)]
pub enum IdeaQuery {
    QueueState,
    IdeaCounts,
    Library {
        session: Option<SessionId>,
        agent: bool,
        search: String,
    },
    Recent {
        session: SessionId,
    },
    Messages {
        session: SessionId,
        before: Option<i64>,
        event: Option<String>,
    },
    Batch {
        session: SessionId,
        review: bool,
    },
}

#[derive(Debug, Clone)]
pub(in crate::session) struct Edit {
    session: Option<SessionId>,
    id: String,
    writer: IdeaWriter,
    action: IdeaAction,
}

fn invalid() -> SessionError {
    SessionError::InvalidSessionTransition
}

fn required(value: &str, max: usize) -> Result<&str, SessionError> {
    let value = value.trim();
    if value.is_empty() || value.chars().count() > max || value.contains('\0') {
        return Err(invalid());
    }
    Ok(value)
}

impl IdeaDraft {
    pub fn validated_body(&self) -> Result<&str, SessionError> {
        for source in &self.sources {
            required(&source.quote, 2000)?;
        }
        required(&self.body, 2000)
    }
}

impl AgentSession {
    pub fn captures_ideas(&self) -> bool {
        self.parent_session_id.is_none()
            && self.session_space.is_some()
            && self.trigger.is_some_and(|t| {
                t != AgentTrigger::SettingsNewSession
                    && matches!(t.intent(), AgentIntent::Discuss | AgentIntent::Draft)
            })
    }
}

impl SessionStore {
    pub fn read_ideas(
        path: &Path,
        project: &ProjectId,
        query: IdeaQuery,
    ) -> Result<Value, ErrorInput> {
        crate::authority_storage::read_owned(
            path,
            project,
            crate::authority_storage::READ_DEADLINE,
            |repo| {
                let db =
                    crate::project_storage::read_transaction(&repo.db).map_err(ErrorInput::from)?;
                let value = read::query(&db, query).map_err(ErrorInput::source)?;
                db.commit().map_err(ErrorInput::from)?;
                Ok(value)
            },
        )
    }

    pub fn stage_ideas(
        &mut self,
        project: &ProjectId,
        session: Option<SessionId>,
        request: &str,
        writer: IdeaWriter,
        action: IdeaAction,
    ) -> Result<(), SessionError> {
        let request = required(request, 256)?;
        if let Some(id) = &session {
            let source = self.session(id).ok_or_else(invalid)?;
            if &source.project_id != project || !source.captures_ideas() {
                return Err(invalid());
            }
        } else if writer != IdeaWriter::Human || matches!(action, IdeaAction::Capture { .. }) {
            return Err(invalid());
        }
        let id = serde_json::to_string(&(writer, &session, request)).map_err(persistence)?;
        self.history_edits.push(HistoryEdit::Ideas(Box::new(Edit {
            session,
            id,
            writer,
            action,
        })));
        Ok(())
    }
}

fn queue_state(db: &Connection) -> Result<IdeaQueueState, SessionError> {
    Ok(db
        .query_row(
            "SELECT generation,needs_review FROM idea_queue_state",
            [],
            |row| {
                Ok(IdeaQueueState {
                    generation: row.get(0)?,
                    needs_review: row.get(1)?,
                })
            },
        )
        .optional()
        .map_err(persistence)?
        .unwrap_or_else(|| IdeaQueueState {
            generation: String::new(),
            needs_review: false,
        }))
}

fn visible_sessions(
    db: &Connection,
    reader: Option<&str>,
) -> Result<BTreeSet<String>, SessionError> {
    let set=db.prepare("SELECT id FROM idea_sessions WHERE ?1 IS NULL OR id=?1 OR owner=(SELECT owner FROM idea_sessions WHERE id=?1)")
        .map_err(persistence)?.query_map([reader],|r|r.get(0)).map_err(persistence)?
        .collect::<rusqlite::Result<BTreeSet<String>>>().map_err(persistence)?;
    if reader.is_some_and(|s| !set.contains(s)) {
        return Err(invalid());
    }
    Ok(set)
}

fn message(payload: Vec<u8>) -> Result<Option<(&'static str, String)>, SessionError> {
    let event = storage::decode_entry(payload)?.event;
    let (speaker, text) = match event.kind {
        SessionEventKind::UserMessage if event.source == Some(SessionMessageSource::Composer) => {
            ("user", event.content)
        }
        SessionEventKind::AssistantMessage if !event.interrupted => {
            let text = if event.parts.is_empty() {
                event.content
            } else {
                event
                    .parts
                    .iter()
                    .filter(|p| p.kind == SessionMessagePartKind::Text)
                    .map(|p| p.text.as_str())
                    .collect::<Vec<_>>()
                    .join("\n")
            };
            ("agent", text)
        }
        _ => return Ok(None),
    };
    Ok((!text.trim().is_empty()).then_some((speaker, text)))
}

fn live_source(
    db: &Connection,
    session: &str,
    source: &IdeaSource,
) -> Result<(&'static str, usize), SessionError> {
    let payload=db.query_row("SELECT payload FROM session_history WHERE session_id=?1 AND event_id=?2 AND revision=?3 AND origin<>'stream'",
        params![session,source.event,source.revision],|r|r.get(0)).optional().map_err(persistence)?.ok_or_else(invalid)?;
    let (speaker, text) = message(payload)?.ok_or_else(invalid)?;
    Ok((speaker, text.find(&source.quote).ok_or_else(invalid)?))
}

pub(super) fn enqueue(
    db: &Connection,
    session: &str,
    event: &SessionEvent,
) -> Result<(), SessionError> {
    if !matches!(
        event.kind,
        SessionEventKind::UserMessage | SessionEventKind::AssistantMessage
    ) || (event.kind == SessionEventKind::UserMessage
        && event.source != Some(SessionMessageSource::Composer))
        || event.interrupted
    {
        return Ok(());
    }
    db.execute(
        "INSERT OR REPLACE INTO idea_batches(session,event,revision,generation,state)
        SELECT h.session_id,h.event_id,h.revision,o.generation,'pending' FROM session_history h
        JOIN idea_sessions s ON s.id=h.session_id CROSS JOIN idea_queue_state o
        WHERE h.session_id=?1 AND h.event_id=?2 AND h.origin='local'",
        params![session, event.event_id],
    )
    .map_err(persistence)?;
    Ok(())
}

pub(super) fn apply(db: &Connection, edit: &Edit) -> Result<(), SessionError> {
    if !matches!(
        edit.action,
        IdeaAction::SyncQueue(_)
            | IdeaAction::Retry
            | IdeaAction::CheckGrouping { .. }
            | IdeaAction::Settle { .. }
            | IdeaAction::Review { .. }
    ) {
        let digest = format!(
            "{:x}",
            Sha256::digest(
                serde_json::to_vec(&(&edit.session, &edit.action)).map_err(persistence)?
            )
        );
        let inserted = db
            .execute(
                "INSERT OR IGNORE INTO idea_receipts VALUES(?1,?2)",
                params![edit.id, digest],
            )
            .map_err(persistence)?;
        if inserted == 0 {
            let existing: String = db
                .query_row(
                    "SELECT digest FROM idea_receipts WHERE id=?1",
                    [&edit.id],
                    |r| r.get(0),
                )
                .map_err(persistence)?;
            return if existing == digest {
                Ok(())
            } else {
                Err(SessionError::DuplicateCommand(edit.id.clone()))
            };
        }
    }
    write::commit(db, edit)
}
