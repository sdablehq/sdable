use super::*;
use sdable_core::managed_storage::WriterLease;

pub(in crate::workspace_tilt) fn cleanup(path: &Path, root: &Path) -> Result<(), ErrorInput> {
    pending::require_tilt_ready(root, path)?;
    let directory = path.parent().ok_or("Invalid Tilt claim scope")?;
    let lease = WriterLease::try_acquire(path).map_err(ErrorInput::from)?;
    let mut files = Vec::new();
    for entry in fs::read_dir(directory).map_err(ErrorInput::from)? {
        let entry = entry.map_err(ErrorInput::from)?;
        let name = entry.file_name();
        let name = name.to_str().ok_or("Unknown Tilt claim material")?;
        let temporary = name
            .strip_prefix("owner.json.")
            .and_then(|name| name.strip_suffix(".tmp"))
            .is_some_and(|revision| {
                revision.len() == 48 && revision.bytes().all(|byte| byte.is_ascii_hexdigit())
            });
        if (name != "owner.json.lock" && !temporary)
            || !entry.file_type().map_err(ErrorInput::from)?.is_file()
        {
            return Err("Published or unknown Tilt material prevents unpublished cleanup".into());
        }
        files.push(entry.path());
    }
    drop(lease);
    for file in files {
        fs::remove_file(file).map_err(ErrorInput::from)?;
    }
    fs::File::open(directory)
        .and_then(|file| file.sync_all())
        .map_err(ErrorInput::from)?;
    fs::remove_dir(directory).map_err(ErrorInput::from)?;
    fs::File::open(directory.parent().ok_or("Invalid Tilt scope parent")?)
        .and_then(|file| file.sync_all())
        .map_err(ErrorInput::from)
}
