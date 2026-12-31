use super::*;
use rusqlite::{Params, Row};

fn rows<T>(
    db: &Connection,
    sql: &str,
    args: impl Params,
    convert: impl FnMut(&Row<'_>) -> rusqlite::Result<T>,
) -> Result<Vec<T>, SessionError> {
    db.prepare(sql)
        .map_err(persistence)?
        .query_map(args, convert)
        .map_err(persistence)?
        .collect::<rusqlite::Result<Vec<T>>>()
        .map_err(persistence)
}

fn ids(db: &Connection, sql: &str, key: &str) -> Result<Vec<String>, SessionError> {
    rows(db, sql, [key], |r| r.get(0))
}

pub(super) fn point_current(db: &Connection, id: &str) -> Result<bool, SessionError> {
    db.query_row("SELECT NOT EXISTS(SELECT 1 FROM idea_sources a JOIN idea_points p ON p.id=a.point
        LEFT JOIN session_history h ON h.session_id=p.session AND h.event_id=a.event AND h.revision=a.revision AND h.origin<>'stream'
        WHERE a.point=?1 AND h.event_id IS NULL)",[id],|r|r.get(0)).map_err(persistence)
}

pub(super) fn topic_visible(
    db: &Connection,
    id: &str,
    sessions: &BTreeSet<String>,
) -> Result<bool, SessionError> {
    let refs = ids(db, "SELECT session FROM idea_provenance WHERE topic=?1", id)?;
    if refs.is_empty() || !refs.iter().all(|s| sessions.contains(s)) {
        return Ok(false);
    }
    for p in ids(db, "SELECT point FROM idea_members WHERE topic=?1", id)? {
        if !point_current(db, &p)? {
            return Ok(false);
        }
    }
    Ok(true)
}

fn string(r: &Row<'_>, i: usize) -> rusqlite::Result<String> {
    r.get(i)
}
fn num(r: &Row<'_>, i: usize) -> rusqlite::Result<i64> {
    r.get(i)
}

// Keep session badges and the library in sync when a source is revised or removed.
const VISIBLE_POINTS: &str = "
        FROM idea_points p JOIN idea_sessions s ON p.session=s.id
        JOIN idea_threads t ON t.point=p.id LEFT JOIN idea_sources s0 ON s0.point=p.id AND s0.ordinal=0
        LEFT JOIN session_history h0 ON h0.session_id=p.session AND h0.event_id=s0.event
        WHERE (h0.position IS NOT NULL OR t.note_position IS NOT NULL) AND (?1 IS NULL OR p.session=?1) AND NOT EXISTS (SELECT 1 FROM idea_sources a
        LEFT JOIN session_history h ON h.session_id=p.session AND h.event_id=a.event AND h.revision=a.revision AND h.origin<>'stream'
        WHERE a.point=p.id AND h.event_id IS NULL)";

const CURRENT_TOPICS: &str = "NOT EXISTS (SELECT 1 FROM idea_members m JOIN idea_points p ON p.id=m.point JOIN idea_sources a ON a.point=p.id
        LEFT JOIN session_history h ON h.session_id=p.session AND h.event_id=a.event AND h.revision=a.revision AND h.origin<>'stream'
        WHERE m.topic=t.id AND h.event_id IS NULL)";

fn idea_counts(db: &Connection) -> Result<Value, SessionError> {
    // Count the two sets independently. A point may have several topics or none.
    let counts = rows(
        db,
        &format!(
            "WITH points AS (SELECT p.id,p.session {VISIBLE_POINTS}),
             topics AS (
                SELECT t.id FROM idea_topics t WHERE {CURRENT_TOPICS}
                AND NOT EXISTS (SELECT 1 FROM idea_provenance ref
                    LEFT JOIN idea_sessions s ON s.id=ref.session
                    WHERE ref.topic=t.id AND s.id IS NULL)
             )
             SELECT p.session,count(DISTINCT p.id),count(DISTINCT t.id)
             FROM points p
             LEFT JOIN idea_members m ON m.point=p.id
             LEFT JOIN idea_provenance ref ON ref.topic=m.topic AND ref.session=p.session
             LEFT JOIN topics t ON t.id=ref.topic
             GROUP BY p.session"
        ),
        [rusqlite::types::Null],
        |r| {
            Ok((
                string(r, 0)?,
                json!({"points":num(r, 1)?, "topics":num(r, 2)?}),
            ))
        },
    )?;
    Ok(Value::Object(counts.into_iter().collect()))
}

