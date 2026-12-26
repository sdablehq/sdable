use super::*;
use rusqlite::{Params, Row};

pub(super) fn rows(
    db: &Connection,
    sql: &str,
    args: impl Params,
    mut convert: impl FnMut(&Row<'_>) -> rusqlite::Result<Value>,
) -> Result<Vec<Value>, SessionError> {
    db.prepare(sql)
        .map_err(persistence)?
        .query_map(args, |row| convert(row))
        .map_err(persistence)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(persistence)
}
fn string(row: &Row<'_>, index: usize) -> rusqlite::Result<String> {
    row.get(index)
}
fn opt(row: &Row<'_>, index: usize) -> rusqlite::Result<Option<String>> {
    row.get(index)
}
fn num(row: &Row<'_>, index: usize) -> rusqlite::Result<i64> {
    row.get(index)
}
fn flag(row: &Row<'_>, index: usize) -> rusqlite::Result<bool> {
    row.get(index)
}

fn index(db: &Connection) -> Result<Value, SessionError> {
    let profiles = rows(
        db,
        "SELECT id,name,retired FROM exploration_profiles ORDER BY rowid",
        [],
        |r| Ok(json!({"id":string(r,0)?,"name":string(r,1)?,"retired":flag(r,2)?})),
    )?;
    let spaces=rows(db,"SELECT s.id,s.title,s.owner,s.created,s.archived,s.pinned,s.waiting,
        s.provisional AND NOT p.participated AND NOT EXISTS(SELECT 1 FROM exploration_sessions l JOIN exploration_consultations q ON q.sender=l.session OR q.recipient=l.session WHERE l.space=s.id),
        coalesce((SELECT max(created) FROM exploration_activity WHERE space=s.id AND kind='user'),s.created),
        (SELECT max(created) FROM exploration_activity WHERE space=s.id AND kind='note'),
        EXISTS(SELECT 1 FROM exploration_sessions l JOIN turns t ON t.session_id=l.session WHERE l.space=s.id AND t.outcome IS NULL),
        EXISTS(SELECT 1 FROM exploration_sessions l JOIN session_interactions i ON i.session_id=l.session
            WHERE l.space=s.id AND json_extract(i.record_json,'$.result') IS NULL),
        (SELECT count(*) FROM exploration_sessions l WHERE l.space=s.id),
        (SELECT count(*) FROM exploration_notes n WHERE n.space=s.id)
        FROM exploration_spaces s JOIN exploration_profiles p ON s.owner=p.id ORDER BY s.created DESC,s.id",[],|r|Ok(json!({
            "id":string(r,0)?,"title":string(r,1)?,"owner":string(r,2)?,"created":num(r,3)?,"archived":flag(r,4)?,"pinned":flag(r,5)?,
            "waiting":flag(r,6)?,"assignable":flag(r,7)? && !flag(r,10)?,"lastHuman":num(r,8)?,"lastNote":r.get::<_,Option<i64>>(9)?,
            "running":flag(r,10)?,"needsInput":flag(r,11)?,"sessions":num(r,12)?,"notes":num(r,13)?
        })))?;
    let links = rows(
        db,
        "SELECT l.session,l.space,s.title,s.status FROM exploration_sessions l
         JOIN sessions s ON s.id=l.session ORDER BY l.attached,l.session",
        [],
        |row| {
            Ok(json!({"session":string(row,0)?,"space":string(row,1)?,
               "title":opt(row,2)?,"archived":string(row,3)?=="\"archived\""}))
        },
    )?;
    Ok(json!({"spaces":spaces,"profiles":profiles,"links":links}))
}

pub(super) fn notes(
    db: &Connection,
    space: &str,
    limit: usize,
    current: bool,
) -> Result<Vec<Value>, SessionError> {
    rows(db,"SELECT n.id,CASE WHEN n.kind='agreement' THEN 'idea' ELSE n.kind END,n.body,n.recorder,n.proposer,n.source,n.version,n.replaces,n.created,new.id
        FROM exploration_notes n LEFT JOIN exploration_notes new ON new.replaces=n.id
        WHERE n.space=?1 AND (NOT ?3 OR new.id IS NULL) ORDER BY n.created DESC,n.rowid DESC LIMIT ?2",
        params![space,limit as i64,current],|r|Ok(json!({
            "id":string(r,0)?,"category":string(r,1)?,"text":string(r,2)?,"recorder":string(r,3)?,"proposer":string(r,4)?,
            "source":opt(r,5)?,"cited":r.get::<_,Option<i64>>(6)?.is_some(),"replaces":opt(r,7)?,"created":num(r,8)?,"supersededBy":opt(r,9)?
        })))
}

pub(super) const CONSULTATIONS_PER_TURN: usize = 4;

