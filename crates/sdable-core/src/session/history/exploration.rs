use super::*;
use crate::session::sqlite::persistence;
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Value, json};

pub(super) mod lineage;
mod memory;
mod read;
mod relations;
mod write;

pub use memory::Experience;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "kind",
    deny_unknown_fields
)]
pub enum ExplorationAction {
    Create {
        title: String,
        profile: Option<String>,
        #[serde(default)]
        attach: bool,
        idea: Option<String>,
    },
    Continue {
        space: String,
        title: String,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        fresh: bool,
    },
    Assign {
        space: String,
        profile: String,
    },
    Mark {
        space: String,
        pinned: Option<bool>,
        archived: Option<bool>,
        waiting: Option<bool>,
    },
    Rename {
        profile: String,
        name: String,
    },
    Retire {
        profile: String,
    },
    Relocate {
        note: String,
        from: String,
        space: String,
    },
    SetRelation {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        from: Option<String>,
        space: Option<String>,
        experiment: Option<String>,
        change: Option<String>,
        linked: bool,
    },
    Record {
        space: String,
        category: String,
        text: String,
        replaces: Option<String>,
        quote: Option<String>,
        event: Option<String>,
    },
    Ask {
        recipient: String,
        question: String,
    },
    Reply {
        question: String,
        text: String,
    },
    #[serde(skip_deserializing)]
    Delivered {
        profile: String,
        through: i64,
    },
    #[serde(untagged)]
    Experiment(Box<crate::experiment::Operation>),
}

#[derive(Debug, Clone, Deserialize)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "kind",
    deny_unknown_fields
)]
pub enum ExplorationQuery {
    /// Host-only projection for the detached viewer. No conversation or note history.
    #[serde(skip)]
    PreviewSurface {
        space: String,
    },
    Workspace {
        #[serde(default)]
        space: String,
        experiment: String,
        revision: i64,
        #[serde(default)]
        mode: crate::experiment::ArtifactRead,
    },
    Artifact {
        #[serde(default)]
        space: String,
        version: String,
        #[serde(default)]
        mode: crate::experiment::ArtifactRead,
    },
    Index,
    Catalog,
    #[serde(skip)]
    AgentContent {
        session: String,
        query: Box<ExplorationQuery>,
    },
    Space {
        space: String,
    },
    Search {
        profile: Option<String>,
        query: String,
        session: Option<String>,
        before: Option<usize>,
    },
    Source {
        note: String,
    },
}

impl ExplorationQuery {
    pub fn preview_workspace(space: String, experiment: String, revision: i64) -> Self {
        Self::Workspace {
            space,
            experiment,
            revision,
            mode: crate::experiment::ArtifactRead::Preview,
        }
    }

    pub fn preview_artifact(space: String, version: String) -> Self {
        Self::Artifact {
            space,
            version,
            mode: crate::experiment::ArtifactRead::Preview,
        }
    }
}

#[derive(Debug, Clone)]
pub(in crate::session) struct Edit {
    id: String,
    source: Option<SessionId>,
    target: String,
    agent: bool,
    action: ExplorationAction,
}

fn invalid() -> SessionError {
    SessionError::InvalidSessionTransition
}
fn text(value: &str, max: usize) -> Result<&str, SessionError> {
    let clean = value.trim();
    if clean.is_empty() || clean.chars().count() > max || clean.contains('\0') {
        return Err(invalid());
    }
    Ok(clean)
}
fn now() -> Result<i64, SessionError> {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(persistence)?;
    i64::try_from(stamp.as_millis()).map_err(persistence)
}
fn owned<T>(
    path: &Path,
    project: &ProjectId,
    read: impl FnOnce(&Connection) -> Result<T, SessionError>,
) -> Result<T, ErrorInput> {
    crate::authority_storage::read_owned(
        path,
        project,
        crate::authority_storage::READ_DEADLINE,
        |repository| {
            let db = crate::project_storage::read_transaction(&repository.db)
                .map_err(ErrorInput::from)?;
            let result = read(&db).map_err(ErrorInput::source)?;
            db.commit().map_err(ErrorInput::from)?;
            Ok(result)
        },
    )
}

impl SessionStore {
    pub(in crate::session) fn stage_exploration_dispatch(
        &mut self,
        receipt: &str,
        target: &AgentSession,
        source: &SessionId,
        space: &str,
        title: &str,
    ) -> Result<(), SessionError> {
        let origin = self.session(source).ok_or_else(invalid)?;
        if !origin.can_explore()
            || origin.status == SessionStatus::Archived
            || origin.project_id != target.project_id
            || origin.adapter != target.adapter
            || !target.can_explore()
            || target.trigger != Some(AgentTrigger::ChangesNewSession)
            || !target.context_change_ids.is_empty()
            || source == &target.id
        {
            return Err(invalid());
        }
        let title = text(title, 120)?.to_owned();
        self.sessions.get_mut(&target.id).ok_or_else(invalid)?.title = Some(title.clone());
        self.history_edits.push(HistoryEdit::Explore(Box::new(Edit {
            id: receipt.to_owned(),
            source: Some(source.clone()),
            target: target.id.as_str().to_owned(),
            agent: false,
            action: ExplorationAction::Continue {
                space: space.to_owned(),
                title,
                fresh: true,
            },
        })));
        Ok(())
    }

