use super::*;
use crate::session::sqlite::persistence;
use flate2::{Compression, read::ZlibDecoder, write::ZlibEncoder};
use rusqlite::{Connection, OptionalExtension, params};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};

fn pack(bytes: &[u8]) -> Result<Vec<u8>, SessionError> {
    let mut writer = ZlibEncoder::new(Vec::new(), Compression::fast());
    writer.write_all(bytes).map_err(persistence)?;
    writer.finish().map_err(persistence)
}

fn unpack(bytes: Vec<u8>) -> Result<Vec<u8>, SessionError> {
    let mut decoded = Vec::new();
    ZlibDecoder::new(bytes.as_slice())
        .read_to_end(&mut decoded)
        .map_err(persistence)?;
    Ok(decoded)
}

fn images(event: &mut SessionEvent) -> impl Iterator<Item = &mut String> {
    event
        .images
        .iter_mut()
        .chain(event.parts.iter_mut().flat_map(|part| {
            let image = match &mut part.content {
                Some(SessionContentBlock::Image { source }) => Some(source),
                Some(SessionContentBlock::Resource { image, .. }) => image.as_mut(),
                _ => None,
            };
            let content = part
                .tool_data
                .as_mut()
                .and_then(|tool| tool.content.as_mut());
            image.into_iter().chain(
                content
                    .into_iter()
                    .flatten()
                    .filter_map(|block| match block {
                        SessionToolContent::Image { source } => Some(source),
                        SessionToolContent::Resource { image, .. } => image.as_mut(),
                        _ => None,
                    }),
            )
        }))
}

fn insert_image(
    db: &Connection,
    session: &str,
    event: &str,
    slot: usize,
    digest: &str,
    image: &str,
    active: bool,
) -> Result<(), SessionError> {
    if !db
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM session_history_images WHERE digest=?1)",
            [&digest],
            |r| r.get::<_, bool>(0),
        )
        .map_err(persistence)?
    {
        db.execute(
            "INSERT INTO session_history_images(digest,original) VALUES(?1,?2)",
            params![digest, pack(image.as_bytes())?],
        )
        .map_err(persistence)?;
    }
    db.execute(
        "INSERT INTO session_history_references(session_id,event_id,slot,digest,used_at_ms)
        VALUES(?1,?2,?3,?4,CASE WHEN ?5 THEN CAST(unixepoch('subsec')*1000 AS INTEGER) END)",
        params![session, event, slot as i64, digest, active],
    )
    .map_err(persistence)?;
    Ok(())
}

fn write(
    db: &Connection,
    session: &str,
    entry: &HistoryEntry,
    origin: &str,
    position: i64,
) -> Result<(), SessionError> {
    let mut row = entry.clone();
    let originals = images(&mut row.event)
        .map(|value| {
            let digest = format!("{:x}", Sha256::digest(value.as_bytes()));
            let original = std::mem::replace(value, digest.clone());
            (digest, original)
        })
        .collect::<Vec<_>>();
    let id = &row.event.event_id;
    let payload = pack(&serde_json::to_vec(&row).map_err(persistence)?)?;
    let changed = db.execute(
        "INSERT INTO session_history(session_id,event_id,position,revision,origin,payload)
         VALUES(?1,?2,?3,0,?4,?5)
         ON CONFLICT(session_id,event_id) DO UPDATE SET
             revision=revision+1, origin=excluded.origin, payload=excluded.payload
         WHERE (excluded.origin='local' OR session_history.origin='stream' AND excluded.origin='stream'
             OR session_history.origin='provider' AND excluded.origin='provider')
             AND (origin<>excluded.origin OR payload<>excluded.payload)",
        params![session, id, position, origin, payload],
    ).map_err(persistence)?;
    if changed == 0 {
        return Ok(());
    }
    db.execute(
        "DELETE FROM session_history_references WHERE session_id=?1 AND event_id=?2",
        params![session, id],
    )
    .map_err(persistence)?;
    if origin == "local" {
        db.execute("DELETE FROM idea_batches WHERE session=?1 AND event=?2", params![session,id]).map_err(persistence)?;
        exploration::observe(db, session, &entry.event)?;
        ideas::enqueue(db, session, &entry.event)?;
    }
    let active = origin == "local" && row.event.source == Some(SessionMessageSource::Composer);
    for (slot, (digest, image)) in originals.iter().enumerate() {
        insert_image(db, session, id, slot, digest, image, active)?;
    }
    Ok(())
}

