use super::*;

fn require(count: usize) -> Result<(), SessionError> {
    if count == 1 { Ok(()) } else { Err(invalid()) }
}
pub(super) fn active(db: &Connection, space: &str) -> Result<String, SessionError> {
    db.query_row(
        "SELECT owner FROM exploration_spaces WHERE id=?1 AND NOT archived",
        [space],
        |r| r.get(0),
    )
    .optional()
    .map_err(persistence)?
    .ok_or_else(invalid)
}
fn available(db: &Connection, profile: &str) -> Result<(), SessionError> {
    if db
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM exploration_profiles WHERE id=?1 AND NOT retired)",
            [profile],
            |r| r.get(0),
        )
        .map_err(persistence)?
    {
        Ok(())
    } else {
        Err(invalid())
    }
}
pub(super) fn participated(db: &Connection, session: &str) -> Result<(), SessionError> {
    db.execute("UPDATE exploration_profiles SET participated=1 WHERE id=(SELECT owner FROM exploration_spaces s JOIN exploration_sessions l ON l.space=s.id WHERE l.session=?1)",[session]).map_err(persistence)?;
    Ok(())
}
fn new_owner(db: &Connection, target: &str) -> Result<String, SessionError> {
    let id = format!("profile:{target}");
    let n = db
        .query_row("SELECT count(*) FROM exploration_profiles", [], |r| {
            r.get::<_, u32>(0)
        })
        .map_err(persistence)?;
    let n = n as usize;
    let names = [
        "Nova", "Alex", "Mira", "Leo", "Iris", "Kai", "Theo", "Aya", "Remy", "Eli", "Ada", "Luca",
    ];
    for i in n..=2 * n + 1 {
        let base = names[i % names.len()];
        let name = if i < names.len() {
            base.to_string()
        } else {
            format!("{base} {}", 1 + i / names.len())
        };
        if db.execute("INSERT INTO exploration_profiles(id,name) VALUES(?1,?2) ON CONFLICT(name) DO NOTHING",params![id,name]).map_err(persistence)?==1{return Ok(id)}
    }
    Err(invalid())
}
fn attach(
    db: &Connection,
    space: &str,
    source: &str,
    target: &str,
    stamp: i64,
) -> Result<(), SessionError> {
    let owner = active(db, space)?;
    let fork = (source != target).then_some(source);
    db.execute(
        "INSERT INTO exploration_sessions(session,space,source,inherited_gap,delivered,attached)
        VALUES(?1,?2,?3,EXISTS(SELECT 1 FROM session_history_gaps WHERE session_id=?3)
          OR EXISTS(SELECT 1 FROM exploration_sessions WHERE session=?3 AND inherited_gap),
          COALESCE((SELECT MAX(seq) FROM exploration_activity),0),?4)",
        params![target, space, fork, stamp],
    )
    .map_err(persistence)?;
    if fork.is_some() {
        lineage::fork(db, source, target)?;
    }
    db.execute("UPDATE exploration_spaces SET provisional=0 WHERE owner=?1 AND (SELECT count(*) FROM exploration_spaces WHERE owner=?1)>1",[owner]).map_err(persistence)?;
    Ok(())
}

fn actor(db: &Connection, session: &str) -> Result<String, SessionError> {
    Ok(db.query_row("SELECT s.owner FROM exploration_sessions l JOIN exploration_spaces s ON s.id=l.space WHERE l.session=?1",[session],|r|r.get(0)).optional().map_err(persistence)?.unwrap_or_else(||format!("session:{session}")))
}

struct Note<'a> {
    space: &'a str,
    kind: &'a str,
    body: &'a str,
    replaces: Option<&'a str>,
    quote: Option<&'a str>,
    event: Option<&'a str>,
}

