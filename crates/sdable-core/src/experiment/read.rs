use super::*;

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ArtifactRead {
    Metadata,
    Preview,
    #[default]
    Editable,
}

const EDITIONS: &str = "SELECT e.id,w.id,e.title,w.format,e.number,e.entry,e.source,e.created,
            EXISTS(SELECT 1 FROM exploration_holds h WHERE h.version=e.id),e.finalized,e.released IS NULL,e.manifest,
            x.id,x.title,x.source,x.created,x.finished,x.revision,
            a.title,a.format,a.entry,a.source,a.updated,a.manifest,a.revision,
            (SELECT s.revision FROM exploration_steps s WHERE s.experiment=x.id AND s.action='extract' AND s.result=e.id),x.origin_space
        FROM exploration_experiments x
        LEFT JOIN exploration_workspaces a ON a.experiment=x.id
        LEFT JOIN exploration_works w ON w.experiment=x.id
        LEFT JOIN exploration_editions e ON e.artifact=w.id
        WHERE (?1='' OR EXISTS(SELECT 1 FROM exploration_experiment_homes l WHERE l.experiment=x.id AND l.space=?1))";

fn edition(r: &rusqlite::Row<'_>) -> rusqlite::Result<Value> {
    Ok(json!({
        "snapshot":r.get::<_,Option<i64>>(25)?, "id":r.get::<_,String>(0)?, "artifact":r.get::<_,String>(1)?, "title":r.get::<_,String>(2)?,
        "kind":r.get::<_,String>(3)?, "number":r.get::<_,i64>(4)?, "entry":r.get::<_,String>(5)?,
        "source":r.get::<_,Option<String>>(6)?, "created":r.get::<_,i64>(7)?,
        "retained":r.get::<_,bool>(8)?, "final":r.get::<_,bool>(9)?, "available":r.get::<_,bool>(10)?,"manifest":r.get::<_,String>(11)?
    }))
}

pub(crate) fn detail(
    db: &Connection,
    space: &str,
    version: &str,
    mode: ArtifactRead,
) -> Result<Value> {
    if matches!(mode, ArtifactRead::Metadata) {
        return Ok(db.query_row(
            &format!("{EDITIONS} AND e.id=?2"),
            params![space, version],
            edition,
        )?);
    }
    let (entry,expected):(String,String)=db.query_row("SELECT e.entry,e.manifest FROM exploration_editions e
        JOIN exploration_works w ON w.id=e.artifact JOIN exploration_experiments x ON x.id=w.experiment
        WHERE (?1='' OR EXISTS(SELECT 1 FROM exploration_experiment_homes l WHERE l.experiment=x.id AND l.space=?1)) AND e.id=?2 AND e.released IS NULL",params![space,version],|r|Ok((r.get(0)?,r.get(1)?)))?;
    let (files, workspace) = material::load(db, version, &entry, &expected)?;
    Ok(json!({"files":files,"workspace":workspace}))
}

pub(crate) fn workspace(
    db: &Connection,
    space: &str,
    experiment: &str,
    revision: i64,
    mode: ArtifactRead,
) -> Result<Value> {
    let (entry,manifest):(String,String)=db.query_row("SELECT w.entry,w.manifest FROM exploration_workspaces w
        JOIN exploration_experiments x ON x.id=w.experiment WHERE (?1='' OR EXISTS(SELECT 1 FROM exploration_experiment_homes l WHERE l.experiment=x.id AND l.space=?1)) AND x.id=?2 AND w.revision=?3 AND x.finished IS NULL",
        params![space,experiment,revision],|row| Ok((row.get(0)?,row.get(1)?)))?;
    let (files, workspace) = material::working_copy(
        db,
        experiment,
        &entry,
        &manifest,
        matches!(mode, ArtifactRead::Editable),
    )?;
    Ok(json!({"files":files,"workspace":workspace}))
}

pub(crate) fn recent(db: &Connection, space: &str) -> Result<Vec<Value>> {
    let mut stmt=db.prepare("SELECT x.id,x.title,x.revision,x.finished FROM exploration_experiments x WHERE EXISTS(SELECT 1 FROM exploration_experiment_homes l WHERE l.experiment=x.id AND l.space=?1) ORDER BY finished IS NULL DESC,created DESC,rowid DESC LIMIT 6")?;
    Ok(stmt
        .query_map([space], |r| {
            Ok(
                json!({"id":r.get::<_,String>(0)?,"title":r.get::<_,String>(1)?,
        "revision":r.get::<_,i64>(2)?,"finished":r.get::<_,Option<i64>>(3)?}),
            )
        })?
        .collect::<rusqlite::Result<_>>()?)
}

pub(crate) fn list(db: &Connection, space: &str) -> Result<Vec<Value>> {
    let mut stmt = db.prepare(&format!(
        "{EDITIONS} ORDER BY x.finished IS NULL DESC,x.created DESC,x.rowid DESC,e.created,e.rowid"
    ))?;
    let mut rows = stmt.query([space])?;
    let mut result: Vec<Value> = Vec::new();
    let mut current = None;
    let mut versions = Vec::new();
    while let Some(r) = rows.next()? {
        let id: String = r.get(12)?;
        if current.as_ref() != Some(&id) {
            if let Some(previous) = result.last_mut() {
                previous["versions"] = Value::Array(std::mem::take(&mut versions));
            }
            let workspace = match r.get::<_, Option<i64>>(24)? {
                None => Value::Null,
                Some(revision) => {
                    json!({"id":id, "revision":revision, "title":r.get::<_,String>(18)?,
                    "kind":r.get::<_,String>(19)?, "entry":r.get::<_,String>(20)?, "source":r.get::<_,Option<String>>(21)?,
                    "created":r.get::<_,i64>(22)?, "manifest":r.get::<_,String>(23)?})
                }
            };
            current = Some(id);
            result.push(
                json!({"id":current,"workspace":workspace,"space":space,"originSpace":r.get::<_,Option<String>>(26)?,"title":r.get::<_,String>(13)?,
                "source":r.get::<_,Option<String>>(14)?,"created":r.get::<_,i64>(15)?,
                "finished":r.get::<_,Option<i64>>(16)?,"revision":r.get::<_,i64>(17)?}),
            );
        }
        if !matches!(r.get_ref(0)?, rusqlite::types::ValueRef::Null) {
            versions.push(edition(r)?);
        }
    }
    if let Some(last) = result.last_mut() {
        last["versions"] = Value::Array(versions);
    }
    Ok(result)
}
