use super::*;
mod threads;

fn changed(count: usize) -> Result<(), SessionError> {
    if count != 1 {
        return Err(invalid());
    }
    Ok(())
}

fn identity(key: &str) -> String {
    format!("{:x}", Sha256::digest(key.as_bytes()))
}

struct Access<'a> {
    db: &'a Connection,
    sessions: BTreeSet<String>,
    writer: IdeaWriter,
    session: Option<&'a str>,
}

impl Access<'_> {
    fn point(&self, id: &str) -> Result<String, SessionError> {
        let source: String = self
            .db
            .query_row("SELECT session FROM idea_points WHERE id=?1", [id], |r| {
                r.get(0)
            })
            .optional()
            .map_err(persistence)?
            .ok_or_else(invalid)?;
        if !self.sessions.contains(&source) || !read::point_current(self.db, id)? {
            return Err(invalid());
        }
        Ok(source)
    }

    fn topic(&self, id: &str) -> Result<(), SessionError> {
        if !read::topic_visible(self.db, id, &self.sessions)? {
            return Err(invalid());
        }
        Ok(())
    }

    fn authored(&self, topic: &str) -> Result<(), SessionError> {
        if self.writer != IdeaWriter::Human {
            self.db
                .execute(
                    "INSERT OR IGNORE INTO idea_provenance VALUES(?1,?2)",
                    params![topic, self.session.ok_or_else(invalid)?],
                )
                .map_err(persistence)?;
        }
        Ok(())
    }

    fn members(&self, id: &str, points: &[String], linked: bool) -> Result<(), SessionError> {
        if points.is_empty() || points.len() > 128 || (!linked && self.writer != IdeaWriter::Human)
        {
            return Err(invalid());
        }
        for p in points {
            let session = self.point(p)?;
            if self.writer == IdeaWriter::Human {
                let op = if linked {
                    "DELETE FROM idea_exclusions WHERE point=?1 AND topic=?2"
                } else {
                    "INSERT OR IGNORE INTO idea_exclusions VALUES(?1,?2)"
                };
                self.db.execute(op, params![p, id]).map_err(persistence)?;
            } else if self
                .db
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM idea_exclusions WHERE point=?1 AND topic=?2)",
                    params![p, id],
                    |r| r.get::<_, bool>(0),
                )
                .map_err(persistence)?
            {
                return Err(invalid());
            }
            if linked {
                self.db
                    .execute(
                        "INSERT OR IGNORE INTO idea_provenance VALUES(?1,?2)",
                        params![id, session],
                    )
                    .map_err(persistence)?;
                self.db
                    .execute(
                        "INSERT OR IGNORE INTO idea_members VALUES(?1,?2)",
                        params![id, p],
                    )
                    .map_err(persistence)?;
            } else {
                self.db
                    .execute(
                        "DELETE FROM idea_members WHERE topic=?1 AND point=?2",
                        params![id, p],
                    )
                    .map_err(persistence)?;
            }
        }
        Ok(())
    }

    fn link(&self, a: &str, b: &str, linked: bool) -> Result<(), SessionError> {
        if a == b || (!linked && self.writer != IdeaWriter::Human) {
            return Err(invalid());
        }
        self.point(a)?;
        self.point(b)?;
        let op = if linked {
            "INSERT OR IGNORE INTO idea_links VALUES(min(?1,?2),max(?1,?2))"
        } else {
            "DELETE FROM idea_links WHERE a=min(?1,?2) AND b=max(?1,?2)"
        };
        self.db.execute(op, params![a, b]).map_err(persistence)?;
        Ok(())
    }
}

