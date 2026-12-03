use super::*;
use crate::session_context::{PeerSessionContext, PeerSessionContextSet, limit_peer_context};

impl SessionStore {
    pub fn read_peer_context_owned(
        path: &Path,
        current: &AgentSession,
    ) -> Result<PeerSessionContextSet, crate::error::ErrorInput> {
        crate::authority_storage::read_owned(
            path,
            &current.project_id,
            crate::authority_storage::READ_DEADLINE,
            |repository| {
                Self::read_peer_context_in(&repository.db, current)
                    .map_err(crate::error::ErrorInput::source)
            },
        )
    }

    pub fn read_peer_context(
        path: &Path,
        current: &AgentSession,
    ) -> Result<PeerSessionContextSet, SessionError> {
        let db = open_project(path, &current.project_id, false)?;
        Self::read_peer_context_in(&db, current)
    }

    fn read_peer_context_in(
        db: &Connection,
        current: &AgentSession,
    ) -> Result<PeerSessionContextSet, SessionError> {
        let Some(space) = current.session_space else {
            return Ok(PeerSessionContextSet::default());
        };
        let (kind, key) = subject_columns(&current.subject);
        let mut statement = db.prepare(
            "SELECT s.id,s.title,s.status,t.status,COALESCE(t.finished_at_ms,t.started_at_ms),
              (SELECT COUNT(*) FROM session_anchors a WHERE a.session_id=s.id)
             FROM sessions s LEFT JOIN turns t ON t.id=(
               SELECT id FROM turns WHERE session_id=s.id ORDER BY started_at_ms DESC,id DESC LIMIT 1)
             WHERE s.id!=?1 AND s.session_space=?2
               AND s.subject_kind IS ?3 AND s.subject_key IS ?4 AND s.status!=?5"
        ).map_err(persistence)?;
        let mut rows = statement
            .query(params![
                current.id.as_str(),
                encode(&space)?,
                kind,
                key,
                encode(&SessionStatus::Archived)?
            ])
            .map_err(persistence)?;
        let mut peers = Vec::new();
        while let Some(row) = rows.next().map_err(persistence)? {
            let status: Option<AgentTurnStatus> = row
                .get::<_, Option<String>>(3)
                .map_err(persistence)?
                .map(decode)
                .transpose()?;
            peers.push(PeerSessionContext {
                session_id: SessionId::from(row.get::<_, String>(0).map_err(persistence)?),
                title: row.get(1).map_err(persistence)?,
                status: decode(row.get(2).map_err(persistence)?)?,
                active_turn: status.is_some_and(|status| !status.is_terminal()),
                latest_turn_status: status,
                last_activity_ms: optional_stored_integer(row.get(4).map_err(persistence)?)?,
                event_count: stored_integer(row.get(5).map_err(persistence)?)? as usize,
            });
        }
        Ok(limit_peer_context(peers))
    }
}