pub(super) fn questions(
    db: &Connection,
    space: &str,
    session: Option<&str>,
    replies: &[String],
) -> Result<Vec<Value>, SessionError> {
    let limit = if session.is_some() {
        i64::try_from(CONSULTATIONS_PER_TURN).map_err(persistence)?
    } else {
        100
    };
    let ordered = serde_json::to_string(replies).map_err(persistence)?;
    rows(db,"SELECT q.id,q.sender,q.recipient,q.question,q.answer,q.asked,q.answered,a.owner,b.owner
         FROM exploration_consultations q JOIN exploration_sessions x ON x.session=q.sender
         JOIN exploration_sessions y ON y.session=q.recipient JOIN exploration_spaces a ON a.id=x.space
         JOIN exploration_spaces b ON b.id=y.space
         LEFT JOIN json_each(?3) batch ON batch.value=q.id
         WHERE (x.space=?1 OR y.space=?1) AND (?2 IS NULL OR
         (q.recipient=?2 AND q.answer IS NULL) OR (q.sender=?2 AND batch.key IS NOT NULL))
         ORDER BY batch.key ASC NULLS LAST, q.answered IS NULL DESC,coalesce(q.answered,q.asked) DESC,q.rowid DESC
         LIMIT ?4",params![space,session,ordered,limit],|r|Ok(json!({
             "id":string(r,0)?,"sender":string(r,1)?,"recipient":string(r,2)?,"question":string(r,3)?,"answer":opt(r,4)?,
             "asked":num(r,5)?,"answered":r.get::<_,Option<i64>>(6)?,"from":string(r,7)?,"to":string(r,8)?
         })))
}

// Use project facts, not matching titles or an agent's permission to read a discussion.
// Multiple originals and a confirmed proposal may point to the very same change.
fn related_changes(db: &Connection, space: &str) -> Result<Vec<Value>, SessionError> {
    rows(
        db,
        "WITH related(id) AS (SELECT change_id FROM exploration_change_homes WHERE space=?1)
        SELECT c.id,c.title,c.stage,c.created_at_ms,c.stage_entered_at_ms,i.title,c.stage_entry_times_json
          FROM related JOIN changes c ON c.id=related.id
          LEFT JOIN initiative_membership m ON m.change_id=c.id
          LEFT JOIN initiatives i ON i.initiative_id=m.initiative_id
         ORDER BY coalesce(c.stage_entered_at_ms,c.created_at_ms) DESC,c.id",
        [space],
        |r| Ok(json!({
            "id":string(r,0)?, "title":string(r,1)?, "stage":string(r,2)?,
            "created":r.get::<_,Option<i64>>(3)?, "entered":r.get::<_,Option<i64>>(4)?,
            "initiative":opt(r,5)?, "times":serde_json::from_str::<Value>(&string(r,6)?).ok()
        })),
    )
}

fn space(db: &Connection, id: &str) -> Result<Value, SessionError> {
    let sessions=rows(db,"SELECT l.session,s.title,l.source,l.inherited_gap,l.attached,s.status,
        (SELECT count(*) FROM exploration_prefix WHERE session=l.session), d.origin
        FROM exploration_sessions l JOIN sessions s ON s.id=l.session
        LEFT JOIN exploration_dispatches d ON d.session=l.session WHERE l.space=?1 ORDER BY l.attached,l.session",[id],
        |r|Ok(json!({"id":string(r,0)?,"title":opt(r,1)?,"source":opt(r,2)?,"gap":flag(r,3)?,"attached":num(r,4)?,
        "archived":string(r,5)?=="\"archived\"","inherited":num(r,6)?, "dispatchOrigin":opt(r,7)?})))?;
    let decisions = rows(
        db,
        "SELECT s.action,s.result,s.created FROM exploration_experiment_homes x
            JOIN exploration_steps s ON s.experiment=x.experiment
            WHERE x.space=?1 AND s.action IN ('retain','finalize')
            ORDER BY s.created DESC,s.rowid DESC",
        [id],
        |r| Ok(json!({"action":string(r,0)?,"version":string(r,1)?,"created":num(r,2)?})),
    )?;
    Ok(json!({
        "sessions":sessions, "changes":related_changes(db,id)?,
        "experiments":crate::experiment::list(db,id).map_err(persistence)?,
        "decisions": decisions, "notes":notes(db,id,500,false)?,
        "consultations":questions(db,id,None,&[])?
    }))
}

pub(super) fn excerpt(entry: &HistoryEntry, limit: usize) -> String {
    let event = &entry.event;
    if !event.content.is_empty() {
        return event.content.chars().take(limit).collect();
    }
    event
        .parts
        .iter()
        .filter(|p| p.kind == SessionMessagePartKind::Text)
        .flat_map(|p| p.text.chars())
        .take(limit)
        .collect()
}
pub(super) fn message(entry: &HistoryEntry, limit: usize) -> Value {
    let e = &entry.event;
    json!({"event":e.event_id,"kind":e.kind,"text":excerpt(entry,limit),"images":e.images.len(),"interrupted":e.interrupted})
}