fn insert_before(
    db: &Connection,
    session: &str,
    entries: &[HistoryEntry],
    end: i64,
) -> Result<(), SessionError> {
    if entries.is_empty() {
        return Ok(());
    }
    let start = end
        .checked_sub(entries.len() as i64)
        .ok_or_else(|| persistence("Invalid history position"))?;
    let mut positions = db
        .prepare_cached(
            "SELECT position FROM session_history
         WHERE session_id=?1 AND position<?2 ORDER BY position DESC",
        )
        .map_err(persistence)?;
    let mut moves = Vec::new();
    let mut available = start;
    for row in positions
        .query_map(params![session, end], |row| row.get::<_, i64>(0))
        .map_err(persistence)?
    {
        let old = row.map_err(persistence)?;
        if old < available {
            break;
        }
        available = available
            .checked_sub(1)
            .ok_or_else(|| persistence("Invalid history position"))?;
        moves.push((old, available));
    }
    if !moves.is_empty() {
        let mut shift = db
            .prepare_cached(
                "UPDATE session_history SET position=?3 WHERE session_id=?1 AND position=?2",
            )
            .map_err(persistence)?;
        for (old, new) in moves.into_iter().rev() {
            shift
                .execute(params![session, old, new])
                .map_err(persistence)?;
        }
    }
    for (index, entry) in entries.iter().enumerate() {
        write(db, session, entry, "provider", start + index as i64)?;
    }
    Ok(())
}

fn recover(db: &Connection, session: &str, entries: &[HistoryEntry]) -> Result<(), SessionError> {
    let mut lookup = db
        .prepare_cached("SELECT position FROM session_history WHERE session_id=?1 AND event_id=?2")
        .map_err(persistence)?;
    let mut first = 0;
    let mut last = None;
    for (index, entry) in entries.iter().enumerate() {
        let Some(position) = lookup
            .query_row(params![session, entry.event.event_id], |row| {
                row.get::<_, i64>(0)
            })
            .optional()
            .map_err(persistence)?
        else {
            continue;
        };
        insert_before(db, session, &entries[first..index], position)?;
        write(db, session, entry, "provider", position)?;
        first = index + 1;
        last = Some(position);
    }
    let remaining = &entries[first..];
    if remaining.is_empty() {
        return Ok(());
    }
    let end = db
        .query_row(
            "SELECT COALESCE(MIN(position), ?3) FROM session_history
         WHERE session_id=?1 AND (?2 IS NULL OR position>?2)",
            params![
                session,
                last,
                last.map_or(0, |pos| pos.saturating_add(remaining.len() as i64 + 1))
            ],
            |row| row.get(0),
        )
        .map_err(persistence)?;
    insert_before(db, session, remaining, end)
}

pub(super) fn apply(db: &Connection, edit: &HistoryEdit) -> Result<(), SessionError> {
    match edit {
        HistoryEdit::Ideas(edit) => ideas::apply(db, edit)?,
        HistoryEdit::Explore(edit) => exploration::apply(db, edit)?,
        HistoryEdit::Publish {
            session,
            entry,
            streaming,
        } => {
            let session = session.as_str();
            if let Some(replaced) = &entry.event.replaces_event_id
                && replaced != &entry.event.event_id
            {
                db.execute(
                    "DELETE FROM session_history WHERE session_id=?1 AND event_id IN (?2,?3)",
                    params![session, replaced, entry.event.event_id],
                )
                .map_err(persistence)?;
            }
            let position = db
                .query_row(
                    "SELECT COALESCE(MAX(position)+1,0) FROM session_history WHERE session_id=?1",
                    [session],
                    |r| r.get(0),
                )
                .map_err(persistence)?;
            write(
                db,
                session,
                entry,
                if *streaming { "stream" } else { "local" },
                position,
            )?;
        }
        HistoryEdit::Recover {
            session,
            entries,
            more,
        } => {
            let session = session.as_str();
            recover(db, session, entries)?;
            if *more {
                db.execute(
                    "INSERT OR IGNORE INTO session_history_gaps VALUES(?1)",
                    [session],
                )
                .map_err(persistence)?;
            } else if !entries.is_empty() {
                db.execute("DELETE FROM session_history_gaps WHERE session_id=?1 AND NOT EXISTS(
                    SELECT 1 FROM session_anchors AS a WHERE a.session_id=?1 AND a.active=1
                    AND a.kind IN (?2,?3,?4) AND NOT EXISTS(
                        SELECT 1 FROM session_history AS h WHERE h.session_id=a.session_id AND h.event_id=a.event_id
                    ))",params![session,
                    serde_json::to_string(&SessionAnchorKind::UserMessage).map_err(persistence)?,
                    serde_json::to_string(&SessionAnchorKind::HumanCommand).map_err(persistence)?,
                    serde_json::to_string(&SessionAnchorKind::AssistantTurn).map_err(persistence)?,
                ]).map_err(persistence)?;
            }
        }
    }
    Ok(())
}

