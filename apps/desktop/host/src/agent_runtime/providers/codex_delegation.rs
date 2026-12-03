use sdable_core::error::ErrorInput;
use std::{path::Path, process::Command};

pub(super) async fn validate(executable: &Path) -> Result<(), ErrorInput> {
    let mut command = Command::new(executable);
    crate::configure_managed_agent_command(&mut command);
    command.args([
        "-c",
        "features.multi_agent=false",
        "-c",
        "features.multi_agent_v2=false",
        "-c",
        "agents.enabled=false",
        "features",
        "list",
    ]);
    let output = crate::control_plane::process::output_with_timeout_async(
        command,
        std::time::Duration::from_secs(10),
        "managed subagent isolation probe",
    )
    .await
    .map_err(|error| {
        let detail = format!(
            "Cannot verify managed subagent isolation: {error}",
            error = error.as_error()
        );
        ErrorInput::from(error).context(detail)
    })?;
    if !output.status.success() {
        return Err("Selected Agent executable could not verify native delegation controls".into());
    }
    let output = String::from_utf8_lossy(&output.stdout);
    if native_delegation_disabled(&output) {
        Ok(())
    } else {
        Err("Selected Agent executable does not confirm native delegation is disabled".into())
    }
}

fn native_delegation_disabled(output: &str) -> bool {
    ["multi_agent", "multi_agent_v2"].iter().all(|name| {
        output
            .lines()
            .find(|line| line.split_whitespace().next() == Some(name))
            .is_some_and(|line| line.split_whitespace().last() == Some("false"))
    })
}

#[cfg(test)]
mod tests;
