use super::*;
use sdable_core::error::ErrorInput;
use std::ffi::OsString;

#[cfg_attr(not(feature = "native-acceptance-test-support"), allow(dead_code))]
const VALIDATE_TURN_INSTRUCTIONS: &str = "--validate-turn-instructions";

pub(super) fn managed_acp_args(
    provider: &str,
    cli: &Path,
    mcp_host_script: &Path,
) -> Vec<OsString> {
    let mut args = vec![
        mcp_host_script
            .with_file_name("sdable-acp-bridge.mjs")
            .into_os_string(),
        provider.into(),
    ];
    #[cfg(feature = "native-acceptance-test-support")]
    if std::env::var("SDABLE_ACP_INSTRUCTIONS_ACCEPTANCE").as_deref() == Ok("1") {
        args.push(VALIDATE_TURN_INSTRUCTIONS.into());
    }
    args.push(cli.as_os_str().to_owned());
    args
}

impl AcpLaunchConfig {
    pub(super) fn connector_artifact(
        &self,
    ) -> Option<crate::agent_connectors::ConnectorArtifactIdentity> {
        let entry = self.args.last()?;
        crate::agent_connectors::artifact_identity(Path::new(entry), &self.adapter_id)
            .ok()
            .flatten()
    }

    pub(super) fn provider_definition(&self) -> &'static providers::ProviderDefinition {
        provider_definition(self.provider)
    }

    pub(super) fn instruction_hook_outcome_unknown(&self, error: &ErrorInput) -> bool {
        self.provider_definition()
            .local
            .instruction_hook_outcome_unknown(error)
    }

    pub(super) fn client_capabilities(&self) -> Value {
        let provider = self.provider_definition();
        let mut capabilities = provider.acp.client_capabilities();
        provider
            .local
            .augment_client_capabilities(&mut capabilities);
        capabilities["_meta"][super::tool_invocation::KEY] = json!({"version": 1});
        capabilities
    }
}

impl AcpServer {
    pub(super) fn apply_profile_post_initialize(
        &self,
        initialize_result: &Value,
    ) -> Result<(), ErrorInput> {
        let _ = initialize_result;
        if let Some(method_id) = provider_definition(self.provider)
            .local
            .required_authentication()
        {
            self.authenticate(method_id).map_err(|error| {
                let detail = format!(
                    "{} ACP provider initialization failed: {}",
                    self.display_name,
                    error.as_error()
                );
                error.context(detail)
            })?;
        }
        Ok(())
    }
}

pub(super) fn direct_acp_launch_config(
    adapter_id: &str,
    display_name: &str,
    provider: AcpProviderId,
    node: Option<&Path>,
    executable: &Path,
    mcp_host_script: &Path,
) -> AcpLaunchConfig {
    AcpLaunchConfig {
        adapter_id: adapter_id.to_string(),
        display_name: display_name.to_string(),
        provider,
        profile_executable: executable.to_path_buf(),
        program: executable.to_path_buf(),
        node_runtime: node.map(Path::to_path_buf),
        args: vec!["acp".into()],
        current_dir: executable.parent().unwrap_or(Path::new(".")).to_path_buf(),
        environment: BTreeMap::new(),
        removed_environment: BTreeSet::new(),
        default_model: String::new(),
        mcp_launcher: node.map(|node| AcpMcpLauncher {
            command: node.to_path_buf(),
            script: mcp_host_script.to_path_buf(),
        }),
    }
}

pub(super) fn custom_acp_launch_config(
    adapter_id: &str,
    display_name: &str,
    program: &Path,
    args: &[String],
    environment: &std::collections::BTreeMap<String, String>,
    node: Option<&Path>,
    mcp_host_script: &Path,
) -> AcpLaunchConfig {
    AcpLaunchConfig {
        adapter_id: adapter_id.to_string(),
        display_name: display_name.to_string(),
        provider: AcpProviderId::Custom,
        profile_executable: program.to_path_buf(),
        program: program.to_path_buf(),
        node_runtime: node.map(Path::to_path_buf),
        args: args.iter().map(std::ffi::OsString::from).collect(),
        current_dir: program.parent().unwrap_or(Path::new(".")).to_path_buf(),
        environment: environment
            .iter()
            .map(|(key, value)| (key.clone(), std::ffi::OsString::from(value)))
            .collect(),
        removed_environment: BTreeSet::new(),
        default_model: String::new(),
        mcp_launcher: node.map(|node| AcpMcpLauncher {
            command: node.to_path_buf(),
            script: mcp_host_script.to_path_buf(),
        }),
    }
}

#[cfg(test)]
pub(super) fn install_fixture_managed_entry(directory: &Path) {
    std::fs::write(
        directory.join("sdable-acp-bridge.mjs"),
        r#"
import {pathToFileURL} from 'node:url';
const entry = process.argv[3];
process.argv = [process.execPath, entry, ...process.argv.slice(4)];
await import(pathToFileURL(entry).href);
"#,
    )
    .unwrap();
}
