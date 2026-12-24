use sdable_core::error::{ErrorInput, ErrorScope};
use sdable_core::session::SessionId;
use serde::Deserialize;
use std::path::{Path, PathBuf};

pub(crate) mod chat_image;

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub(crate) enum Source {
    Session {
        #[serde(rename = "sessionId")]
        session_id: String,
    },
    Document {
        path: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Rejection {
    Missing,
    Unreadable,
    Directory,
    Unsupported,
    SourceUnavailable,
    LaunchFailed,
}

impl Rejection {
    fn as_str(self) -> &'static str {
        match self {
            Self::Missing => "missing",
            Self::Unreadable => "unreadable",
            Self::Directory => "directory",
            Self::Unsupported => "unsupported",
            Self::SourceUnavailable => "sourceUnavailable",
            Self::LaunchFailed => "launchFailed",
        }
    }
}

fn rejected(reason: Rejection, target: &str, detail: impl Into<String>) -> ErrorInput {
    let mut error = ErrorScope::named("open_local_document").message(detail);
    error.context = serde_json::json!({ "target": target, "reason": reason.as_str() });
    error.into()
}

fn rejected_with_source(reason: Rejection, target: &str, cause: ErrorInput) -> ErrorInput {
    let mut error = ErrorScope::named("open_local_document").capture(cause);
    error.context = serde_json::json!({ "target": target, "reason": reason.as_str() });
    error.into()
}

fn session_workspace(
    state: &crate::RegistryState,
    session_id: &str,
    target: &str,
) -> Result<PathBuf, ErrorInput> {
    let id = SessionId::from(session_id.to_owned());
    let store = state.sessions.read_optional_session(&id)?.ok_or_else(|| {
        rejected(
            Rejection::SourceUnavailable,
            target,
            "Source Session is unavailable",
        )
    })?;
    let session = store.session(&id).ok_or_else(|| {
        rejected(
            Rejection::SourceUnavailable,
            target,
            "Source Session is unavailable",
        )
    })?;
    crate::commands::workspace_resolution::session_execution_workspace(state, &session)
        .map_err(|error| rejected_with_source(Rejection::SourceUnavailable, target, error))
}

fn document_base(path: &str, target: &str) -> Result<PathBuf, ErrorInput> {
    let document = Path::new(path);
    if !document.is_absolute() {
        return Err(rejected(
            Rejection::SourceUnavailable,
            target,
            "Document source must be an absolute file path",
        ));
    }
    document.parent().map(Path::to_path_buf).ok_or_else(|| {
        rejected(
            Rejection::SourceUnavailable,
            target,
            "Document source has no parent directory",
        )
    })
}

fn source_base(
    state: &crate::RegistryState,
    source: Option<&Source>,
    target: &str,
) -> Result<PathBuf, ErrorInput> {
    match source {
        Some(Source::Session { session_id }) => session_workspace(state, session_id, target),
        Some(Source::Document { path }) => document_base(path, target),
        None => Err(rejected(
            Rejection::SourceUnavailable,
            target,
            "Relative file reference has no source location",
        )),
    }
}

fn referenced_path(target: &str, base: Option<PathBuf>) -> PathBuf {
    let referenced = Path::new(target);
    match base {
        Some(base) => base.join(referenced),
        None => referenced.to_path_buf(),
    }
}

fn is_launchable(path: &Path, _metadata: &std::fs::Metadata) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if _metadata.permissions().mode() & 0o111 != 0 {
            return true;
        }
    }
    if !cfg!(unix) {
        let extension = path
            .extension()
            .and_then(|value| value.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        if matches!(
            extension.as_str(),
            "exe" | "bat" | "cmd" | "com" | "scr" | "msi" | "ps1"
        ) {
            return true;
        }
    }
    false
}

fn classify(target: &str, path: &Path) -> Result<PathBuf, ErrorInput> {
    let canonical = path.canonicalize().map_err(|error| {
        let reason = match error.kind() {
            std::io::ErrorKind::NotFound => Rejection::Missing,
            std::io::ErrorKind::PermissionDenied => Rejection::Unreadable,
            _ => Rejection::Unreadable,
        };
        rejected_with_source(reason, target, error.into())
    })?;
    let metadata = std::fs::metadata(&canonical)
        .map_err(|error| rejected_with_source(Rejection::Unreadable, target, error.into()))?;
    if metadata.is_dir() {
        return Err(rejected(
            Rejection::Directory,
            target,
            "Directories cannot be opened as documents",
        ));
    }
    if !metadata.is_file() {
        return Err(rejected(
            Rejection::Unsupported,
            target,
            "The target is not a regular file",
        ));
    }
    if is_launchable(&canonical, &metadata) {
        return Err(rejected(
            Rejection::Unsupported,
            target,
            "Launchable and executable files are not opened as documents",
        ));
    }
    Ok(canonical)
}

async fn launch(target: &str, path: &Path) -> Result<(), ErrorInput> {
    #[cfg(target_os = "macos")]
    let mut command = std::process::Command::new("open");
    #[cfg(target_os = "windows")]
    let mut command = std::process::Command::new("explorer.exe");
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let mut command = std::process::Command::new("xdg-open");
    command.arg(path);
    let result = crate::control_plane::process::output_with_timeout_async(
        command,
        std::time::Duration::from_secs(15),
        "open local document",
    )
    .await
    .map_err(|error| rejected_with_source(Rejection::LaunchFailed, target, error))?;
    if !result.status.success() {
        return Err(rejected(
            Rejection::LaunchFailed,
            target,
            "The system could not hand the file to its default application",
        ));
    }
    Ok(())
}

#[tauri::command(root = "crate")]
pub async fn open_local_document(
    state: tauri::State<'_, crate::RegistryState>,
    target: String,
    source: Option<Source>,
) -> Result<(), crate::response::CommandError> {
    crate::command_error_scope!("open_local_document", async {
        let referenced = Path::new(&target);
        let base = if referenced.is_absolute() {
            None
        } else {
            Some(source_base(&state, source.as_ref(), &target)?)
        };
        let resolved = classify(&target, &referenced_path(&target, base))?;
        launch(&target, &resolved).await
    })
}

#[cfg(test)]
mod tests;