fn search(
    db: &Connection,
    profile: Option<String>,
    query: String,
    session: Option<String>,
    before: Option<usize>,
) -> Result<Value, SessionError> {
    let needle = query.trim().to_lowercase();
    if needle.chars().count() > 128 || (needle.is_empty() && session.is_none()) {
        return Err(invalid());
    }
    let mut stmt=db.prepare("SELECT l.session,l.space,h.event_id,NULL,h.position,h.revision,l.attached,1 AS local
        FROM exploration_sessions l JOIN exploration_spaces s ON s.id=l.space JOIN session_history h ON h.session_id=l.session
        WHERE (?1 IS NULL OR s.owner=?1) AND (?2 IS NULL OR l.session=?2)
        UNION ALL
        SELECT l.session,l.space,v.event,v.id,p.ordinal,NULL,l.attached,0
        FROM exploration_sessions l JOIN exploration_spaces s ON s.id=l.space JOIN exploration_prefix p ON p.session=l.session
        JOIN exploration_versions v ON v.id=p.version WHERE (?1 IS NULL OR s.owner=?1) AND (?2 IS NULL OR l.session=?2)
        ORDER BY 7 DESC,1,8 DESC,5 DESC LIMIT 201 OFFSET ?3").map_err(persistence)?;
    let skip = before.unwrap_or_default();
    let mut rows = stmt
        .query(params![
            profile,
            session,
            i64::try_from(skip).map_err(persistence)?
        ])
        .map_err(persistence)?;
    let mut results = Vec::new();
    let mut next = None;
    let mut unique = BTreeSet::new();
    let mut consumed = 0;
    while let Some(row) = rows.next().map_err(persistence)? {
        if consumed == 200 || results.len() == 20 {
            next = Some(skip + consumed);
            break;
        }
        consumed += 1;
        let id = string(row, 0).map_err(persistence)?;
        let version = row.get::<_, Option<i64>>(3).map_err(persistence)?;
        let (source, entry, revision) = if let Some(v) = version {
            let (origin, m) = lineage::version(db, v, false)?;
            (origin, m.entry, m.revision as i64)
        } else {
            let payload = db
                .query_row(
                    "SELECT payload FROM session_history WHERE session_id=?1 AND event_id=?2",
                    params![id, string(row, 2).map_err(persistence)?],
                    |r| r.get(0),
                )
                .map_err(persistence)?;
            (
                id.clone(),
                storage::decode_entry(payload)?,
                num(row, 5).map_err(persistence)?,
            )
        };
        if !unique.insert((source.clone(), entry.event.event_id.clone(), revision)) {
            continue;
        }
        let body = excerpt(&entry, 100_000);
        let lower = body.to_lowercase();
        if let Some(pos) = lower.find(&needle) {
            let first = lower[..pos].chars().count().saturating_sub(170);
            let mut value = message(&entry, 0);
            value["text"] = json!(body.chars().skip(first).take(640).collect::<String>());
            value["session"] = json!(id);
            value["space"] = json!(string(row, 1).map_err(persistence)?);
            value["source"] = json!(source);
            value["revision"] = json!(revision);
            results.push(value)
        }
    }
    Ok(json!({"results":results,"next":next}))
}

pub(super) fn query(db: &Connection, query: ExplorationQuery) -> Result<Value, SessionError> {
    match query {
        ExplorationQuery::Index => index(db),
        ExplorationQuery::Catalog => relations::catalog(db),
        ExplorationQuery::AgentContent {
            session,
            query: request,
        } => {
            let (space,experiment) = match request.as_ref() {
                ExplorationQuery::Workspace { space, experiment, .. } => (space,experiment.clone()),
                ExplorationQuery::Artifact { space, version, .. } => (space,db.query_row(
                    "SELECT w.experiment FROM exploration_editions e JOIN exploration_works w ON w.id=e.artifact WHERE e.id=?1",
                    [version], |r|r.get(0)).map_err(persistence)?),
                _ => return Err(invalid()),
            };
            relations::check_access(db, &session, space, Some(&experiment))?;
            self::query(db, *request)
        }
        ExplorationQuery::PreviewSurface { space } => Ok(json!({
            "experiments": crate::experiment::list(db, &space).map_err(persistence)?,
        })),
        ExplorationQuery::Space { space: id } => space(db, &id),
        ExplorationQuery::Search {
            profile,
            session,
            query,
            before,
        } => search(db, profile, query, session, before),
        ExplorationQuery::Workspace {
            space,
            experiment,
            revision,
            mode,
        } => crate::experiment::workspace(db, &space, &experiment, revision, mode)
            .map_err(persistence),
        ExplorationQuery::Artifact {
            space,
            version,
            mode,
        } => crate::experiment::detail(db, &space, &version, mode).map_err(persistence),
        ExplorationQuery::Source { note } => {
            let version = db
                .query_row(
                    "SELECT version FROM exploration_notes WHERE id=?1",
                    [note],
                    |r| r.get(0),
                )
                .map_err(persistence)?;
            let (source, m) = lineage::version(db, version, false)?;
            let mut value = message(&m.entry, 12000);
            value["source"] = json!(source);
            value["revision"] = json!(m.revision);
            Ok(value)
        }
    }
}