fn note(db: &Connection, edit: &Edit, item: Note<'_>, stamp: i64) -> Result<(), SessionError> {
    active(db, item.space)?;
    let source = edit.source.as_ref().map(SessionId::as_str);
    let recorder = if edit.agent {
        actor(db, source.ok_or_else(invalid)?)?
    } else {
        "human".into()
    };
    let version = source
        .map(|s| lineage::citation(db, s, item.event, edit.agent))
        .transpose()?
        .flatten();
    let mut proposer = recorder.clone();
    if edit.agent && item.quote.is_some() {
        let (_, message) = lineage::version(db, version.ok_or_else(invalid)?, false)?;
        let e = message.entry.event;
        let quote = text(item.quote.ok_or_else(invalid)?, 2000)?;
        if e.kind != SessionEventKind::UserMessage
            || e.source != Some(SessionMessageSource::Composer)
            || !e.content.contains(quote)
        {
            return Err(invalid());
        }
        proposer = "human".into();
    }
    if let Some(replaces) = item.replaces {
        let _: String = db
            .query_row(
                "SELECT id FROM exploration_notes WHERE id=?1 AND space=?2",
                params![replaces, item.space],
                |r| r.get(0),
            )
            .map_err(persistence)?;
    }
    db.execute("INSERT INTO exploration_notes(id,space,kind,body,by_user,recorder,proposer,source,version,replaces,created)
        VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)",
        params![edit.id,item.space,item.kind,text(item.body,4000)?,!edit.agent,recorder,proposer,source,version,item.replaces,stamp]).map_err(persistence)?;
    db.execute("INSERT INTO exploration_activity(session,space,kind,event,created) VALUES(?1,?2,'note',?3,?4)",
        params![source.unwrap_or(""),item.space,edit.id,stamp]).map_err(persistence)?;
    Ok(())
}

