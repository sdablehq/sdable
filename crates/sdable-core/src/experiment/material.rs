use super::*;
use material_bundle::{Encoding, compress, digest, restore, verify};

// Only pre-v17 blobs lack a length. They were written under this package limit.
const LEGACY_BLOB_MAX_BYTES: usize = 8 * 1024 * 1024;

fn restore_file(bytes: &[u8], hash: &str, original_bytes: Option<i64>) -> Result<String> {
    let mut remaining = match original_bytes {
        Some(n) => usize::try_from(n).map_err(|_| "Invalid stored material length")?,
        None => LEGACY_BLOB_MAX_BYTES,
    };
    let text = restore(bytes, hash, &mut remaining)?;
    if original_bytes.is_some() && remaining != 0 {
        return Err("Stored material length mismatch".into());
    }
    Ok(text)
}

pub(super) fn manifest(entry: &str, files: &[File], workspace: &[File]) -> Result<String> {
    let hash = verify(files, Some(entry), None)?;
    material_bundle::check_resources(entry, files)?;
    if !workspace.is_empty() {
        verify(workspace, None, None)?;
    }
    Ok(digest(&format!("{entry}\0{hash}")))
}

pub(super) fn save_workspace(
    db: &Connection,
    experiment: &str,
    files: &[File],
    workspace: &[File],
) -> Result<()> {
    // An omitted source bundle keeps the current editable project. All
    // visible resources are replaced together, inside the caller's transaction.
    db.execute(
        "DELETE FROM exploration_workspace_files WHERE experiment=?1 AND (NOT workspace OR ?2)",
        params![experiment, !workspace.is_empty()],
    )?;
    for (temporary, group) in [(false, files), (true, workspace)] {
        for (i, file) in group.iter().enumerate() {
            let hash = digest(&file.content);
            let length = i64::try_from(file.content.len()).map_err(|_| "Invalid file length")?;
            let exists = db
                .query_row(
                    "SELECT compressed,original_bytes FROM exploration_blobs WHERE digest=?1",
                    [&hash],
                    |r| Ok((r.get::<_, Vec<u8>>(0)?, r.get::<_, Option<i64>>(1)?)),
                )
                .optional()?;
            if let Some((compressed, size)) = exists {
                if size.is_some_and(|n| n != length) {
                    return Err("Stored material length mismatch".into());
                }
                restore_file(&compressed, &hash, Some(length))?;
            } else {
                db.execute(
                    "INSERT INTO exploration_blobs(digest,compressed,original_bytes) VALUES(?1,?2,?3)",
                    params![hash, compress(&file.content)?, length],
                )?;
            }
            let encoding = if file.encoding == Some(Encoding::Base64) {
                "base64"
            } else {
                "utf8"
            };
            db.execute("INSERT INTO exploration_workspace_files(experiment,workspace,ordinal,path,encoding,digest) VALUES(?1,?2,?3,?4,?5,?6)",
                params![experiment,temporary,i as i64,file.path,encoding,hash])?;
        }
    }
    Ok(())
}

pub(super) fn load(
    db: &Connection,
    version: &str,
    entry: &str,
    expected: &str,
) -> Result<(Vec<File>, Vec<File>)> {
    // Artifact reads never expose editable files, including legacy bundles.
    read_files(db,version,entry,expected,false,
        "SELECT f.path,f.encoding,f.digest,b.compressed,f.workspace,b.original_bytes FROM exploration_files f
        LEFT JOIN exploration_blobs b USING(digest) WHERE f.version=?1 AND (NOT f.workspace OR ?2) ORDER BY f.workspace,f.ordinal")
}

pub(super) fn working_copy(
    db: &Connection,
    experiment: &str,
    entry: &str,
    expected: &str,
    editing: bool,
) -> Result<(Vec<File>, Vec<File>)> {
    read_files(db,experiment,entry,expected,editing,
        "SELECT f.path,f.encoding,f.digest,b.compressed,f.workspace,b.original_bytes FROM exploration_workspace_files f
        LEFT JOIN exploration_blobs b USING(digest) WHERE f.experiment=?1 AND (NOT f.workspace OR ?2) ORDER BY f.workspace,f.ordinal")
}

fn read_files(
    db: &Connection,
    version: &str,
    entry: &str,
    expected: &str,
    include_workspace: bool,
    sql: &str,
) -> Result<(Vec<File>, Vec<File>)> {
    let mut stmt = db.prepare(sql)?;
    let mut rows = stmt.query(params![version, include_workspace])?;
    let (mut files, mut workspace) = (Vec::new(), Vec::new());
    while let Some(row) = rows.next()? {
        let hash: String = row.get(2)?;
        let bytes = row
            .get_ref(3)?
            .as_blob()
            .map_err(|_| "Missing material contents")?;
        let file = File {
            path: row.get(0)?,
            content: restore_file(bytes, &hash, row.get(5)?)?,
            encoding: match row.get::<_, String>(1)?.as_str() {
                "utf8" => None,
                "base64" => Some(Encoding::Base64),
                _ => return Err("Unknown material encoding".into()),
            },
        };
        let target = if row.get::<_, bool>(4)? {
            &mut workspace
        } else {
            &mut files
        };
        target.push(file);
        if target.len() > 512 {
            return Err("Invalid resource count".into());
        }
    }
    if manifest(entry, &files, &[])? != expected {
        return Err("Incomplete or changed artifact".into());
    }
    if !workspace.is_empty() {
        verify(&workspace, None, None)?;
    }
    Ok((files, workspace))
}

pub(super) fn check(db: &Connection, experiment: &str, version: &str) -> Result<()> {
    let (entry,expected):(String,String)=db.query_row("SELECT e.entry,e.manifest FROM exploration_editions e JOIN exploration_works w ON w.id=e.artifact
        WHERE w.experiment=?1 AND e.id=?2 AND e.released IS NULL",params![experiment,version],|r|Ok((r.get(0)?,r.get(1)?)))?;
    load(db, version, &entry, &expected)?;
    Ok(())
}

pub(super) fn finish(db: &Connection, experiment: &str, stamp: i64) -> Result<()> {
    let mut stmt=db.prepare("SELECT e.id FROM exploration_editions e JOIN exploration_works w ON w.id=e.artifact
        WHERE w.experiment=?1 AND (e.finalized OR EXISTS(SELECT 1 FROM exploration_holds h WHERE h.version=e.id))")?;
    for version in stmt.query_map([experiment], |r| r.get::<_, String>(0))? {
        check(db, experiment, &version?)?;
    }
    db.execute("UPDATE exploration_editions SET released=?2 WHERE artifact IN (SELECT id FROM exploration_works WHERE experiment=?1)
        AND NOT finalized AND NOT EXISTS(SELECT 1 FROM exploration_holds WHERE version=exploration_editions.id)",params![experiment,stamp])?;
    db.execute("DELETE FROM exploration_files WHERE version IN (SELECT e.id FROM exploration_editions e JOIN exploration_works w ON w.id=e.artifact
        WHERE w.experiment=?1 AND (e.released IS NOT NULL OR exploration_files.workspace))",[experiment])?;
    Ok(())
}
