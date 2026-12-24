use super::*;
use sdable_core::error::ErrorInput;
#[cfg(unix)]
use std::io::Write;
#[cfg(unix)]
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
    #[cfg(unix)]
    let mut command = {
        let mut cmd = Command::new("/bin/sh");
        cmd.args(["-c", GATE, "sdable-tilt-gate"])
            .arg(&spec.tilt_binary);
        cmd
    };
    #[cfg(windows)]
    let mut command = Command::new(&spec.tilt_binary);
    command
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
    let mut child = crate::control_plane::process::spawn_service(&mut command).map_err(|e| {
        let detail = format!("Managed Tilt gate could not start: {e}");
        ErrorInput::from(e).context(detail)
    })?;
    #[cfg(windows)]
    let approved = (|| -> Result<(), ErrorInput> {
        let (receipt, activation) = crate::control_plane::process::pending_service(&child)?;
        ownership::record_pid(owner, child.id(), receipt)?;
        activation.resume()?;
        Ok(())
    })();
    #[cfg(unix)]
    let approved = ownership::record_pid(owner, child.id()).and_then(|()| {
        let mut input = child.stdin.take().ok_or("Tilt launch gate is missing")?;
        input.write_all(b"GO\n").map_err(ErrorInput::from)
    });
    if let Err(error) = approved {
        return Err(crate::control_plane::process::rollback_launch(child, error));
    }
    Ok(child)
}

#[cfg(test)]
mod bundle_root_tests;
#[cfg(test)]
#[path = "../../../../../quality/cases/rust/desktop/workspace_tilt/launch/tests.rs"]
mod tests;
