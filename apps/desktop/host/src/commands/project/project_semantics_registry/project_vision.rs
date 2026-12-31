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
