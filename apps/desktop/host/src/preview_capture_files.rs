use sdable_core::diagnostics::ErrorInput;
use std::{
    fs::{self, OpenOptions},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

const PREFIX: &str = ".pending-capture-v1-";

pub(crate) struct CreatedCapture {
    directory: CaptureDirectory,
    #[cfg(windows)]
    original: native_filesystem::Identity,
    pub(crate) id: String,
    pub(crate) created_at_ms: u64,
    pub(crate) staging_path: PathBuf,
    pub(crate) file_path: PathBuf,
}

impl CreatedCapture {
    #[cfg(windows)]
    pub(crate) fn write_pending(&self, bytes: &[u8]) -> Result<(), ErrorInput> {
        use std::io::Write;
        use std::os::windows::fs::OpenOptionsExt;
        self.directory.validate()?;
        let mut file = OpenOptions::new()
            .write(true)
            .share_mode(0)
            .custom_flags(0x00200000) // FILE_FLAG_OPEN_REPARSE_POINT
            .open(&self.staging_path)?;
        if bytes.is_empty()
            || file.metadata()?.len() != 0
            || native_filesystem::identity(&file)? != self.original
        {
            return Err("Capture file changed or was already written".into());
        }
        file.write_all(bytes)?;
        file.sync_all()?;
        Ok(())
    }

    pub(crate) fn publish(&self) -> Result<(), ErrorInput> {
        self.directory.validate()?;
        regular(&self.staging_path)?;
        native_filesystem::sync_file(&self.staging_path)?;
        let parent = native_filesystem::prepare_directory_sync(&self.directory.directory)?;
        fs::hard_link(&self.staging_path, &self.file_path)?;
        parent.sync_all().map_err(ErrorInput::from)
    }
}

pub(crate) struct CaptureDirectory {
    root: PathBuf,
    collection: PathBuf,
    run: PathBuf,
    directory: PathBuf,
}

impl CaptureDirectory {
    pub(crate) fn bind(root: &Path, collection: &str, run: &str) -> Result<Self, ErrorInput> {
        for component in [collection, run] {
            if Path::new(component).file_name() != Some(std::ffi::OsStr::new(component))
                || component.is_empty()
            {
                return Err("Capture target is outside its owned run directory".into());
            }
        }
        let collection = root.join(collection);
        let run = collection.join(run);
        let directory = run.join("captures");
        let scope = Self {
            root: root.to_owned(),
            collection,
            run,
            directory,
        };
        scope.validate()?;
        Ok(scope)
    }

    fn validate(&self) -> Result<(), ErrorInput> {
        for path in [&self.root, &self.collection, &self.run, &self.directory] {
            match fs::symlink_metadata(path) {
                Ok(metadata) if metadata.is_dir() && !native_filesystem::is_link(&metadata) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Ok(_) => return Err("Capture directory is redirected or not a directory".into()),
                Err(error) => return Err(error.into()),
            }
        }
        Ok(())
    }

    pub(crate) fn begin_create(self) -> Result<CreatedCapture, ErrorInput> {
        let directory = &self.directory;

        self.validate()?;
        fs::create_dir_all(directory)?;
        self.validate()?;
        let parent = native_filesystem::prepare_directory_sync(directory)?;
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(ErrorInput::source)?;
        let id = format!("capture-{}-{}", now.as_nanos(), std::process::id());
        let staging_path = marker(directory, &id)?;
        let file_path = directory.join(format!("{id}.png"));
        let staged = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&staging_path)?;
        staged.sync_all()?;
        #[cfg(windows)]
        let original = native_filesystem::identity(&staged)?;
        parent.sync_all()?;
        Ok(CreatedCapture {
            #[cfg(windows)]
            original,
            directory: self,
            id,
            created_at_ms: now.as_millis() as u64,
            staging_path,
            file_path,
        })
    }

    pub(crate) fn stage_delete(self, id: &str, file_path: &Path) -> Result<(), ErrorInput> {
        let directory = &self.directory;

        let pending = marker(directory, id)?;
        let source = directory.join(format!("{id}.png"));
        if file_path != source {
            return Err("Capture original is outside its owned file path".into());
        }
        match regular(&source) {
            Ok(_) => {}
            Err(error) if not_found(&error) => return Ok(()),
            Err(error) => return Err(error),
        }
        self.validate()?;
        let parent = native_filesystem::prepare_directory_sync(directory)?;
        fs::hard_link(&source, &pending)?;
        parent.sync_all().map_err(ErrorInput::from)
    }

    pub(crate) fn recover(
        self,
        registered: impl Fn(&str, &Path) -> Result<bool, ErrorInput>,
    ) -> Result<(), ErrorInput> {
        let directory = &self.directory;

        let entries = match fs::read_dir(directory) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(error.into()),
        };
        self.validate()?;
        let parent = native_filesystem::prepare_directory_sync(directory)?;
        for entry in entries {
            let entry = entry?;
            let name = entry.file_name();
            let Some(name) = name.to_str().filter(|name| name.starts_with(PREFIX)) else {
                continue;
            };
            let id = name
                .strip_prefix(PREFIX)
                .and_then(|name| name.strip_suffix(".png"))
                .ok_or("Invalid Capture pending file")?;
            let pending = marker(directory, id)?;
            self.validate()?;
            let pending_identity = regular(&pending)?;
            let original = directory.join(format!("{id}.png"));
            let keep = registered(id, &original)?;
            match regular(&original) {
                Ok(identity) => {
                    if identity != pending_identity {
                        return Err("Capture pending file does not own the original".into());
                    }
                    if !keep {
                        fs::remove_file(&original)?;
                        parent.sync_all()?;
                    }
                }
                Err(error) if not_found(&error) && !keep => {}
                Err(error) => return Err(error),
            }
            fs::remove_file(&pending)?;
            parent.sync_all()?;
        }
        Ok(())
    }
}