pub(super) fn decode_entry(bytes: Vec<u8>) -> Result<HistoryEntry, SessionError> {
    serde_json::from_slice(&unpack(bytes)?).map_err(persistence)
}

pub(super) fn mark_interrupted(entry: &mut HistoryEntry, origin: &str) {
    if origin == "stream" {
        entry.event.interrupted = true;
        for part in &mut entry.event.parts {
            if part.status == SessionMessagePartStatus::Running {
                part.status = SessionMessagePartStatus::Incomplete;
            }
        }
    }
}

pub(super) fn restore_images(
    db: &Connection,
    session: &str,
    event: &mut SessionEvent,
    version: Option<i64>,
) -> Result<(), SessionError> {
    let id = event.event_id.clone();
    let mut slots = images(event).peekable();
    if slots.peek().is_none() {
        return Ok(());
    }
    let mut query=db.prepare_cached(
        "SELECT slot,original,digest FROM session_history_references JOIN session_history_images USING(digest)
          WHERE ?3 IS NULL AND session_id=?1 AND event_id=?2
         UNION ALL SELECT slot,original,digest FROM exploration_images JOIN session_history_images USING(digest)
          WHERE version=?3 ORDER BY slot"
    ).map_err(persistence)?;
    let mut rows = query
        .query(params![session, id, version])
        .map_err(persistence)?;
    for (slot, image) in slots.enumerate() {
        let row = rows
            .next()
            .map_err(persistence)?
            .ok_or_else(|| persistence("Missing conversation attachment"))?;
        if slot as i64 != row.get::<_, i64>(0).map_err(persistence)?
            || *image != row.get::<_, String>(2).map_err(persistence)?
        {
            return Err(persistence("Invalid conversation attachment identity"));
        }
        *image = String::from_utf8(unpack(row.get(1).map_err(persistence)?)?)
            .map_err(|_| persistence("Invalid conversation image"))?;
    }
    Ok(())
}

pub(super) fn read(
    db: &Connection,
    id: &SessionId,
    before: Option<usize>,
    limit: usize,
) -> Result<HistoryWindow, SessionError> {
    let session = id.as_str();
    let (count, gap, inherited): (i64, bool, i64) = db
        .query_row(
            "SELECT COUNT(*),EXISTS(SELECT 1 FROM session_history_gaps WHERE session_id=?1)
           OR EXISTS(SELECT 1 FROM exploration_sessions WHERE session=?1 AND inherited_gap),
           (SELECT count(*) FROM exploration_prefix WHERE session=?1)
         FROM session_history WHERE session_id=?1",
            [session],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .map_err(persistence)?;
    let inherited = usize::try_from(inherited).map_err(persistence)?;
    let count = usize::try_from(count).map_err(|_| persistence("Invalid conversation length"))?;
    let count = count
        .checked_add(inherited)
        .ok_or_else(|| persistence("Invalid history size"))?;
    let end = before.unwrap_or(count);
    if end > count {
        return Err(persistence("Expired local history cursor"));
    }
    let earlier = end.saturating_sub(limit);
    let mut entries = Vec::new();
    let mut query = db
        .prepare(
            "SELECT event_id,revision,origin,payload FROM session_history
         WHERE session_id=?1 ORDER BY position DESC LIMIT ?2 OFFSET ?3",
        )
        .map_err(persistence)?;
    let mut rows = query
        .query(params![
            session,
            end.saturating_sub(earlier.max(inherited)) as i64,
            (count - end) as i64
        ])
        .map_err(persistence)?;
    while let Some(row) = rows.next().map_err(persistence)? {
        let mut entry = decode_entry(row.get(3).map_err(persistence)?)?;
        if entry.event.event_id != row.get::<_, String>(0).map_err(persistence)? {
            return Err(persistence("Conversation event identity mismatch"));
        }
        restore_images(db, session, &mut entry.event, None)?;
        entry.event.sequence = (end - entries.len() - 1) as u64;
        let origin = row.get::<_, String>(2).map_err(persistence)?;
        mark_interrupted(&mut entry, &origin);
        let revision = u64::try_from(row.get::<_, i64>(1).map_err(persistence)?)
            .map_err(|_| persistence("Invalid conversation revision"))?;
        entries.push(StoredMessage {
            entry,
            revision,
            from_provider: origin == "provider",
        });
    }
    entries.reverse();
    if earlier < inherited {
        let mut prefix =
            exploration::lineage::prefix(db, session, earlier, end.min(inherited), true)?;
        prefix.append(&mut entries);
        entries = prefix;
    }
    let (provider_session_id, workspace) = db
        .query_row(
            "SELECT provider_session_id,provider_workspace FROM sessions WHERE id=?1",
            [session],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(persistence)?;
    Ok(HistoryWindow {
        entries,
        earlier,
        gap,
        provider_session_id,
        workspace,
    })
}
