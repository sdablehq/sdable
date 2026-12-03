use super::*;

const HUMAN_ANCHOR: &str = r#"EXISTS(SELECT 1 FROM session_anchors WHERE session_id=s.id AND active=1 AND kind IN ('"userMessage"','"humanCommand"'))"#;

impl SessionStore {
    pub(crate) fn has_established_change_session_in(
        db: &Connection,
        change: &ChangeId,
    ) -> Result<bool, SessionError> {
        db.query_row(
            &format!(
                "SELECT EXISTS(SELECT 1 FROM sessions s
                 WHERE subject_kind='change' AND subject_key=?1
                   AND (parent_session_id IS NOT NULL OR {HUMAN_ANCHOR}))"
            ),
            [change.as_str()],
            |row| row.get(0),
        )
        .map_err(persistence)
    }

    pub(crate) fn read_change_activity_in(
        db: &Connection,
        ids: &[ChangeId],
        scope: ChangeSessionRead,
    ) -> Result<ChangeSessionFacts, SessionError> {
        let mut facts = ChangeSessionFacts::default();
        for ids in ids.chunks(100) {
            load_activity(db, ids, scope, &mut facts)?;
        }
        Ok(facts)
    }
}

fn load_activity(
    db: &Connection,
    ids: &[ChangeId],
    scope: ChangeSessionRead,
    facts: &mut ChangeSessionFacts,
) -> Result<(), SessionError> {
    let marks = vec!["?"; ids.len()].join(",");
    let active_turn = super::navigation_summary::ACTIVE_TURN;
    let has_turn = super::navigation_summary::HAS_TURN;
    let pending = super::navigation_summary::PENDING;
    let sql = format!(
        "WITH roots AS (
            SELECT id FROM sessions WHERE subject_kind='change' AND subject_key IN ({marks})
         ), members AS (
            SELECT id FROM roots UNION SELECT child.id FROM roots JOIN sessions child ON child.parent_session_id=roots.id
         ), activity AS (
            SELECT s.id, CASE WHEN s.subject_kind='change' THEN s.subject_key END AS change_id,
                   s.parent_session_id IS NOT NULL AS child,
                   CASE WHEN s.parent_session_id IS NULL THEN {active_turn}
                        ELSE s.status NOT IN ('\"archived\"','\"stopped\"') AND
                            ({active_turn} OR {pending} OR (NOT {has_turn} AND s.last_error IS NULL))
                   END AS active
            FROM members JOIN sessions s USING (id)
         )
         SELECT s.id, s.change_id,
                CASE WHEN s.child THEN 1 ELSE {HUMAN_ANCHOR} END
         FROM activity s WHERE s.active ORDER BY s.id"
    );
    let mut query = db.prepare(&sql).map_err(persistence)?;
    let mut rows = query
        .query(rusqlite::params_from_iter(ids.iter().map(|id| id.as_str())))
        .map_err(persistence)?;
    while let Some(row) = rows.next().map_err(persistence)? {
        let id = SessionId::from(row.get::<_, String>(0).map_err(persistence)?);
        let change = row
            .get::<_, Option<String>>(1)
            .map_err(persistence)?
            .map(ChangeId::from);
        let established: bool = row.get(2).map_err(persistence)?;
        facts.active_turns.insert(id.clone());
        if let Some(change) = change
            && established
        {
            facts.active_sessions.entry(change).or_default().push(id);
        }
    }

    if scope == ChangeSessionRead::Stop {
        return Ok(());
    }
    let mut query = db
        .prepare(&format!(
            "SELECT change_id,id FROM session_interactions
         WHERE change_id IN ({marks}) AND json_extract(record_json,'$.result') IS NULL
         ORDER BY id",
        ))
        .map_err(persistence)?;
    let mut rows = query
        .query(rusqlite::params_from_iter(ids.iter().map(|id| id.as_str())))
        .map_err(persistence)?;
    while let Some(row) = rows.next().map_err(persistence)? {
        let change = ChangeId::from(row.get::<_, String>(0).map_err(persistence)?);
        facts
            .pending_interactions
            .entry(change)
            .or_default()
            .push(row.get(1).map_err(persistence)?);
    }
    Ok(())
}
