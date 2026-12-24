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
    let mut command = {
        let mut cmd = Command::new(&spec.tilt_binary);
        process_supervisor::suspend(&mut cmd);
        cmd
    };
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
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    let mut child = command.spawn().map_err(|e| {
        let detail = format!("Managed Tilt gate could not start: {e}");
        ErrorInput::from(e).context(detail)
    })?;
    #[cfg(windows)]
    let approved = (|| -> Result<(), ErrorInput> {
        use std::os::windows::io::AsHandle;
        let (group, activation) = process_supervisor::bind_suspended(child.as_handle())?;
        #[cfg(not(test))]
        let binary = std::env::current_exe()?;
        #[cfg(test)]
        let binary = std::env::var_os("SDABLE_TEST_WORKSPACE_WORKER")
            .ok_or("Missing linked desktop Job keeper")?;
        let mut keeper = Command::new(binary);
        keeper.arg("--sdable-job-watch");
        ownership::record_pid(owner, child.id(), group.persistent_receipt(keeper)?)?;
        activation.resume()?;
        Ok(())
    })();
    #[cfg(unix)]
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
