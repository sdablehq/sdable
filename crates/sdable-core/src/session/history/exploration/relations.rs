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
    from: Option<&str>,
    space: Option<&str>,
    experiment: Option<&str>,
    change: Option<&str>,
    linked: bool,
) -> Result<(), SessionError> {
    let space = space.ok_or_else(invalid)?;
    super::write::active(db, space)?;
    let (table, key, id) = match (experiment, change) {
        (Some(id), None) => ("exploration_experiment_homes", "experiment", id),
        (None, Some(id)) => ("exploration_change_homes", "change_id", id),
        _ => return Err(invalid()),
    };
    let current: Option<String> = db
        .query_row(
            &format!("SELECT space FROM {table} WHERE {key}=?1"),
            [id],
            |r| r.get(0),
        )
        .optional()
        .map_err(persistence)?;
    if linked {
        if current.as_deref() == Some(space) {
            return Ok(());
        }
        if current.as_deref() != from {
            return Err(invalid());
        }
        if let Some(previous) = from {
            super::write::active(db, previous)?;
        }
        db.execute(
            &format!(
                "INSERT INTO {table}({key},space) VALUES(?1,?2)
            ON CONFLICT({key}) DO UPDATE SET space=excluded.space"
            ),
            params![id, space],
        )
        .map_err(persistence)?;
    } else {
        if from.is_some() || current.as_deref() != Some(space) {
            return Err(invalid());
        }
        db.execute(
            &format!("DELETE FROM {table} WHERE {key}=?1 AND space=?2"),
            params![id, space],
        )
        .map_err(persistence)?;
    }
    Ok(())
}

pub(super) fn catalog(db: &Connection) -> Result<Value, SessionError> {
    let experiment_spaces = rows(
        db,
        "SELECT experiment,space FROM exploration_experiment_homes ORDER BY rowid",
        [],
        |r| Ok(json!({"experiment":r.get::<_,String>(0)?,"space":r.get::<_,String>(1)?})),
    )?;
    let change_spaces = rows(
        db,
        "SELECT change_id,space FROM exploration_change_homes",
        [],
        |r| Ok(json!({"change":r.get::<_,String>(0)?,"space":r.get::<_,String>(1)?})),
    )?;
    let prior_spaces = rows(db, "SELECT 'change',change_id,space FROM exploration_prior_changes
        UNION ALL SELECT 'experiment',experiment,space FROM experiment_spaces
        WHERE experiment IN (SELECT experiment FROM experiment_spaces GROUP BY experiment HAVING count(*)>1)",
        [], |r| Ok(json!({"kind":r.get::<_,String>(0)?,"id":r.get::<_,String>(1)?,"space":r.get::<_,String>(2)?})))?;
    let sources = rows(
        db,
        "SELECT change_id,source FROM exploration_change_origins WHERE source IS NOT NULL",
        [],
        |r| Ok(json!({"change":r.get::<_,String>(0)?,"session":r.get::<_,String>(1)?})),
    )?;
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
    let space_sources = rows(
        db,
        "SELECT space,coalesce(source,session) FROM exploration_sessions WHERE session=space",
        [],
        |r| Ok(json!({"space":r.get::<_,String>(0)?,"session":r.get::<_,String>(1)?})),
    )?;
    let conversations = rows(
        db,
        r#"SELECT s.id,s.title,d.origin,l.space,
        EXISTS(SELECT 1 FROM turns t WHERE t.session_id=s.id AND t.outcome IS NULL),
        EXISTS(SELECT 1 FROM session_interactions i WHERE i.session_id=s.id AND json_extract(i.record_json,'$.result') IS NULL)
        ,(SELECT max(t.started_at_ms) FROM turns t WHERE t.session_id=s.id AND t.action_execution_id IS NULL)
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
          "running":r.get::<_,bool>(4)?,"pending":r.get::<_,bool>(5)?,"lastTurn":r.get::<_,Option<i64>>(6)?}),
            )
        },
    )?;
    Ok(
        json!({"conversations":conversations,"experiments":crate::experiment::list(db,"").map_err(persistence)?,
        "changes":changes,"experimentSpaces":experiment_spaces,"changeSpaces":change_spaces,
        "priorSpaces":prior_spaces,"spaceSources":space_sources,"changeSources":sources,"experimentChanges":experiment_changes,"references":references}),
    )
}
