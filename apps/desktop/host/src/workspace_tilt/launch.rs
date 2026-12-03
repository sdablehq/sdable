use super::*;
use sdable_core::error::ErrorInput;
use std::io::Write;
pub(super) const GATE: &str =
    r#"IFS= read -r decision && [ "$decision" = "GO" ] || exit 125; exec "$@""#;

pub(super) fn freeze(spec: &RunSpec, executable: &Path) -> Result<(), ErrorInput> {
    crate::file_publication::publish_artifact(
        &spec.directory.join("run.json"),
        &serde_json::to_vec(spec).map_err(ErrorInput::from)?,
    )?;
    crate::file_publication::publish_artifact(
        &spec.directory.join("Tiltfile"),
        tiltfile(spec, executable)?.as_bytes(),
    )?;
    Ok(())
}
pub(super) fn spawn(
    spec: &RunSpec,
    bundle_root: &Path,
    port: u16,
    owner: &ownership::Store,
) -> Result<Child, ErrorInput> {
    let mut command = Command::new("/bin/sh");
    command
        .args(["-c", GATE, "sdable-tilt-gate"])
        .arg(&spec.tilt_binary)
        .args([
            "up",
            "--stream",
            "--host",
            "127.0.0.1",
            "--port",
            &port.to_string(),
            "--file",
        ])
        .arg(spec.directory.join("Tiltfile"))
        .env("TILT_DISABLE_ANALYTICS", "1")
        .env(BUNDLE_ROOT_ENV, bundle_root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    let mut child = command.spawn().map_err(|e| {
        let detail = format!("Managed Tilt gate could not start: {e}");
        ErrorInput::from(e).context(detail)
    })?;
    let approved = ownership::record_pid(owner, child.id()).and_then(|()| {
        let mut input = child.stdin.take().ok_or("Tilt launch gate is missing")?;
        input.write_all(b"GO\n").map_err(ErrorInput::from)
    });
    if let Err(error) = approved {
        let _ = child.kill();
        let _ = child.wait();
        return Err(error);
    }
    Ok(child)
}

#[cfg(test)]
mod bundle_root_tests;
#[cfg(test)]
#[path = "../../../../../quality/cases/rust/desktop/workspace_tilt/launch/tests.rs"]
mod tests;
