use super::*;

const HAS_HUMAN_ANCHOR: &str = r#"EXISTS(SELECT 1 FROM session_anchors WHERE session_id=s.id AND kind IN ('"userMessage"','"humanCommand"'))"#;
pub(super) const HAS_TURN: &str = "EXISTS(SELECT 1 FROM turns WHERE session_id=s.id)";
pub(super) const ACTIVE_TURN: &str = r#"EXISTS(SELECT 1 FROM turns WHERE session_id=s.id AND outcome IS NULL AND status IN ('"starting"','"running"','"cancelling"'))"#;
pub(super) const PENDING: &str =
    "EXISTS(SELECT 1 FROM pending_delegated_followups WHERE session_id=s.id)";

pub(super) fn active_child_sql() -> String {
    format!(
        r#"s.status<>'"archived"' AND ({ACTIVE_TURN} OR {PENDING} OR (NOT {HAS_TURN} AND s.last_error IS NULL))"#
    )
}

pub(super) fn load(
    db: &Connection,
    store: &mut SessionStore,
    rail_only: bool,
) -> Result<(), SessionError> {
    if store.sessions.is_empty() {
        return Ok(());
    }
    let marks = vec!["?"; store.sessions.len()].join(",");
    let detail_columns = if rail_only {
        ""
    } else {
        ", (SELECT COUNT(*) FROM session_anchors WHERE session_id=s.id),
        (SELECT COALESCE(MAX(started_at_ms),0) FROM turns WHERE session_id=s.id),
        EXISTS(SELECT 1 FROM definition_plan_session_links l
          JOIN definition_plan_projects p ON p.plan_id=l.plan_id
          WHERE l.session_id=s.id AND p.abandoned=0)
        OR (s.subject_kind IS 'change' AND
            EXISTS(SELECT 1 FROM session_interactions WHERE session_id=s.id
              AND json_extract(record_json,'$.kind')='definitionRevision'))"
    };
    let active_child = active_child_sql();
    let sql = format!("SELECT s.id,
      (SELECT COUNT(*) FROM session_anchors WHERE session_id=s.id AND active AND source IS NOT '\"delegated\"' AND (s.last_read_sequence IS NULL OR sequence>s.last_read_sequence)),
      ({HAS_HUMAN_ANCHOR}),
      CASE WHEN s.parent_session_id IS NULL THEN {ACTIVE_TURN} ELSE {active_child} END{detail_columns}
      FROM sessions s WHERE s.id IN ({marks})");
    let mut query = db.prepare(&sql).map_err(persistence)?;
    let mut rows = query
        .query(rusqlite::params_from_iter(
            store.sessions.keys().map(|id| id.as_str()),
        ))
        .map_err(persistence)?;
    while let Some(row) = rows.next().map_err(persistence)? {
        let id = SessionId::from(row.get::<_, String>(0).map_err(persistence)?);
        let session = &store.sessions[&id];
        let child = session.parent_session_id.is_some();
        store.navigation_summaries.insert(
            id,
            SessionNavigationFacts {
                event_count: if rail_only {
                    0
                } else {
                    row.get::<_, i64>(4).map_err(persistence)? as usize
                },
                unread_count: if child {
                    0
                } else {
                    row.get::<_, i64>(1).map_err(persistence)? as usize
                },
                active_turn: row.get(3).map_err(persistence)?,
                established: child || row.get(2).map_err(persistence)?,
                has_definition_history: !rail_only && row.get(6).map_err(persistence)?,
                latest_started_at_ms: if rail_only {
                    0
                } else {
                    stored_integer(row.get(5).map_err(persistence)?)?
                },
            },
        );
    }
    Ok(())
}
