use super::navigation_summary::{ACTIVE_TURN, active_child_sql};
use super::*;

impl SessionStore {
    pub(crate) fn project_session_list_in(
        db: &Connection,
        project: &ProjectId,
        cursor: Option<&SessionNavigationCursor>,
    ) -> Result<ProjectSessionListPage, SessionError> {
        let before = cursor
            .map(|cursor| sql_integer(cursor.started_at_ms))
            .transpose()?;
        let after = cursor.map(|cursor| cursor.session_id.as_str());
        let active_child = active_child_sql();
        let child_columns = read::session_columns(Some(project));
        let mut statement = db.prepare(
            &format!(r#"WITH roots AS MATERIALIZED (
                 SELECT s.id, s.session_space IS NULL AS legacy,
                        COALESCE((SELECT MAX(t.started_at_ms) FROM turns t WHERE t.session_id=s.id), 0) AS latest
                 FROM sessions s
                 WHERE s.parent_session_id IS NULL AND s.status<>'"archived"'
                   AND ((s.session_space='"changes"' AND s.subject_kind IS NULL)
                     OR (s.session_space IS NULL AND s.subject_kind IS NOT 'change'))
                   AND EXISTS(SELECT 1 FROM session_anchors a WHERE a.session_id=s.id
                              AND a.kind IN ('"userMessage"','"humanCommand"'))
                 AND (?1 IS NULL OR latest<?1 OR (latest=?1 AND s.id>?2))
                 ORDER BY latest DESC, s.id LIMIT 11
               ), page AS MATERIALIZED (
                 SELECT roots.id AS root_id, s.title AS root_title, s.last_error AS root_error,
                        (SELECT origin FROM exploration_dispatches WHERE session=roots.id) AS dispatch_origin,
                        roots.legacy, roots.latest, (SELECT COUNT(*) FROM roots)>10 AS has_more,
                        {ACTIVE_TURN} OR EXISTS(SELECT 1 FROM sessions s WHERE s.parent_session_id=roots.id AND {active_child}) AS active
                 FROM roots JOIN sessions s ON s.id=roots.id
                 ORDER BY roots.latest DESC, roots.id LIMIT 10
               )
               SELECT {child_columns}, page.*, id IS NOT NULL AS has_child
               FROM page LEFT JOIN sessions ON parent_session_id=root_id AND status<>'"archived"'
               ORDER BY latest DESC, root_id, delegated_order, id"#),
        ).map_err(persistence)?;
        let mut rows = statement
            .query(params![before, after])
            .map_err(persistence)?;
        let mut page = ProjectSessionListPage {
            sessions: Vec::new(),
            next_cursor: None,
            active_session_ids: Vec::new(),
        };
        while let Some(row) = rows.next().map_err(persistence)? {
            let id = SessionId::from(row.get::<_, String>("root_id").map_err(persistence)?);
            if page
                .sessions
                .last()
                .is_none_or(|root| root.session.id != id)
            {
                let legacy: bool = row.get("legacy").map_err(persistence)?;
                if row.get("has_more").map_err(persistence)? {
                    page.next_cursor = Some(SessionNavigationCursor {
                        started_at_ms: stored_integer(row.get("latest").map_err(persistence)?)?,
                        session_id: id.clone(),
                    });
                }
                if row.get("active").map_err(persistence)? {
                    page.active_session_ids.push(id.clone());
                }
                page.sessions.push(ProjectSessionListRow {
                    session: ProjectSessionListEntry {
                        id,
                        project_id: project.clone(),
                        title: row.get("root_title").map_err(persistence)?,
                        session_space: (!legacy).then_some(SessionSpace::Changes),
                        dispatch_origin: row
                            .get::<_, Option<String>>("dispatch_origin")
                            .map_err(persistence)?
                            .map(SessionId::from),
                        last_error: row.get("root_error").map_err(persistence)?,
                    },
                    children: Vec::new(),
                });
            }
            if row.get("has_child").map_err(persistence)? {
                let child = read::session_from_row(row, Some(project))?;
                page.sessions
                    .last_mut()
                    .expect("root precedes its children")
                    .children
                    .push(child);
            }
        }
        Ok(page)
    }
}