pub(super) fn commit(db: &Connection, edit: &Edit) -> Result<(), SessionError> {
    let session = edit.session.as_ref().map(SessionId::as_str);
    let human = edit.writer == IdeaWriter::Human;
    let access = Access {
        db,
        session,
        writer: edit.writer,
        sessions: visible_sessions(
            db,
            if human {
                None
            } else {
                Some(session.ok_or_else(invalid)?)
            },
        )?,
    };
    if session.is_some_and(|s| !access.sessions.contains(s)) {
        return Err(invalid());
    }
    match &edit.action {
        IdeaAction::Capture { points } => access.capture(&edit.id, points)?,
        IdeaAction::Correct {
            point,
            revision,
            body,
        } => access.adjust(point, *revision, Some(body), None)?,
        IdeaAction::Reparent {
            point,
            revision,
            parent,
        } => access.adjust(point, *revision, None, parent.as_deref())?,
        IdeaAction::Delete { point, revision } if human => {
            access.point(point)?;
            db.execute("UPDATE idea_points SET revision=revision+1 WHERE id IN (SELECT point FROM idea_threads WHERE parent=?1)",[point]).map_err(persistence)?;
            changed(
                db.execute(
                    "DELETE FROM idea_points WHERE id=?1 AND revision=?2",
                    params![point, revision],
                )
                .map_err(persistence)?,
            )?;
        }
        IdeaAction::Link {
            point,
            other,
            linked,
        } => access.link(point, other, *linked)?,
        IdeaAction::Topic {
            title,
            summary,
            members,
        } => {
            if summary.chars().count() > 3000 {
                return Err(invalid());
            }
            let id = identity(&edit.id);
            let title = required(title, 140)?;
            if !human && db.query_row("SELECT EXISTS(SELECT 1 FROM idea_topics t JOIN idea_members m ON m.topic=t.id
                JOIN idea_points p ON p.id=m.point WHERE p.session=?1 AND t.title=?2)",params![session,title],|r|r.get::<_,bool>(0)).map_err(persistence)? {return Err(invalid());}
            db.execute("INSERT INTO idea_topics(id,title,summary,revision,manual,created) VALUES(?1,?2,?3,1,?4,CAST(unixepoch('subsec')*1000 AS INTEGER))",
                params![id,title,summary.trim(),human]).map_err(persistence)?;
            access.authored(&id)?;
            access.members(&id, members, true)?;
        }
        IdeaAction::Revise {
            topic,
            revision,
            title,
            summary,
        } => {
            access.topic(topic)?;
            access.authored(topic)?;
            if summary.chars().count() > 3000 {
                return Err(invalid());
            }
            changed(db.execute("UPDATE idea_topics SET prior=json_insert(prior,'$[#]',json_object('title',title,'summary',summary)),title=?1,summary=?2,
                revision=revision+1,manual=?3 WHERE id=?4 AND revision=?5 AND (manual=0 OR ?3)",
                params![required(title,140)?,summary.trim(),human,topic,revision]).map_err(persistence)?)?;
        }
        IdeaAction::Membership {
            topic,
            members,
            linked,
        } => {
            access.topic(topic)?;
            access.members(topic, members, *linked)?;
        }
        IdeaAction::SyncQueue(options) if human => {
            let old = queue_state(db)?;
            if old.generation != options.generation {
                db.execute("DELETE FROM idea_batches", [])
                    .map_err(persistence)?;
            }
            if !options.needs_review {
                db.execute(
                    "UPDATE idea_batches SET state='done' WHERE state='review'",
                    [],
                )
                .map_err(persistence)?;
            }
            if options.generation.is_empty() {
                db.execute("DELETE FROM idea_queue_state", [])
                    .map_err(persistence)?;
            } else {
                db.execute(
                    "INSERT OR REPLACE INTO idea_queue_state(singleton,generation,needs_review) VALUES(1,?1,?2)",
                    params![options.generation, options.needs_review],
                ).map_err(persistence)?;
            }
        }
        IdeaAction::Retry if human => {
            db.execute(
                "UPDATE idea_batches SET state='pending' WHERE session=?1 AND state='failed'",
                [session.ok_or_else(invalid)?],
            )
            .map_err(persistence)?;
        }
        IdeaAction::CheckGrouping {
            snapshot,
            generation,
        } if edit.writer == IdeaWriter::Observer => {
            if queue_state(db)?.generation != *generation
                || read::query(
                    db,
                    IdeaQuery::Library {
                        session: edit.session.clone(),
                        agent: true,
                        search: String::new(),
                    },
                )? != *snapshot
            {
                return Err(invalid());
            }
        }
        IdeaAction::Settle {
            generation,
            events,
            failed,
        } if edit.writer == IdeaWriter::Observer => {
            let options = queue_state(db)?;
            if options.generation != *generation {
                return Err(invalid());
            }
            let state = if *failed {
                "failed"
            } else if options.needs_review {
                "review"
            } else {
                "done"
            };
            for (id, revision) in events {
                changed(db.execute("UPDATE idea_batches SET state=?1 WHERE session=?2 AND event=?3 AND revision=?4 AND generation=?5 AND state IN ('pending','failed')",
                    params![state,session,id,revision,generation]).map_err(persistence)?)?;
            }
        }
        IdeaAction::Review { generation, events } if edit.writer == IdeaWriter::Agent => {
            for (id, revision) in events {
                db.execute("UPDATE idea_batches SET state='done' WHERE session=?1 AND event=?2 AND revision=?3 AND generation=?4 AND state='review'",
                    params![session,id,revision,generation]).map_err(persistence)?;
            }
        }
        _ => return Err(invalid()),
    }
    Ok(())
}
