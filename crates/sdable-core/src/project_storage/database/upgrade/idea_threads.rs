use super::*;
use flate2::read::ZlibDecoder;
use serde::Deserialize;

#[derive(Deserialize)]
struct EntryV22 {
    event: MessageV22,
}

#[derive(Deserialize)]
struct MessageV22 {
    kind: String,
    content: String,
    #[serde(default)]
    parts: Vec<PartV22>,
}

#[derive(Deserialize)]
struct PartV22 {
    kind: String,
    #[serde(default)]
    text: String,
}

fn visible_text(payload: &[u8]) -> Result<String> {
    let EntryV22 { event } = serde_json::from_reader(ZlibDecoder::new(payload)).map_err(failure)?;
    if event.kind != "assistantMessage" || event.parts.is_empty() {
        return Ok(event.content);
    }
    Ok(event
        .parts
        .into_iter()
        .filter(|part| part.kind == "text")
        .map(|part| part.text)
        .collect::<Vec<_>>()
        .join("\n"))
}

pub(super) fn backfill_offsets(db: &Connection) -> Result<()> {
    let mut sources = db
        .prepare(
            "SELECT h.payload, json_group_array(json_array(p.id,s.quote))
         FROM idea_points p JOIN idea_sources s ON s.point=p.id AND s.ordinal=0
         JOIN session_history h ON h.session_id=p.session AND h.event_id=s.event
            AND h.revision=s.revision AND h.origin<>'stream'
         GROUP BY h.session_id,h.event_id",
        )
        .map_err(failure)?;
    let mut update = db
        .prepare("UPDATE idea_threads SET source_offset=?2 WHERE point=?1")
        .map_err(failure)?;
    let mut rows = sources.query([]).map_err(failure)?;
    while let Some(row) = rows.next().map_err(failure)? {
        let payload: Vec<u8> = row.get(0).map_err(failure)?;
        let text = visible_text(&payload)?;
        let quotes: String = row.get(1).map_err(failure)?;
        let entries: Vec<(String, String)> = serde_json::from_str(&quotes).map_err(failure)?;
        for (point, quote) in entries {
            let offset = text.find(&quote).ok_or_else(|| {
                ProjectStorageError::Invalid(
                    "Point excerpt missing from its source revision".into(),
                )
            })?;
            update.execute((point, offset as i64)).map_err(failure)?;
        }
    }
    Ok(())
}
