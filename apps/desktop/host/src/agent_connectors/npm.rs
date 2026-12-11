use super::*;
use crate::application_configuration::ConnectorConfiguration;
use base64::Engine;
use std::sync::Arc;

#[derive(Deserialize)]
#[serde(tag = "status", rename_all = "lowercase", deny_unknown_fields)]
enum RegistryResult {
    Verified {
        integrity: Option<String>,
        archive: Option<RegistryArchive>,
    },
    Failed {
        code: String,
        message: String,
    },
}

async fn operation(
    staging_owner: Arc<tempfile::TempDir>,
    spec: &str,
    npm: &Path,
    node: &Path,
    configuration: &ConnectorConfiguration,
    action: &str,
    expected_integrity: Option<&str>,
) -> Result<RegistryResult, ErrorInput> {
    let staging = fs::canonicalize(staging_owner.path()).map_err(ErrorInput::source)?;
    let temporary = tempfile::tempdir_in(&staging).map_err(ErrorInput::source)?;
    let script = temporary.path().join("registry-operation.mjs");
    fs::write(
        &script,
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../.runtime/sdable-npm-registry.mjs"
        )),
    )
    .map_err(ErrorInput::source)?;
    let input = temporary.path().join("input.json");
    fs::write(
        &input,
        serde_json::to_vec(&serde_json::json!({
            "action": action,
            "npmPath": npm,
            "registry": configuration.npm_registry,
            "spec": spec,
            "workingDirectory": staging,
            "cache": staging.join("npm-cache"),
            "expectedIntegrity": expected_integrity,
        }))
        .map_err(ErrorInput::source)?,
    )
    .map_err(ErrorInput::source)?;
    let mut child = Command::new(node);
    sdable_core::node_runtime::configure_node_runtime_path(&mut child, node)
        .map_err(sdable_core::error::ErrorInput::message)?;
    child.current_dir(&staging).arg(script).arg(input);
    child.env_remove("NODE_OPTIONS");
    let output = crate::control_plane::process::output_with_lease_async(
        child,
        None,
        std::time::Duration::from_secs(15 * 60),
        "Agent connector Registry operation",
        (temporary, staging_owner),
        false,
    )
    .await?;
    let result: RegistryResult = serde_json::from_slice(&output.stdout).map_err(|error| {
        ErrorInput::source(error)
            .context("Connector Registry operation returned invalid diagnostics")
    })?;
    match result {
        result @ RegistryResult::Verified { .. } if output.status.success() => Ok(result),
        RegistryResult::Failed { code, message } => {
            let scope = sdable_core::error::ErrorScope::named(if action == "install" {
                "install_agent_connector"
            } else {
                "connectorCatalogRead"
            });
            let channel = format!(
                "{}@{}",
                configuration.catalog_package, configuration.catalog_tag
            );
            let subject = match action {
                "install" => format!("Installing {spec} from catalog {channel}"),
                "catalog" => format!("Reading catalog {spec}"),
                _ => format!("Probing {spec} for catalog {channel}"),
            };
            let mut error = scope.message(format!("{subject} failed: {message}"));
            error.context = serde_json::json!({
                "sourceCode": code,
                "stage": "registryOperation",
                "action": action,
                "spec": spec,
                "catalogPackage": configuration.catalog_package,
                "catalogTag": configuration.catalog_tag,
            });
            Err(error.into())
        }
        RegistryResult::Verified { .. } => {
            Err("Connector Registry operation did not complete".into())
        }
    }
}

pub(super) async fn integrity(
    npm: &Path,
    node: &Path,
    definition: &ConnectorDefinition,
    configuration: &ConnectorConfiguration,
) -> Result<String, ErrorInput> {
    let temporary = Arc::new(tempfile::tempdir().map_err(ErrorInput::source)?);
    let integrity = operation(
        temporary,
        &format!("{}@{}", definition.package, definition.version),
        npm,
        node,
        configuration,
        "probe",
        None,
    )
    .await?;
    let RegistryResult::Verified {
        integrity: Some(integrity),
        ..
    } = integrity
    else {
        return Err("Connector Registry probe omitted selected package integrity".into());
    };
    let bytes = integrity.strip_prefix("sha512-").and_then(|encoded| {
        base64::engine::general_purpose::STANDARD
            .decode(encoded)
            .ok()
    });
    if bytes.is_none_or(|bytes| bytes.len() != 64) {
        return Err("Connector package has no supported npm integrity".into());
    }
    Ok(integrity)
}

pub(super) async fn install(
    staging: &Arc<tempfile::TempDir>,
    definition: &ConnectorDefinition,
    expected_integrity: &str,
    npm: &Path,
    node: &Path,
    configuration: &ConnectorConfiguration,
) -> Result<(), ErrorInput> {
    operation(
        Arc::clone(staging),
        &format!("{}@{}", definition.package, definition.version),
        npm,
        node,
        configuration,
        "install",
        Some(expected_integrity),
    )
    .await?;
    Ok(())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RegistryArchive {
    pub name: String,
    pub version: String,
    pub integrity: String,
    pub url: String,
    pub bytes: String,
}

pub(super) async fn catalog(
    configuration: &ConnectorConfiguration,
    npm: &Path,
    node: &Path,
) -> Result<RegistryArchive, ErrorInput> {
    let temporary = Arc::new(tempfile::tempdir().map_err(ErrorInput::source)?);
    let result = operation(
        temporary,
        &format!(
            "{}@{}",
            configuration.catalog_package, configuration.catalog_tag
        ),
        npm,
        node,
        configuration,
        "catalog",
        None,
    )
    .await?;
    match result {
        RegistryResult::Verified {
            archive: Some(archive),
            ..
        } => Ok(archive),
        _ => Err("Connector Registry operation omitted the data archive".into()),
    }
}

#[cfg(test)]
mod tests;
