use super::*;
use std::fs::OpenOptions;
use std::io::{self, Read};

#[derive(Debug, serde::Serialize)]
pub struct ProjectVision {
    path: PathBuf,
    content: String,
}

#[tauri::command(root = "crate")]
pub async fn read_project_vision(
    app: tauri::AppHandle,
    project_id: String,
) -> Result<Option<ProjectVision>, crate::response::CommandError> {
    crate::command_error_scope!("inspect_project_semantics", async {
        crate::control_plane::blocking::run("Read Project VISION.md", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            ensure_registered_project(&state, &project)?;
            let source = registered_project_source(&state, &project)?;
            read_vision(&source).map_err(ErrorInput::source)
        })
        .await
    })
}

fn read_vision(source: &Path) -> io::Result<Option<ProjectVision>> {
    let path = source.join("VISION.md");
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
        options.custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
    }
    let mut file = match options.open(&path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound && source.is_dir() => {
            return Ok(None);
        }
        Err(error) => return Err(error),
    };
    if !file.metadata()?.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "VISION.md must be a regular file",
        ));
    }
    let mut content = String::new();
    file.read_to_string(&mut content)?;
    Ok(Some(ProjectVision { path, content }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn reads_only_the_selected_source_preserving_original_and_external_edits() {
        let a = tempfile::tempdir().unwrap();
        let b = tempfile::tempdir().unwrap();
        let path = a.path().join("VISION.md");
        let original = "# 愿景\r\n\r\n[计划](./plan.md)  \r\n";
        fs::write(&path, original).unwrap();
        fs::write(b.path().join("VISION.md"), " \t\n").unwrap();
        let vision = read_vision(a.path()).unwrap().unwrap();
        assert_eq!(vision.path, path);
        assert_eq!(vision.content, original);
        assert_eq!(read_vision(b.path()).unwrap().unwrap().content, " \t\n");
        fs::write(&path, "# revised").unwrap();
        assert_eq!(read_vision(a.path()).unwrap().unwrap().content, "# revised");
        assert_eq!(fs::read_dir(a.path()).unwrap().count(), 1);
    }

    #[test]
    fn missing_does_not_create_and_invalid_files_can_be_corrected() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("VISION.md");
        assert!(read_vision(root.path()).unwrap().is_none());
        assert_eq!(fs::read_dir(root.path()).unwrap().count(), 0);
        assert!(read_vision(&root.path().join("gone")).is_err());
        fs::create_dir(&path).unwrap();
        assert!(read_vision(root.path()).is_err());
        fs::remove_dir(&path).unwrap();
        fs::write(&path, [0xff]).unwrap();
        assert_eq!(
            read_vision(root.path()).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
        fs::write(&path, "fixed").unwrap();
        assert_eq!(read_vision(root.path()).unwrap().unwrap().content, "fixed");
    }

    #[cfg(unix)]
    #[test]
    fn refuses_links_to_another_project_and_dangling_links() {
        let a = tempfile::tempdir().unwrap();
        let b = tempfile::tempdir().unwrap();
        let target = b.path().join("VISION.md");
        std::os::unix::fs::symlink(&target, a.path().join("VISION.md")).unwrap();
        assert!(read_vision(a.path()).is_err());
        fs::write(&target, "private").unwrap();
        assert!(read_vision(a.path()).is_err());
        assert_eq!(fs::read_to_string(target).unwrap(), "private");
    }
}
