use sdable_core::error::ErrorInput;
use std::io::Read;
use std::path::Path;

pub(super) fn verify(home: &Path, global_config: &Path, id: &str) -> Result<(), ErrorInput> {
    if !home.is_dir() {
        return Err("Claude home is unavailable for cleanup verification".into());
    }
    for name in [
        "projects",
        "sessions",
        "session-env",
        "tasks",
        "transcripts",
    ] {
        scan_tree(&home.join(name), id)?;
    }
    scan_file(&home.join("history.jsonl"), id)?;
    scan_file(global_config, id)?;
    Ok(())
}

fn scan_tree(path: &Path, id: &str) -> Result<(), ErrorInput> {
    let entries = match std::fs::read_dir(path) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => {
            return Err(ErrorInput::source(error).context("reading Claude session storage"));
        }
    };
    for entry in entries {
        let entry = entry.map_err(ErrorInput::from)?;
        let kind = entry.file_type().map_err(ErrorInput::from)?;
        if kind.is_symlink() {
            return Err("Claude session storage contains an unverified symlink".into());
        }
        if entry.file_name().to_string_lossy().contains(id) {
            return Err("Claude warmup left a persistent Session path".into());
        }
        if kind.is_dir() {
            scan_tree(&entry.path(), id)?;
        } else if kind.is_file() {
            scan_file(&entry.path(), id)?;
        }
    }
    Ok(())
}

fn scan_file(path: &Path, id: &str) -> Result<(), ErrorInput> {
    let mut file = match std::fs::File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => {
            return Err(ErrorInput::source(error).context("reading Claude session record"));
        }
    };
    let needle = id.as_bytes();
    let mut buffer = vec![0; 65536 + needle.len().saturating_sub(1)];
    let mut retained = 0;
    loop {
        let count = file
            .read(&mut buffer[retained..])
            .map_err(ErrorInput::from)?;
        let end = retained + count;
        if buffer[..end]
            .windows(needle.len())
            .any(|window| window == needle)
        {
            return Err("Claude warmup left a persistent Session reference".into());
        }
        if count == 0 {
            return Ok(());
        }
        retained = end.min(needle.len().saturating_sub(1));
        buffer.copy_within(end - retained..end, 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn detects_session_path_and_record_content() {
        let root = tempfile::tempdir().unwrap();
        let home = root.path().join("home");
        std::fs::create_dir_all(home.join("projects")).unwrap();
        let global = root.path().join("global.json");
        let id = "session-test";
        assert!(verify(&home, &global, id).is_ok());
        std::fs::write(home.join("projects").join(format!("{id}.jsonl")), "").unwrap();
        assert!(verify(&home, &global, id).is_err());
        std::fs::remove_file(home.join("projects").join(format!("{id}.jsonl"))).unwrap();
        std::fs::write(&global, format!("reference {id}")).unwrap();
        assert!(verify(&home, &global, id).is_err());
    }
}