fn library(
    db: &Connection,
    session: Option<&str>,
    agent: bool,
    search: &str,
) -> Result<Value, SessionError> {
    let allowed = visible_sessions(
        db,
        if agent {
            Some(session.ok_or_else(invalid)?)
        } else {
            None
        },
    )?;
    if session.is_some_and(|s| !allowed.contains(s)) {
        return Err(invalid());
    }
    let needle = search.trim().to_lowercase();
    let local = session.filter(|_| needle.is_empty());
    let mut topics = Vec::new();
    let mut selected = BTreeSet::new();
    let mut matched = BTreeSet::new();
    let mut membership = std::collections::BTreeMap::<String, Vec<String>>::new();
    let candidates = rows(
        db,
        &format!("SELECT id,title,summary,revision,manual,CASE WHEN ?2 THEN '[]' ELSE prior END,
        (SELECT json_group_array(session) FROM idea_provenance WHERE topic=t.id),
        (SELECT json_group_array(point) FROM idea_members WHERE topic=t.id)
        FROM idea_topics t WHERE (?1 IS NULL OR t.id IN (SELECT topic FROM idea_provenance WHERE session=?1))
        AND {CURRENT_TOPICS} ORDER BY t.rowid DESC"),
        params![local,agent],
        |r| {
            Ok((
                string(r, 0)?,
                string(r, 1)?,
                string(r, 2)?,
                num(r, 3)?,
                r.get::<_, bool>(4)?,
                string(r, 5)?,string(r,6)?,string(r,7)?,
            ))
        },
    )?;
    for (id, title, summary, revision, manual, prior, refs, members) in candidates {
        let refs: Vec<String> = serde_json::from_str(&refs).map_err(persistence)?;
        if refs.is_empty() || !refs.iter().all(|s| allowed.contains(s)) {
            continue;
        }
        let members: Vec<String> = serde_json::from_str(&members).map_err(persistence)?;
        if agent && members.is_empty() {
            continue;
        }
        for p in &members {
            membership.entry(p.clone()).or_default().push(id.clone());
        }
        if !needle.is_empty()
            && [title.as_str(), summary.as_str()]
                .iter()
                .any(|s| s.to_lowercase().contains(&needle))
        {
            matched.insert(id.clone());
            selected.extend(members.iter().cloned());
        }
        let prior: Value = if agent {
            json!([])
        } else {
            serde_json::from_str(&prior).map_err(persistence)?
        };
        topics.push(json!({"id":id,"title":title,"summary":summary,"revision":revision,"manual":manual,"prior":prior,"members":members}));
    }
    let mut points = Vec::new();
    let mut discrete = Vec::new();
    let mut visible = BTreeSet::new();
    let candidates = rows(
        db,
        &format!("SELECT p.id,p.session,p.body,p.recorder,p.revision,p.created,CASE WHEN ?2 THEN '[]' ELSE p.prior END,s.title,
        (SELECT json_group_array(json_object('event',event,'revision',revision,'speaker',speaker) ORDER BY ordinal)
         FROM idea_sources WHERE point=p.id),
        (SELECT json_group_array(b) FROM idea_links WHERE a=p.id),
        (SELECT json_group_array(a) FROM idea_links WHERE b=p.id),
        t.parent,t.manual_body,t.manual_parent,coalesce(h0.position,t.note_position),t.source_offset,p.rowid
        {VISIBLE_POINTS} ORDER BY p.rowid DESC"),
        params![local,agent],
        |r| {
            Ok((
                string(r, 0)?,
                string(r, 1)?,
                string(r, 2)?,
                string(r, 3)?,
                num(r, 4)?,
                num(r, 5)?,
                string(r, 6)?,
                r.get::<_, Option<String>>(7)?,string(r,8)?,string(r,9)?,string(r,10)?,
                r.get::<_,Option<String>>(11)?,r.get::<_,bool>(12)?,r.get::<_,bool>(13)?,num(r,14)?,num(r,15)?,num(r,16)?,
            ))
        },
    )?;
    for (
        id,
        source,
        body,
        recorder,
        revision,
        created,
        prior,
        title,
        sources,
        left,
        right,
        parent,
        manual_body,
        manual_parent,
        position,
        offset,
        sequence,
    ) in candidates
    {
        if !allowed.contains(&source) {
            continue;
        }
        let sources: Vec<Value> = serde_json::from_str(&sources).map_err(persistence)?;
        let current = session == Some(source.as_str());
        let groups = membership.remove(&id).unwrap_or_default();
        if current && groups.is_empty() {
            discrete.push(id.clone());
        }
        if !needle.is_empty() && !selected.contains(&id) && !body.to_lowercase().contains(&needle) {
            continue;
        }
        if agent && needle.is_empty() && !current {
            continue;
        }
        if agent && !needle.is_empty() && points.len() >= 50 {
            continue;
        }
        matched.extend(groups.iter().cloned());
        let mut related: Vec<String> = serde_json::from_str(&left).map_err(persistence)?;
        related.extend(serde_json::from_str::<Vec<String>>(&right).map_err(persistence)?);
        let prior: Value = if agent {
            json!([])
        } else {
            serde_json::from_str(&prior).map_err(persistence)?
        };
        visible.insert(id.clone());
        points.push(json!({"id":id,"session":source,"sessionTitle":title,"body":body,"recorder":recorder,"revision":revision,"created":created,"prior":prior,"topics":groups,"sources":sources,"related":related,"parent":parent,"manualBody":manual_body,"manualParent":manual_parent,"position":position,"offset":offset,"sequence":sequence}));
    }
    for p in &mut points {
        if p["parent"].as_str().is_some_and(|id| !visible.contains(id)) {
            p["parent"] = Value::Null;
        }
        if let Some(links) = p["related"].as_array_mut() {
            links.retain(|k| k.as_str().is_some_and(|s| visible.contains(s)));
        }
    }
    if !needle.is_empty() || agent {
        topics.retain(|t| t["id"].as_str().is_some_and(|s| matched.contains(s)));
    }
    let mut value = json!({"points":points,"topics":topics,"discrete":discrete});
    if !agent {
        value["work"]=json!(rows(db,"SELECT 'space',v.id,v.title FROM exploration_sessions l JOIN exploration_spaces v ON v.id=l.space WHERE l.session=?1
        UNION SELECT 'experiment',id,title FROM exploration_experiments WHERE source=?1
        UNION SELECT 'change',c.id,c.title FROM changes c JOIN exploration_change_origins o ON o.change_id=c.id WHERE o.source=?1
        UNION SELECT 'change',c.id,c.title FROM changes c JOIN idea_sessions s ON s.subject_kind='change' AND s.subject_key=c.id WHERE s.id=?1",
        [session],|r|Ok(json!({"kind":string(r,0)?,"id":string(r,1)?,"title":string(r,2)?})))?);
        value["status"] = json!(rows(
            db,
            "SELECT state,count(*) FROM idea_batches WHERE session=?1 AND state<>'done' GROUP BY state",
            [session],
            |r| Ok(json!({"state":string(r,0)?,"count":num(r,1)?}))
        )?);
    }
    Ok(value)
}

fn messages(
    db: &Connection,
    session: &str,
    before: Option<i64>,
    event: Option<&str>,
    batch: Option<bool>,
    recent: bool,
) -> Result<Value, SessionError> {
    visible_sessions(db, Some(session))?;
    let limit = if batch.is_some() {
        12
    } else if recent {
        8
    } else {
        24
    };
    let order = if batch.is_some() { "ASC" } else { "DESC" };
    let entries=rows(db,&format!("SELECT h.event_id,h.position,h.revision,h.payload FROM session_history h LEFT JOIN idea_batches b
        ON b.session=h.session_id AND b.event=h.event_id AND h.revision=b.revision
        WHERE h.session_id=?1 AND h.origin<>'stream' AND (?2 IS NULL OR h.position<?2) AND (?3 IS NULL OR h.event_id=?3)
        AND (?4 IS NULL OR (?4=0 AND b.state='pending') OR (?4=1 AND b.state='review'))
        ORDER BY h.position {order} LIMIT ?5"),
        params![session,before,event,batch,(limit+1) as i64],|r|Ok((string(r,0)?,num(r,1)?,num(r,2)?,r.get::<_,Vec<u8>>(3)?)))?;
    let mut out = Vec::new();
    let mut covered = Vec::new();
    let mut next = None;
    let mut remaining = match batch {
        Some(true) => 20000,
        Some(false) => 110000,
        None => usize::MAX,
    };
    let mut previous = None;
    for (id, pos, revision, payload) in entries.iter().take(limit) {
        if recent && out.len() == 2 {
            break;
        }
        if let Some((speaker, text)) = message(payload.clone())? {
            let mut entry =
                json!({"event":id,"revision":revision,"position":pos,"speaker":speaker});
            if !recent {
                entry["text"] = json!(text);
            }
            if batch.is_some() {
                let size = entry.to_string().len() + 1;
                if size > remaining && !covered.is_empty() {
                    next = previous;
                    break;
                }
                if size > remaining && batch == Some(true) {
                    entry["text"] = Value::Null;
                    entry["readOriginal"] = json!(true);
                }
                remaining = remaining.saturating_sub(size);
            }
            out.push(entry);
        }
        previous = Some(*pos);
        if entries.len() > limit {
            next = previous;
        }
        covered.push((id, *revision));
    }
    let mut background = Vec::new();
    if batch == Some(false) && !covered.is_empty() {
        let rows=rows(db,"SELECT h.payload FROM idea_batches b JOIN session_history h ON b.session=h.session_id AND b.event=h.event_id AND b.revision=h.revision
          WHERE b.session=?1 AND b.state IN ('done','review') AND h.position<?2 AND h.origin='local' ORDER BY h.position DESC LIMIT 2",
          params![session,entries[0].1],|r|r.get::<_,Vec<u8>>(0))?;
        for row in rows.into_iter().rev() {
            if let Some((speaker, text)) = message(row)? {
                let entry = json!({"speaker":speaker,"text":text});
                if entry.to_string().len() <= 8000 {
                    background.push(entry);
                }
            }
        }
    }
    Ok(json!({"messages":out,"next":next,"covered":covered,"background":background}))
}

pub(super) fn query(db: &Connection, query: IdeaQuery) -> Result<Value, SessionError> {
    match query {
        IdeaQuery::IdeaCounts => idea_counts(db),
        IdeaQuery::QueueState => serde_json::to_value(queue_state(db)?).map_err(persistence),
        IdeaQuery::Library {
            session,
            agent,
            search,
        } => library(db, session.as_ref().map(SessionId::as_str), agent, &search),
        IdeaQuery::Recent { session } => messages(db, session.as_str(), None, None, None, true),
        IdeaQuery::Messages {
            session,
            before,
            event,
        } => messages(db, session.as_str(), before, event.as_deref(), None, false),
        IdeaQuery::Batch { session, review } => {
            messages(db, session.as_str(), None, None, Some(review), false)
        }
    }
}