fn marker(directory: &Path, id: &str) -> Result<PathBuf, ErrorInput> {
    if id.is_empty()
        || !id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
    {
        return Err("Invalid Capture file identity".into());
    }
    Ok(directory.join(format!("{PREFIX}{id}.png")))
}

fn regular(path: &Path) -> Result<native_filesystem::Identity, ErrorInput> {
    native_filesystem::file_identity(path).map_err(|error| match error.kind() {
        std::io::ErrorKind::InvalidInput => {
            "Capture pending operation requires a regular file".into()
        }
        _ => ErrorInput::from(error),
    })
}

fn not_found(error: &ErrorInput) -> bool {
    error
        .find_source::<std::io::Error>()
        .is_some_and(|error| error.kind() == std::io::ErrorKind::NotFound)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recovery_uses_the_bound_run_and_requires_a_definite_decision() {
        let root = tempfile::tempdir().unwrap();
        let bind = |id: &str| CaptureDirectory::bind(root.path(), "runs", id);
        assert!(bind("../escape").is_err());
        assert!(bind(".").is_err());
        let file = bind("page-a").unwrap().begin_create().unwrap();
        fs::write(&file.staging_path, b"page").unwrap();
        file.publish().unwrap();
        bind("page-b")
            .unwrap()
            .recover(|_, _| panic!("wrong run"))
            .unwrap();
        assert!(
            bind("page-a")
                .unwrap()
                .recover(|_, _| Err("unknown owner".into()))
                .is_err()
        );
        assert!(file.staging_path.exists() && file.file_path.exists());
        bind("page-a")
            .unwrap()
            .recover(|id, path| {
                assert_eq!(id, file.id);
                assert_eq!(path, file.file_path);
                Ok(true)
            })
            .unwrap();
        assert!(!file.staging_path.exists());
        assert_eq!(fs::read(file.file_path).unwrap(), b"page");
    }
}
