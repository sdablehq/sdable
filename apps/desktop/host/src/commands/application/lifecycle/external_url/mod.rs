use sdable_core::error::ErrorInput;
fn validate(raw: &str) -> Result<tauri::Url, ErrorInput> {
    let url = tauri::Url::parse(raw)
        .map_err(|error| ErrorInput::source(error).context("Invalid external URL"))?;
    if !matches!(url.scheme(), "http" | "https")
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err("Only HTTP and HTTPS URLs without credentials can be opened".into());
    }
    Ok(url)
}

pub(crate) async fn open(raw: &str) -> Result<(), ErrorInput> {
    let url = validate(raw)?;
    #[cfg(target_os = "macos")]
    let mut command = std::process::Command::new("open");
    #[cfg(target_os = "windows")]
    let mut command = std::process::Command::new("explorer.exe");
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let mut command = std::process::Command::new("xdg-open");
    command.arg(url.as_str());
    let result = crate::control_plane::process::output_with_timeout_async(
        command,
        std::time::Duration::from_secs(15),
        "open external URL",
    )
    .await?;
    if !result.status.success() {
        return Err("External browser could not open the URL".into());
    }
    Ok(())
}

#[tauri::command(root = "crate")]
pub async fn open_external_url(url: String) -> Result<(), crate::response::CommandError> {
    crate::command_error_scope!("open_external_url", async { open(&url).await })
}

#[cfg(test)]
mod tests;
