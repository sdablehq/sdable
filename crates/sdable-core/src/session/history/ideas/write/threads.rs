use super::*;

impl Access<'_> {
    pub(super) fn capture(&self, request: &str, points: &[IdeaDraft]) -> Result<(), SessionError> {
        if points.is_empty() {
            return Err(invalid());
        }
        let mut index = 0;
        let mut stack: Vec<_> = points.iter().rev().map(|p| (p, p.parent.clone())).collect();
        while let Some((draft, parent)) = stack.pop() {
            if index + stack.len() + 1 + draft.children.len() > 64 {
                return Err(invalid());
            }
            let (id, created) = self.insert_point(&format!("{request}:{index}"), draft)?;
            index += 1;
            if created
                && let (Some(id), Some(parent)) = (&id, parent)
                && self.precedes(&parent, id)?
            {
                self.db
                    .execute(
                        "UPDATE idea_threads SET parent=?2, manual_parent=?3 WHERE point=?1",
                        params![id, parent, self.writer == IdeaWriter::Human],
                    )
                    .map_err(persistence)?;
            }
            for child in draft.children.iter().rev() {
                if child.parent.is_some() {
                    return Err(invalid());
                }
                stack.push((child, id.clone()));
            }
        }
        Ok(())
    }

    fn precedes(&self, parent: &str, point: &str) -> Result<bool, SessionError> {
        let valid:bool=self.db.query_row("WITH origin AS (
            SELECT p.id,p.session,coalesce(h.position,t.note_position) AS position,t.source_offset,p.rowid AS seq
            FROM idea_points p JOIN idea_threads t ON t.point=p.id
            LEFT JOIN idea_sources s ON s.point=p.id AND s.ordinal=0
            LEFT JOIN session_history h ON h.session_id=p.session AND h.event_id=s.event AND h.revision=s.revision
            WHERE p.id IN (?1,?2))
            SELECT EXISTS(SELECT 1 FROM origin a JOIN origin b ON a.session=b.session
                WHERE a.id=?1 AND b.id=?2 AND (a.position,a.source_offset,a.seq)<(b.position,b.source_offset,b.seq))",
            params![parent,point],|r|r.get(0)).map_err(persistence)?;
        Ok(valid && read::point_current(self.db, parent)?)
    }

    pub(super) fn adjust(
        &self,
        point: &str,
        revision: i64,
        body: Option<&str>,
        parent: Option<&str>,
    ) -> Result<(), SessionError> {
        let session = self.point(point)?;
        let human = self.writer == IdeaWriter::Human;
        if !human && (self.writer != IdeaWriter::Agent || self.session != Some(session.as_str())) {
            return Err(invalid());
        }
        if let Some(body) = body {
            changed(self.db.execute("UPDATE idea_points SET prior=json_insert(prior,'$[#]',body),body=?1,revision=revision+1 WHERE id=?2 AND revision=?3
                AND EXISTS(SELECT 1 FROM idea_threads WHERE point=?2 AND (?4 OR NOT manual_body))",
                params![required(body,2000)?,point,revision,human]).map_err(persistence)?)?;
            if human {
                self.db
                    .execute(
                        "UPDATE idea_threads SET manual_body=1 WHERE point=?1",
                        [point],
                    )
                    .map_err(persistence)?;
            }
        } else {
            if let Some(id) = parent
                && !self.precedes(id, point)?
            {
                return Err(invalid());
            }
            changed(self.db.execute("UPDATE idea_threads SET parent=?1,manual_parent=?2 WHERE point=?3 AND (?2 OR NOT manual_parent)
                AND EXISTS(SELECT 1 FROM idea_points WHERE id=?3 AND revision=?4)",params![parent,human,point,revision]).map_err(persistence)?)?;
            self.db
                .execute(
                    "UPDATE idea_points SET revision=revision+1 WHERE id=?1",
                    [point],
                )
                .map_err(persistence)?;
        }
        Ok(())
    }

    fn insert_point(
        &self,
        key: &str,
        draft: &IdeaDraft,
    ) -> Result<(Option<String>, bool), SessionError> {
        let session = self.session.ok_or_else(invalid)?;
        let note = draft.sources.is_empty();
        if (note && self.writer != IdeaWriter::Human)
            || draft.sources.len() > 8
            || draft.topics.len() > 16
            || draft.related.len() > 16
        {
            return Err(invalid());
        }
        let body = draft.validated_body()?;
        let mut sources = Vec::new();
        let mut offset = if note { i64::from(u32::MAX) } else { 0 };
        for source in &draft.sources {
            let (speaker, at) = live_source(self.db, session, source)?;
            if sources.is_empty() {
                offset = at as i64;
            } else if self.writer != IdeaWriter::Human
                && sources.first().is_some_and(|(_, first)| *first != speaker)
            {
                return Err(invalid());
            }
            sources.push((source, speaker));
        }
        let id = identity(key);
        let digest = if note {
            identity(&format!("note:{key}"))
        } else {
            identity(&serde_json::to_string(&(session, body, &draft.sources)).map_err(persistence)?)
        };
        let inserted = self
            .db
            .execute(
                "INSERT OR IGNORE INTO idea_fingerprints VALUES(?1,?2)",
                params![digest, id],
            )
            .map_err(persistence)?;
        if inserted == 0 {
            let existing: String = self
                .db
                .query_row(
                    "SELECT point FROM idea_fingerprints WHERE digest=?1",
                    [&digest],
                    |r| r.get(0),
                )
                .map_err(persistence)?;
            if self.writer != IdeaWriter::Human
                || self
                    .db
                    .query_row(
                        "SELECT EXISTS(SELECT 1 FROM idea_points WHERE id=?1)",
                        [&existing],
                        |r| r.get::<_, bool>(0),
                    )
                    .map_err(persistence)?
            {
                let live = self
                    .db
                    .query_row(
                        "SELECT id FROM idea_points WHERE id=?1 AND session=?2",
                        params![existing, session],
                        |r| r.get(0),
                    )
                    .optional()
                    .map_err(persistence)?;
                return Ok((live, false));
            }
            self.db
                .execute(
                    "UPDATE idea_fingerprints SET point=?2 WHERE digest=?1",
                    params![digest, id],
                )
                .map_err(persistence)?;
        }
        self.db.execute("INSERT INTO idea_points(id,session,body,recorder,created) VALUES(?1,?2,?3,?4,CAST(unixepoch('subsec')*1000 AS INTEGER))",
            params![id,session,body,format!("{:?}",self.writer)]).map_err(persistence)?;
        for (ordinal, (source, speaker)) in sources.iter().enumerate() {
            self.db
                .execute(
                    "INSERT INTO idea_sources(point,ordinal,event,revision,speaker) VALUES(?1,?2,?3,?4,?5)",
                    params![
                        id,
                        ordinal as i64,
                        source.event,
                        source.revision,
                        speaker
                    ],
                )
                .map_err(persistence)?;
        }
        for topic in &draft.topics {
            self.topic(topic)?;
            self.members(topic, std::slice::from_ref(&id), true)?;
        }
        for other in &draft.related {
            self.link(&id, other, true)?;
        }
        self.db.execute(
            "INSERT INTO idea_threads(point,manual_body,manual_parent,source_offset,note_position)
             VALUES(?1,?2,0,?3,CASE WHEN ?4 THEN
                (SELECT coalesce(max(position),-1) FROM session_history WHERE session_id=?5)
             END)",
            params![id,self.writer==IdeaWriter::Human,offset,note,session],
        ).map_err(persistence)?;
        Ok((Some(id), true))
    }
}