pub(super) fn commit(db: &Connection, edit: &Edit) -> Result<(), SessionError> {
    use ExplorationAction::*;
    let id = &edit.target;
    let stamp = now()?;
    let session = || {
        edit.source
            .as_ref()
            .map(SessionId::as_str)
            .ok_or_else(invalid)
    };
    if edit.agent {
        participated(db, session()?)?
    }
    match &edit.action {
        SetRelation {
            from,
            space,
            experiment,
            change,
            linked,
        } => {
            relations::update(
                db,
                from.as_deref(),
                space.as_deref(),
                experiment.as_deref(),
                change.as_deref(),
                *linked,
            )?;
        }
        Experiment(operation) => {
            let inherited;
            let operation = if edit.agent
                && let crate::experiment::Operation::StartExperiment { space, title } =
                    operation.as_ref()
                && space.is_empty()
            {
                let home = db
                    .query_row(
                        "SELECT space FROM exploration_sessions WHERE session=?1",
                        [session()?],
                        |r| r.get(0),
                    )
                    .optional()
                    .map_err(persistence)?
                    .unwrap_or_default();
                inherited = crate::experiment::Operation::StartExperiment {
                    space: home,
                    title: title.clone(),
                };
                &inherited
            } else {
                operation.as_ref()
            };
            if !operation.space().is_empty() {
                active(db, operation.space())?;
            }
            let source = edit.source.as_ref().map(SessionId::as_str);
            let mut recorder = "human".to_string();
            let mut citation = None;
            if edit.agent {
                let s = session()?;
                relations::check_access(db, s, operation.space(), operation.experiment())?;
                recorder = actor(db, s)?;
                citation = lineage::citation(db, s, None, true)?;
                if operation.needs_confirmation() {
                    let (author, message) =
                        lineage::version(db, citation.ok_or_else(invalid)?, false)?;
                    let event = message.entry.event;
                    let quote = text(operation.quote().ok_or_else(invalid)?, 2000)?;
                    if author != s
                        || event.kind != SessionEventKind::UserMessage
                        || event.source != Some(SessionMessageSource::Composer)
                        || !event.content.contains(quote)
                    {
                        return Err(invalid());
                    }
                }
            } else if operation.quote().is_some() {
                return Err(invalid());
            }
            operation
                .apply(
                    db,
                    id,
                    crate::experiment::Origin {
                        source,
                        recorder: &recorder,
                        citation,
                        stamp,
                    },
                )
                .map_err(persistence)?;
        }
        Create {
            title,
            profile,
            idea,
            ..
        } => {
            let owner = match profile {
                Some(p) => {
                    available(db, p)?;
                    p.clone()
                }
                None => new_owner(db, id)?,
            };
            db.execute("INSERT INTO exploration_spaces(id,owner,title,created,provisional) VALUES(?1,?2,?3,?4,?5)",
                params![id,owner,title.trim(),stamp,profile.is_none()]).map_err(persistence)?;
            attach(db, id, session()?, id, stamp)?;
            if let Some(body) = idea {
                note(
                    db,
                    edit,
                    Note {
                        space: id,
                        kind: "idea",
                        body,
                        replaces: None,
                        quote: None,
                        event: None,
                    },
                    stamp,
                )?;
            }
        }
        Continue { space, fresh, .. } => {
            let source = session()?;
            if *fresh {
                // Same Profile and model, independent provider thread and no forked history.
                let linked = db.query_row(
                    "SELECT EXISTS(SELECT 1 FROM exploration_sessions WHERE session=?1 AND space=?2)",
                    params![source, space], |r|r.get::<_,bool>(0)
                ).map_err(persistence)?;
                if (!space.is_empty() && !linked) || source == id {
                    return Err(invalid());
                }
                if !space.is_empty() {
                    attach(db, space, id, id, stamp)?;
                }
                db.execute(
                    "INSERT INTO exploration_dispatches(session,origin) VALUES(?1,?2)",
                    params![id, source],
                )
                .map_err(persistence)?;
            } else {
                attach(db, space, source, id, stamp)?;
            }
        }
        Assign { space, profile } => {
            available(db, profile)?;
            let old = active(db, space)?;
            if profile == &old {
                return Err(invalid());
            }
            require(db.execute("UPDATE exploration_spaces SET owner=?2,provisional=0 WHERE id=?1 AND provisional AND NOT EXISTS(
                SELECT 1 FROM exploration_profiles WHERE id=?3 AND participated) AND NOT EXISTS(
                SELECT 1 FROM exploration_spaces WHERE owner=?3 AND id<>?1) AND NOT EXISTS(
                SELECT 1 FROM exploration_sessions l JOIN exploration_consultations q ON q.recipient=l.session OR q.sender=l.session WHERE l.space=?1)
                AND NOT EXISTS(SELECT 1 FROM exploration_sessions l JOIN turns t ON t.session_id=l.session WHERE l.space=?1 AND t.finished_at_ms IS NULL)",
                params![space,profile,old]).map_err(persistence)?)?;
            db.execute(
                "UPDATE exploration_profiles SET retired=1 WHERE id=?1",
                [old],
            )
            .map_err(persistence)?;
            db.execute("UPDATE exploration_sessions SET delivered=(SELECT coalesce(max(seq),0) FROM exploration_activity) WHERE space=?1",[space]).map_err(persistence)?;
        }
        Mark {
            space,
            pinned,
            archived,
            waiting,
        } => {
            if *archived == Some(false) {
                db.execute(
                    "UPDATE exploration_profiles SET retired=0
                     WHERE id=(SELECT owner FROM exploration_spaces WHERE id=?1 AND archived)",
                    [space],
                )
                .map_err(persistence)?;
            }
            require(db.execute("UPDATE exploration_spaces SET pinned=coalesce(?2,pinned),archived=coalesce(?3,archived),waiting=coalesce(?4,waiting)
                WHERE id=?1 AND (coalesce(?3,archived)=1 OR owner IN (SELECT id FROM exploration_profiles WHERE NOT retired))",
                params![space,pinned,archived,waiting]).map_err(persistence)?)?;
        }
        Rename { profile, name } => {
            require(
                db.execute(
                    "UPDATE exploration_profiles SET name=?2 WHERE id=?1 AND NOT retired",
                    params![profile, text(name, 48)?],
                )
                .map_err(persistence)?,
            )?;
        }
        Retire { profile } => {
            require(db.execute("UPDATE exploration_profiles SET retired=1 WHERE id=?1 AND NOT EXISTS(SELECT 1 FROM exploration_spaces WHERE owner=?1 AND NOT archived)",[profile]).map_err(persistence)?)?;
        }
        Relocate { note, from, space } => {
            active(db, from)?;
            active(db, space)?;
            if from == space {
                return Err(invalid());
            }
            let changed = db
                .execute(
                    "WITH RECURSIVE revisions(id) AS (
                   SELECT id FROM exploration_notes WHERE id=?1 AND space=?2 AND NOT EXISTS (
                     SELECT 1 FROM exploration_notes WHERE replaces=?1)
                   UNION SELECT n.replaces FROM exploration_notes n JOIN revisions r ON n.id=r.id
                     WHERE n.space=?2 AND n.replaces IS NOT NULL)
                 UPDATE exploration_notes SET space=?3 WHERE id IN (SELECT id FROM revisions)",
                    params![note, from, space],
                )
                .map_err(persistence)?;
            if changed == 0 {
                return Err(invalid());
            }
            db.execute(
                "UPDATE exploration_activity SET space=?1 WHERE space=?2 AND kind='note'
                 AND event IN (SELECT id FROM exploration_notes WHERE space=?1)",
                params![space, from],
            )
            .map_err(persistence)?;
            db.execute(
                "INSERT INTO exploration_activity(session,space,kind,event,created) VALUES('',?1,'note',?2,?3)",
                params![space,note,stamp],
            ).map_err(persistence)?;
        }
        Record {
            space,
            category,
            text: body,
            replaces,
            quote,
            event,
        } => {
            note(
                db,
                edit,
                Note {
                    space,
                    kind: if category == "agreement" {
                        "idea"
                    } else {
                        category
                    },
                    body,
                    replaces: replaces.as_deref(),
                    quote: quote.as_deref(),
                    event: event.as_deref(),
                },
                stamp,
            )?;
        }
        Ask {
            recipient,
            question,
        } => {
            let sender = session()?;
            require(db.execute("INSERT INTO exploration_consultations(id,sender,recipient,question,asked)
                SELECT ?1,?2,?3,?4,?5 WHERE ?2<>?3 AND
                (SELECT count(*) FROM exploration_sessions l JOIN exploration_spaces sp ON l.space=sp.id
                JOIN sessions s ON s.id=l.session WHERE l.session IN (?2,?3) AND NOT sp.archived AND s.status<>?6)=2",
                params![id,sender,recipient,text(question,2000)?,stamp,serde_json::to_string(&SessionStatus::Archived).map_err(persistence)?]).map_err(persistence)?)?;
        }
        Reply {
            question,
            text: body,
        } => {
            if !edit.agent {
                return Err(invalid());
            }
            require(db.execute("UPDATE exploration_consultations SET answer=?3,answered=?4 WHERE id=?1 AND recipient=?2 AND answer IS NULL",
                params![question,session()?,text(body,4000)?,stamp]).map_err(persistence)?)?;
            require(
                db.execute(
                    "INSERT INTO exploration_activity(session,space,kind,event,created)
                 SELECT q.sender,l.space,'reply',q.id,?2 FROM exploration_consultations q
                 JOIN exploration_sessions l ON l.session=q.sender WHERE q.id=?1",
                    params![question, stamp],
                )
                .map_err(persistence)?,
            )?;
        }
        Delivered { profile, through } => {
            require(db.execute("UPDATE exploration_sessions SET delivered=max(delivered,?2) WHERE session=?1 AND space IN (SELECT id FROM exploration_spaces WHERE owner=?3) AND ?2<=(SELECT max(seq) FROM exploration_activity)",
                params![session()?,through,profile]).map_err(persistence)?)?;
        }
    }
    Ok(())
}