    pub fn exploration_read(
        path: &Path,
        project: &ProjectId,
        query: ExplorationQuery,
    ) -> Result<Value, ErrorInput> {
        owned(path, project, |db| read::query(db, query))
    }
    pub fn experience(
        path: &Path,
        project: &ProjectId,
        session: &SessionId,
        first: bool,
    ) -> Result<Option<Experience>, ErrorInput> {
        owned(path, project, |db| memory::prepare(db, session, first))
    }
    pub fn stage_exploration(
        &mut self,
        project: &ProjectId,
        source: Option<SessionId>,
        request: &str,
        agent: bool,
        action: ExplorationAction,
    ) -> Result<String, SessionError> {
        let command = format!("explore:{}", text(request, 200)?);
        let origin = source
            .as_ref()
            .map(|id| self.session(id).ok_or_else(invalid))
            .transpose()?;
        if let Some(s) = &origin
            && (&s.project_id != project || !s.can_explore() || s.status == SessionStatus::Archived)
        {
            return Err(invalid());
        }
        if agent
            && (origin.is_none()
                || !matches!(
                    action,
                    ExplorationAction::Create { .. }
                        | ExplorationAction::SetRelation { .. }
                        | ExplorationAction::Record { .. }
                        | ExplorationAction::Continue { fresh: false, .. }
                        | ExplorationAction::Ask { .. }
                        | ExplorationAction::Reply { .. }
                        | ExplorationAction::Experiment(_)
                ))
        {
            return Err(invalid());
        }
        let target = match &action {
            ExplorationAction::Experiment(op) => op.target(&command),
            ExplorationAction::Create {
                title,
                attach: true,
                ..
            } => {
                text(title, 120)?;
                origin.as_ref().ok_or_else(invalid)?.id.as_str().to_owned()
            }
            ExplorationAction::Create { title, .. } | ExplorationAction::Continue { title, .. } => {
                let title = text(title, 120)?;
                let parent = origin.as_ref().ok_or_else(invalid)?;
                let child = self.open_global_session(
                    project,
                    SessionSpace::Changes,
                    parent.adapter.clone(),
                    command.clone(),
                )?;
                if !self.sessions.contains_key(&child.id) {
                    return Err(invalid());
                }
                let row = self.sessions.get_mut(&child.id).ok_or_else(invalid)?;
                if row.trigger.is_none() {
                    row.title = Some(title.into());
                    row.trigger = Some(AgentTrigger::ChangesNewSession);
                    row.model = parent.model.clone();
                    row.reasoning_effort = parent.reasoning_effort.clone();
                    row.service_tier = parent.service_tier.clone();
                }
                child.id.as_str().to_string()
            }
            ExplorationAction::Mark { space, .. }
            | ExplorationAction::Relocate { space, .. }
            | ExplorationAction::Assign { space, .. } => space.clone(),
            ExplorationAction::Rename { profile, .. } | ExplorationAction::Retire { profile } => {
                profile.clone()
            }
            ExplorationAction::Reply { question, .. } => question.clone(),
            ExplorationAction::SetRelation { .. }
            | ExplorationAction::Record { .. }
            | ExplorationAction::Ask { .. }
            | ExplorationAction::Delivered { .. } => command.clone(),
        };
        let edit = Edit {
            id: command,
            source,
            target: target.clone(),
            agent,
            action,
        };
        self.history_edits
            .push(HistoryEdit::Explore(Box::new(edit)));
        Ok(target)
    }
}

impl AgentSession {
    pub fn can_explore(&self) -> bool {
        self.parent_session_id.is_none()
            && self.session_space == Some(SessionSpace::Changes)
            && self.subject.is_none()
            && matches!(
                self.trigger,
                Some(AgentTrigger::ProjectAssistant | AgentTrigger::ChangesNewSession)
            )
    }
}

pub(super) fn apply(db: &Connection, edit: &Edit) -> Result<(), SessionError> {
    let raw = serde_json::to_vec(&(&edit.source, edit.agent, &edit.action)).map_err(persistence)?;
    let fingerprint = format!("{:x}", Sha256::digest(raw));
    if matches!(edit.action, ExplorationAction::Delivered { .. }) {
        return write::commit(db, edit);
    }
    let inserted=db.execute("INSERT INTO exploration_receipts(id,fingerprint,target) VALUES(?1,?2,?3) ON CONFLICT(id) DO NOTHING",params![edit.id,fingerprint,edit.target]).map_err(persistence)?;
    if inserted == 0 {
        let same = db
            .query_row(
                "SELECT fingerprint=?2 AND target=?3 FROM exploration_receipts WHERE id=?1",
                params![edit.id, fingerprint, edit.target],
                |r| r.get::<_, bool>(0),
            )
            .map_err(persistence)?;
        return if same {
            Ok(())
        } else {
            Err(SessionError::DuplicateCommand(edit.id.clone()))
        };
    }
    write::commit(db, edit)
}

pub(super) fn observe(
    db: &Connection,
    session: &str,
    event: &SessionEvent,
) -> Result<(), SessionError> {
    let kind = match event.kind {
        SessionEventKind::UserMessage if event.source == Some(SessionMessageSource::Composer) => {
            "user"
        }
        SessionEventKind::AssistantMessage if !event.interrupted => "answer",
        _ => return Ok(()),
    };
    let changed=db.execute("INSERT INTO exploration_activity(session,space,kind,event,created) SELECT session,space,?2,?3,?4 FROM exploration_sessions WHERE session=?1",params![session,kind,event.event_id,now()?]).map_err(persistence)?;
    if changed > 0 && kind == "answer" {
        write::participated(db, session)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
