use super::gateway::{OpenSpecCommand, OpenSpecGateway};
use super::{OpenSpecRuntimeError, SchemaArtifact};
use crate::command_execution::CommandExecutor;
use crate::error::ErrorInput;
use std::{path::Path, time::Duration};

pub fn resolve_artifact_outputs(
    executor: &dyn CommandExecutor,
    workspace: &Path,
    resources: &Path,
    node: Option<&Path>,
    change_dir: &Path,
    artifacts: &[SchemaArtifact],
) -> Result<Vec<Vec<String>>, OpenSpecRuntimeError> {
    let gateway = OpenSpecGateway::for_resource(resources, node)?;
    resolve_artifact_outputs_with_gateway(executor, workspace, &gateway, change_dir, artifacts)
}

pub(super) fn resolve_artifact_outputs_with_gateway(
    executor: &dyn CommandExecutor,
    workspace: &Path,
    gateway: &OpenSpecGateway,
    change_dir: &Path,
    artifacts: &[SchemaArtifact],
) -> Result<Vec<Vec<String>>, OpenSpecRuntimeError> {
    let patterns = artifacts
        .iter()
        .map(|artifact| artifact.generates.as_str())
        .collect::<Vec<_>>();
    let patterns = serde_json::to_string(&patterns).map_err(output_error)?;
    let execution = gateway.execute_json(
        executor,
        workspace,
        OpenSpecCommand::ArtifactOutputs {
            change_dir,
            patterns: &patterns,
        },
        Duration::from_secs(30),
        Box::new(()),
    )?;
    if !execution.output.status.success() {
        return Err(OpenSpecRuntimeError::command_failed(
            "resolve artifact outputs",
            &execution.output,
        ));
    }
    serde_json::from_value(execution.value).map_err(output_error)
}

fn output_error(error: serde_json::Error) -> OpenSpecRuntimeError {
    OpenSpecRuntimeError::ProcessFailed(format!("OpenSpec artifact outputs: {error}"))
        .with_cause(ErrorInput::source(error))
}
