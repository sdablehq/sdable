use super::*;

fn pin(db: &Connection, source: &str, event: Option<&str>) -> Result<(), SessionError> {
    db.execute(
        "INSERT OR IGNORE INTO exploration_versions(source,event,revision,origin,author)
        SELECT h.session_id,h.event_id,h.revision,h.origin,s.owner FROM session_history h
        LEFT JOIN exploration_sessions l ON l.session=h.session_id
        LEFT JOIN exploration_spaces s ON s.id=l.space
        WHERE h.session_id=?1 AND (?2 IS NULL OR h.event_id=?2)",
        params![source, event],
    )
    .map_err(persistence)?;
    db.execute("INSERT OR IGNORE INTO exploration_images(version,slot,digest)
        SELECT v.id,r.slot,r.digest FROM session_history_references r
        JOIN exploration_versions v ON v.source=r.session_id AND v.event=r.event_id AND v.saved IS NULL
        WHERE r.session_id=?1 AND (?2 IS NULL OR r.event_id=?2)",params![source,event]).map_err(persistence)?;
    Ok(())
}

pub(super) fn fork(db: &Connection, source: &str, child: &str) -> Result<(), SessionError> {
    pin(db, source, None)?;
    let earlier = db
        .execute(
            "INSERT INTO exploration_prefix(session,ordinal,version)
        SELECT ?2,ordinal,version FROM exploration_prefix WHERE session=?1",
            params![source, child],
        )
        .map_err(persistence)?;
    db.execute("INSERT INTO exploration_prefix(session,ordinal,version)
        SELECT ?2,?3 + ROW_NUMBER() OVER (ORDER BY h.position),v.id FROM session_history h
        JOIN exploration_versions v ON v.source=h.session_id AND v.event=h.event_id AND v.saved IS NULL
        WHERE h.session_id=?1",params![source,child,earlier as i64]).map_err(persistence)?;
    Ok(())
}

pub(super) fn citation(
    db: &Connection,
    source: &str,
    event: Option<&str>,
    user_only: bool,
) -> Result<Option<i64>, SessionError> {
    let id = if let Some(id) = event {
        Some(id.to_string())
    } else if user_only {
        let mut stmt=db.prepare("SELECT event_id,payload FROM session_history WHERE session_id=?1 AND origin='local' ORDER BY position DESC LIMIT 64").map_err(persistence)?;
        let mut rows = stmt.query([source]).map_err(persistence)?;
        let mut chosen = None;
        while let Some(row) = rows.next().map_err(persistence)? {
            let entry = storage::decode_entry(row.get(1).map_err(persistence)?)?;
            if entry.event.kind == SessionEventKind::UserMessage
                && entry.event.source == Some(SessionMessageSource::Composer)
            {
                chosen = Some(row.get(0).map_err(persistence)?);
                break;
            }
        }
        chosen
    } else {
        db.query_row("SELECT event_id FROM session_history WHERE session_id=?1 ORDER BY position DESC LIMIT 1",[source],|r|r.get(0)).optional().map_err(persistence)?
    };
    if let Some(id) = id {
        pin(db, source, Some(&id))?;
        let version=db.query_row("SELECT id FROM exploration_versions WHERE source=?1 AND event=?2 AND saved IS NULL",params![source,id],|r|r.get(0)).optional().map_err(persistence)?;
        if version.is_none() && event.is_some() {
            return Err(invalid());
        }
        return Ok(version);
    }
    db.query_row(
        "SELECT version FROM exploration_prefix WHERE session=?1 ORDER BY ordinal DESC LIMIT 1",
        [source],
        |r| r.get(0),
    )
    .optional()
    .map_err(persistence)
}

pub(in crate::session::history) fn version(
    db: &Connection,
    id: i64,
    images: bool,
) -> Result<(String, StoredMessage), SessionError> {
    let (source, event, revision, origin, payload): (String, String, i64, String, Vec<u8>) = db
        .query_row(
            "SELECT v.source,v.event,v.revision,v.origin,coalesce(v.saved,h.payload)
        FROM exploration_versions v LEFT JOIN session_history h ON v.saved IS NULL
        AND h.session_id=v.source AND h.event_id=v.event AND h.revision=v.revision WHERE v.id=?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .map_err(persistence)?;
    let mut entry = storage::decode_entry(payload)?;
    if entry.event.event_id != event {
        return Err(invalid());
    }
    if images {
        storage::restore_images(db, &source, &mut entry.event, Some(id))?;
    }
    storage::mark_interrupted(&mut entry, &origin);
    Ok((
        source,
        StoredMessage {
            entry,
            revision: u64::try_from(revision).map_err(persistence)?,
            from_provider: false,
        },
    ))
}

pub(in crate::session::history) fn prefix(
    db: &Connection,
    session: &str,
    start: usize,
    end: usize,
    images: bool,
) -> Result<Vec<StoredMessage>, SessionError> {
    let mut stmt=db.prepare("SELECT ordinal,version FROM exploration_prefix WHERE session=?1 AND ordinal>?2 AND ordinal<=?3 ORDER BY ordinal").map_err(persistence)?;
    let mut rows = stmt
        .query(params![session, start as i64, end as i64])
        .map_err(persistence)?;
    let mut entries = Vec::new();
    while let Some(row) = rows.next().map_err(persistence)? {
        let ordinal: i64 = row.get(0).map_err(persistence)?;
        let (source, mut stored) = version(db, row.get(1).map_err(persistence)?, images)?;
        let event = &mut stored.entry.event;
        event.sequence = (ordinal - 1) as u64;
        let key = |id: &str| format!("inherited:{}:{source}:{id}", source.len());
        event.event_id = key(&event.event_id);
        event.replaces_event_id = None;
        stored.entry.input_turn_id = None;
        if let Some(boundary) = &mut stored.entry.boundary {
            boundary.assistant_event_id = key(&boundary.assistant_event_id);
            boundary.user_event_id = key(&boundary.user_event_id);
        }
        entries.push(stored);
    }
    Ok(entries)
}
