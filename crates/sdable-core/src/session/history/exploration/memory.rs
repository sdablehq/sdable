use super::*;
#[derive(Clone, Debug)]
pub struct Experience {
    pub context: Value,
    pub profile: String,
    pub through: Option<i64>,
}

struct ActivityBatch {
    cues: Vec<Value>,
    replies: Vec<String>,
    through: Option<i64>,
}

fn recent(
    db: &Connection,
    session: &str,
    owner: &str,
    after: i64,
) -> Result<ActivityBatch, SessionError> {
    let mut stmt=db.prepare("SELECT a.seq,a.space,s.title,a.session,a.kind,a.created,a.event FROM exploration_activity a
        JOIN exploration_spaces s ON s.id=a.space WHERE s.owner=?1 AND a.seq>?2
         AND ((a.kind='reply' AND a.session=?3) OR (a.kind<>'reply' AND a.session<>?3))
        ORDER BY a.seq LIMIT 16").map_err(persistence)?;
    let mut rows = stmt
        .query(params![owner, after, session])
        .map_err(persistence)?;
    let mut cues = BTreeMap::new();
    let mut replies = Vec::new();
    let mut through = None;
    while let Some(r) = rows.next().map_err(persistence)? {
        let seq: i64 = r.get(0).map_err(persistence)?;
        let space: String = r.get(1).map_err(persistence)?;
        let source: String = r.get(3).map_err(persistence)?;
        let kind: String = r.get(4).map_err(persistence)?;
        let event: Option<String> = r.get(6).map_err(persistence)?;
        if kind == "reply" {
            replies.push(event.ok_or_else(invalid)?);
            through = Some(seq);
            if replies.len() == read::CONSULTATIONS_PER_TURN {
                break;
            }
            continue;
        }
        let snippet = if kind == "experiment" {
            db.query_row(
                "SELECT title FROM exploration_experiments WHERE id=?1",
                [&event],
                |r| r.get::<_, String>(0),
            )
            .optional()
            .map_err(persistence)?
        } else if kind == "note" {
            db.query_row(
                "SELECT substr(body,1,350) FROM exploration_notes WHERE id=?1",
                [&event],
                |r| r.get::<_, String>(0),
            )
            .optional()
            .map_err(persistence)?
        } else {
            db.query_row(
                "SELECT payload FROM session_history WHERE session_id=?1 AND event_id=?2",
                params![source, event],
                |r| r.get::<_, Vec<u8>>(0),
            )
            .optional()
            .map_err(persistence)?
            .map(storage::decode_entry)
            .transpose()?
            .map(|e| read::excerpt(&e, 350))
        };
        let key = (space.clone(), source.clone());
        let group = cues.entry(key).or_insert_with(Vec::new);
        group.push(json!({"space":space,"title":r.get::<_,String>(2).map_err(persistence)?,"session":source,"kind":kind,
            "time":r.get::<_,i64>(5).map_err(persistence)?,"event":event,"excerpt":snippet}));
        through = Some(seq);
    }
    Ok(ActivityBatch {
        cues: cues.into_values().map(Value::Array).collect(),
        replies,
        through,
    })
}

pub(super) fn prepare(
    db: &Connection,
    id: &SessionId,
    first: bool,
) -> Result<Option<Experience>, SessionError> {
    let session = id.as_str();
    let Some((space,profile,name,title,cursor,gap))=db.query_row(
        "SELECT s.id,s.owner,p.name,s.title,l.delivered,l.inherited_gap FROM exploration_sessions l
         JOIN exploration_spaces s ON s.id=l.space JOIN exploration_profiles p ON p.id=s.owner
         WHERE l.session=?1 AND NOT s.archived AND NOT p.retired",[session],
        |r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?,r.get::<_,String>(3)?,r.get::<_,i64>(4)?,r.get::<_,bool>(5)?))
    ).optional().map_err(persistence)? else{return Ok(None)};
    let ActivityBatch {
        cues,
        replies,
        through,
    } = recent(db, session, &profile, cursor)?;
    let mut notes = read::notes(db, &space, 8, true)?;
    for n in &mut notes {
        if let Some(body) = n["text"].as_str() {
            n["text"] = json!(body.chars().take(500).collect::<String>())
        }
    }
    let mut questions = read::questions(db, &space, Some(session), &replies)?;
    for q in &mut questions {
        for key in ["question", "answer"] {
            if let Some(body) = q[key].as_str() {
                q[key] = json!(body.chars().take(800).collect::<String>())
            }
        }
    }
    let mut context = json!({"space":space,"title":title,"session":session,"profile":profile,"name":name,"notes":notes,
        "experiments":crate::experiment::recent(db,&space).map_err(persistence)?,"otherSessions":cues,"consultations":questions});
    if first {
        let count = db
            .query_row(
                "SELECT count(*) FROM exploration_prefix WHERE session=?1",
                [session],
                |r| r.get::<_, i64>(0),
            )
            .map_err(persistence)?;
        let start = (count - 20).max(0);
        let mut inherited = Vec::new();
        let mut budget: usize = 10000;
        for ordinal in (start + 1..=count).rev() {
            if budget == 0 {
                break;
            }
            let (version,author):(i64,Option<String>)=db.query_row("SELECT v.id,v.author FROM exploration_prefix p JOIN exploration_versions v ON v.id=p.version WHERE p.session=?1 AND p.ordinal=?2",params![session,ordinal],|r|Ok((r.get(0)?,r.get(1)?))).map_err(persistence)?;
            let (source, m) = lineage::version(db, version, false)?;
            let mut value = read::message(&m.entry, budget.min(2000));
            if let Some(body) = value["text"].as_str() {
                budget = budget.saturating_sub(body.chars().count());
            }
            value["source"] = json!(source);
            value["authorProfile"] = json!(author);
            inherited.push(value)
        }
        inherited.reverse();
        context["inherited"] =
            json!({"messageCount":count,"knownGap":gap,"recentTextOnly":inherited});
    }
    Ok(Some(Experience {
        context,
        profile,
        through,
    }))
}
