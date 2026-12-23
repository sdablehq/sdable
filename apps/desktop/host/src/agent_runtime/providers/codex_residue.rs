use sdable_core::error::ErrorInput;
use std::path::Path;

pub(super) fn verify(home: &Path, id: &str) -> Result<(), ErrorInput> {
    if !home.is_dir() {
        return Err("Codex home is unavailable for cleanup verification".into());
    }
    for name in ["sessions", "archived_sessions"] {
        verify_rollout_tree(&home.join(name), id)?;
    }
    for name in [
        "session_index.jsonl",
        "history.jsonl",
        ".codex-global-state.json",
    ] {
        let path = home.join(name);
        match std::fs::read(&path) {
            Ok(bytes)
                if bytes
                    .windows(id.len())
                    .any(|window| window == id.as_bytes()) =>
            {
                return Err(ErrorInput::message(format!(
                    "Codex warmup left a session reference in {}",
                    path.display()
                )));
            }
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(ErrorInput::source(error).context("reading Codex session index"));
            }
        }
    }
    for entry in std::fs::read_dir(home).map_err(ErrorInput::from)? {
        let entry = entry.map_err(ErrorInput::from)?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with("state_") && name.ends_with(".sqlite") {
            let db = rusqlite::Connection::open_with_flags(
                entry.path(),
                rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
            )
            .map_err(ErrorInput::source)?;
            let found: bool = db.query_row(
                "SELECT EXISTS(SELECT 1 FROM threads WHERE id = ?1 OR instr(rollout_path, ?1) > 0)",
                [id], |row| row.get(0),
            ).map_err(ErrorInput::source)?;
            if found {
                return Err("Codex warmup left a persistent session database record".into());
            }
        }
    }
    Ok(())
}

fn verify_rollout_tree(path: &Path, id: &str) -> Result<(), ErrorInput> {
    let entries = match std::fs::read_dir(path) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => {
            return Err(ErrorInput::source(error).context("reading Codex rollout directory"));
        }
    };
    for entry in entries {
        let entry = entry.map_err(ErrorInput::from)?;
        let kind = entry.file_type().map_err(ErrorInput::from)?;
        if kind.is_symlink() {
            return Err("Codex rollout directory contains an unverified symlink".into());
        }
        if entry.file_name().to_string_lossy().contains(id) {
            return Err("Codex warmup left a rollout file".into());
        }
        if kind.is_dir() {
            verify_rollout_tree(&entry.path(), id)?;
        }
    }
    Ok(())
}
