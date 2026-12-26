use super::{classify, session_workspace};
use image::{ImageFormat, ImageReader};
use sdable_core::error::ErrorInput;
use std::io::{Cursor, Read};
use std::path::Path;
use tauri::Manager;

const MAX_BYTES: u64 = 16 * 1024 * 1024;
const MAX_PIXELS: u64 = 32 * 1024 * 1024;

#[cfg(windows)]
fn local_image_path(input: &str) -> Result<String, ErrorInput> {
    let path = input.replace('\\', "/");
    let drive = matches!(path.as_bytes(), [b'a'..=b'z' | b'A'..=b'Z', b':', b'/', ..]);
    let local = if drive {
        !path[2..].contains(':') && !path[2..].starts_with("//")
    } else {
        !path.starts_with('/') && !path.contains(':')
    };
    if !local {
        return Err("Expected a local absolute drive path or a session-relative image".into());
    }
    Ok(path)
}

fn read_image(workspace: &Path, target: &str) -> Result<Vec<u8>, ErrorInput> {
    #[cfg(windows)]
    let normalized = local_image_path(target)?;
    #[cfg(windows)]
    let target = normalized.as_str();
    if !workspace.is_absolute()
        || target.is_empty()
        || target.starts_with("//")
        || target.contains(['\\', '\0'])
        || target.contains("://")
    {
        return Err("Invalid local image path".into());
    }
    let joined = workspace.join(target);
    #[cfg(windows)]
    native_filesystem::require_local_path(&joined)?;
    let path = classify(target, &joined)?;
    let file = native_filesystem::open_regular(&path)?;
    let metadata = file.metadata()?;
    if !metadata.is_file() || metadata.len() > MAX_BYTES {
        return Err("Unsupported image file or size".into());
    }
    let mut bytes = Vec::new();
    file.take(MAX_BYTES + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err("Image exceeds the byte limit".into());
    }
    // Inspect the bytes, including for links and extensionless screenshots. Never return
    // text, SVG or other active documents through the preview command.
    let reader = ImageReader::new(Cursor::new(&bytes)).with_guessed_format()?;
    if !matches!(
        reader.format(),
        Some(ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP | ImageFormat::Gif)
    ) {
        return Err("Unsupported image format".into());
    }
    let (width, height) = reader.into_dimensions().map_err(ErrorInput::source)?;
    if width == 0 || height == 0 || u64::from(width) * u64::from(height) > MAX_PIXELS {
        return Err("Unsupported image dimensions".into());
    }
    Ok(bytes)
}

#[tauri::command(root = "crate")]
pub async fn read_chat_image(
    app: tauri::AppHandle,
    session_id: String,
    target: String,
) -> Result<tauri::ipc::Response, crate::response::CommandError> {
    crate::command_error_scope!("read_chat_image", async {
        crate::control_plane::blocking::run("chat image preview", move || {
            let state = app.state::<crate::RegistryState>();
            let workspace = session_workspace(&state, &session_id, &target)?;
            read_image(&workspace, &target).map(tauri::ipc::Response::new)
        })
        .await
    })
}

#[cfg(test)]
mod tests;
