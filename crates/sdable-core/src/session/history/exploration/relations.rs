//! Optional project links have no effect on access, versions, or work lifecycle.
use super::read::rows;
use super::*;

pub(super) fn check_access(
    db: &Connection,
    session: &str,
    space: &str,
    experiment: Option<&str>,
) -> Result<(), SessionError> {
    // Never use a user-editable organizational link to grant access to live files.
    let allowed = db.query_row(
        "SELECT (?2='' OR EXISTS(SELECT 1 FROM exploration_sessions WHERE session=?1 AND space=?2))
          AND (?3 IS NULL OR EXISTS(
            SELECT 1 FROM exploration_experiments x WHERE x.id=?3 AND (
                x.source=?1 OR x.source=(SELECT origin FROM exploration_dispatches WHERE session=?1)
                OR (x.origin_space IS NULL AND x.source IS NULL AND NOT EXISTS(
                    SELECT 1 FROM exploration_sessions WHERE session=?1))
                OR EXISTS(SELECT 1 FROM exploration_sessions l JOIN exploration_spaces s ON s.id=l.space
                    WHERE l.session IN (?1,(SELECT origin FROM exploration_dispatches WHERE session=?1))
                    AND l.space=x.origin_space AND NOT s.archived)
            )))",
        params![session,space,experiment], |r|r.get::<_,bool>(0)
    ).map_err(persistence)?;
    if !allowed {
        return Err(invalid());
    }
    Ok(())
}

pub(super) fn update(
    db: &Connection,
    space: Option<&str>,
    experiment: Option<&str>,
    change: Option<&str>,
    linked: bool,
) -> Result<(), SessionError> {
    if let Some(space) = space {
        super::write::active(db, space)?;
    }
    match (space, experiment, change) {
        (Some(space), Some(x), None) => {
            db.execute(if linked {
                "INSERT INTO experiment_spaces(experiment,space) VALUES(?1,?2) ON CONFLICT DO NOTHING"
            } else {
                "DELETE FROM experiment_spaces WHERE experiment=?1 AND space=?2"
            },params![x,space]).map_err(persistence)?;
        }
        (Some(space), None, Some(c)) => {
            db.execute(
                "INSERT INTO change_spaces(change_id,space,linked) VALUES(?1,?2,?3)
                ON CONFLICT(change_id,space) DO UPDATE SET linked=excluded.linked",
                params![c, space, linked],
            )
            .map_err(persistence)?;
        }
        (None, Some(x), Some(c)) => {
            db.execute(if linked {
                "INSERT INTO experiment_changes(experiment,change_id) VALUES(?1,?2) ON CONFLICT DO NOTHING"
            } else {
                "DELETE FROM experiment_changes WHERE experiment=?1 AND change_id=?2"
            },params![x,c]).map_err(persistence)?;
        }
        _ => return Err(invalid()),
    }
    Ok(())
}

// A single metadata query for navigation. File contents and chat history are lazy.
pub(super) fn catalog(db: &Connection) -> Result<Value, SessionError> {
    let experiment_spaces = rows(
        db,
        "SELECT experiment,space FROM experiment_spaces ORDER BY rowid",
        [],
        |r| Ok(json!({"experiment":r.get::<_,String>(0)?,"space":r.get::<_,String>(1)?})),
    )?;
    let change_spaces = rows(db, "SELECT id,space FROM related_space_changes", [], |r| {
        Ok(json!({"change":r.get::<_,String>(0)?,"space":r.get::<_,String>(1)?}))
    })?;
    let experiment_changes = rows(
        db,
        "SELECT experiment,change_id FROM experiment_changes ORDER BY rowid",
        [],
        |r| Ok(json!({"experiment":r.get::<_,String>(0)?,"change":r.get::<_,String>(1)?})),
    )?;
    let references=rows(db,"SELECT w.experiment,e.id,c.id FROM exploration_holds h JOIN exploration_editions e ON e.id=h.version
        JOIN exploration_works w ON w.id=e.artifact JOIN changes c ON h.owner='definition:'||c.id",[],|r|
        Ok(json!({"experiment":r.get::<_,String>(0)?,"version":r.get::<_,String>(1)?,"change":r.get::<_,String>(2)?})))?;
    let changes=rows(db,"SELECT id,title,stage,created_at_ms,stage_entered_at_ms,
        EXISTS(SELECT 1 FROM session_interactions i WHERE i.change_id=changes.id AND json_extract(i.record_json,'$.result') IS NULL),
        EXISTS(SELECT 1 FROM sessions s JOIN turns t ON t.session_id=s.id WHERE s.subject_kind='change' AND s.subject_key=changes.id AND t.outcome IS NULL)
        FROM changes ORDER BY coalesce(stage_entered_at_ms,created_at_ms) DESC,id",[],|r|
        Ok(json!({"id":r.get::<_,String>(0)?,"title":r.get::<_,String>(1)?,"stage":r.get::<_,String>(2)?,"created":r.get::<_,Option<i64>>(3)?,"entered":r.get::<_,Option<i64>>(4)?,
        "pending":r.get::<_,bool>(5)?,"running":r.get::<_,bool>(6)?})))?;
    let conversations = rows(
        db,
        r#"SELECT s.id,s.title,d.origin,l.space,
        EXISTS(SELECT 1 FROM turns t WHERE t.session_id=s.id AND t.outcome IS NULL),
        EXISTS(SELECT 1 FROM session_interactions i WHERE i.session_id=s.id AND json_extract(i.record_json,'$.result') IS NULL)
        FROM sessions s LEFT JOIN exploration_dispatches d ON d.session=s.id
        LEFT JOIN exploration_sessions l ON l.session=s.id
        WHERE s.parent_session_id IS NULL AND s.session_space='"changes"' AND s.subject_kind IS NULL
        AND s.status<>'"archived"' AND s.attempt_id IS NULL
        AND s.intent_trigger IN ('"changesNewSession"','"projectAssistant"')
        ORDER BY s.rowid DESC"#,
        [],
        |r| {
            Ok(
                json!({"id":r.get::<_,String>(0)?,"title":r.get::<_,Option<String>>(1)?,
          "dispatchOrigin":r.get::<_,Option<String>>(2)?,"space":r.get::<_,Option<String>>(3)?,
          "running":r.get::<_,bool>(4)?,"pending":r.get::<_,bool>(5)?}),
            )
        },
    )?;
    Ok(
        json!({"conversations":conversations,"experiments":crate::experiment::list(db,"").map_err(persistence)?,
        "changes":changes,"experimentSpaces":experiment_spaces,"changeSpaces":change_spaces,
        "experimentChanges":experiment_changes,"references":references}),
    )
}
