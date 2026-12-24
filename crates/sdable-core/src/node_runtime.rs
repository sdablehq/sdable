use crate::command_execution::CommandExecutor;
use crate::diagnostics::ErrorInput;
use crate::error_catalog::ErrorScope;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    path::{Path, PathBuf},
    process::Command,
    thread,
};

pub use node_runtime_probe::configure_node_runtime_path;
#[cfg(test)]
pub(crate) use node_runtime_probe::resolve_nvm_default;
use node_runtime_probe::{
    NODE_TIMEOUT, NodeProbe, ProbeError, discover_node_paths, node_binary_name,
    node_command_is_executable, parse_stable_node_version, unique_candidates,
};
pub(crate) use node_runtime_probe::{parse_node_version, system_search_directories};

mod probe;

fn probe_scope() -> &'static crate::diagnostics::ErrorDescriptor {
    ErrorScope::named("nodeRuntimeProbeFailed").descriptor()
}

#[cfg(test)]
pub(crate) use probe::test_executor::TestCommandExecutor;
#[cfg(test)]
mod tests;

use probe::{ProbeDiagnostic, command_output_checked};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NodeRuntimeStatus {
    pub available: bool,
    pub supported: bool,
    pub command: Option<String>,
    pub version: Option<String>,
    pub minimum_version: String,
    pub source: Option<String>,
    pub npm: Option<NodeNpmRuntime>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NodeNpmRuntime {
    pub command: String,
    pub version: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NodeRuntimeConfiguration {
    #[serde(default)]
    selected_command: Option<PathBuf>,
    #[serde(default)]
    pub(crate) user_added_commands: Vec<PathBuf>,
    pub discovered: Option<DiscoveredNode>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DiscoveredNode {
    pub command: PathBuf,
    pub version: Option<String>,
}

impl NodeRuntimeConfiguration {
    pub fn execution_command(&self) -> Result<&Path, ErrorInput> {
        self.selected_command()
            .or_else(|| self.discovered.as_ref().map(|entry| entry.command.as_path()))
            .ok_or_else(|| ErrorInput::message("Node executable is not configured; choose a path or explicitly discover one in Settings"))
    }

    pub fn execution_status(&self) -> Result<NodeRuntimeStatus, ErrorInput> {
        let command = self.execution_command()?;
        let version = self
            .discovered
            .as_ref()
            .filter(|entry| entry.command == command)
            .and_then(|entry| entry.version.clone());
        let available = node_command_is_executable(command);
        Ok(NodeRuntimeStatus {
            available,
            supported: available && version.as_deref().and_then(parse_node_version).is_some(),
            command: Some(command.to_string_lossy().into_owned()),
            version,
            minimum_version: String::new(),
            source: Some(
                if self.selected_command.is_some() {
                    "selected"
                } else {
                    "discovered"
                }
                .into(),
            ),
            npm: Some(NodeNpmRuntime {
                command: command.with_file_name("npm").to_string_lossy().into_owned(),
                version: String::new(),
            }),
        })
    }
    pub fn record_discovered(&mut self, status: &NodeRuntimeStatus) {
        if let Some(command) = &status.command {
            self.discovered = Some(DiscoveredNode {
                command: command.into(),
                version: status.version.clone(),
            });
        }
    }
    pub fn selected_command(&self) -> Option<&Path> {
        self.selected_command.as_deref()
    }

    pub fn select(&mut self, command: Option<PathBuf>) {
        self.selected_command = command;
    }

    pub fn add_and_select(&mut self, command: PathBuf) {
        if !self.user_added_commands.contains(&command) {
            self.user_added_commands.push(command.clone());
        }
        self.select(Some(command));
    }
}

impl NodeRuntimeStatus {
    pub fn executable_ready(&self) -> bool {
        self.available && self.command.is_some()
    }

    pub(crate) fn satisfies_minimum(&self, minimum: (u64, u64, u64)) -> bool {
        self.available
            && self
                .version
                .as_deref()
                .and_then(parse_stable_node_version)
                .is_some_and(|version| version >= minimum)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NodeExecutionBasis {
    pub command: PathBuf,
    pub version: String,
    pub digest: String,
}

impl NodeExecutionBasis {
    pub fn configure_command(&self, command: &mut Command) -> Result<(), String> {
        configure_node_runtime_path(command, &self.command)
    }
}

pub fn detect_node_runtime(
    executor: &dyn CommandExecutor,
    configuration: &NodeRuntimeConfiguration,
) -> Result<NodeRuntimeStatus, ErrorInput> {
    if let Some(selected) = configuration.selected_command() {
        return probe_node_command_checked(executor, selected, "selected");
    }
    Ok(check_automatic_node_runtime(executor, configuration)?.node)
}

fn check_automatic_node_runtime(
    executor: &dyn CommandExecutor,
    configuration: &NodeRuntimeConfiguration,
) -> Result<NodeRuntimeResolution, ErrorInput> {
    let mut paths = discover_node_paths();
    paths.extend(
        configuration
            .user_added_commands
            .iter()
            .cloned()
            .map(|path| (path, "added")),
    );
    let paths = unique_candidates(paths);
    let results = thread::scope(|scope| {
        let handles = paths
            .into_iter()
            .map(|(path, source)| {
                scope.spawn(move || probe_node_command_checked(executor, &path, source))
            })
            .collect::<Vec<_>>();
        handles
            .into_iter()
            .map(|handle| handle.join().expect("Node probe worker"))
            .collect::<Vec<_>>()
    });
    let mut candidates = Vec::new();
    let mut failure = None;
    for result in results {
        match result {
            Ok(node) => candidates.push(node),
            Err(error) if failure.is_none() => failure = Some(error),
            Err(_) => {}
        }
    }
    let node = select_automatic_candidate(&candidates).ok_or_else(|| {
        failure.unwrap_or_else(|| {
            ProbeDiagnostic::new(
                &Command::new(node_binary_name()),
                NODE_TIMEOUT,
                probe_scope(),
            )
            .failure("resolve", "No Node executable was found", None)
            .into()
        })
    })?;
    Ok(NodeRuntimeResolution {
        node,
        candidates,
        selection: "automatic".into(),
    })
}

#[derive(Clone)]
pub(crate) struct NodeRuntimeResolution {
    pub(crate) node: NodeRuntimeStatus,
    pub(crate) candidates: Vec<NodeRuntimeStatus>,
    pub(crate) selection: String,
}

pub(crate) fn resolve_node_runtime_checked(
    executor: &dyn CommandExecutor,
    configuration: &NodeRuntimeConfiguration,
) -> Result<NodeRuntimeResolution, ErrorInput> {
    let Some(selected) = configuration.selected_command() else {
        let mut resolution = check_automatic_node_runtime(executor, configuration)?;
        for candidate in &mut resolution.candidates {
            candidate.npm = candidate
                .command
                .as_deref()
                .and_then(|command| probe_npm_beside(executor, Path::new(command)));
        }
        resolution.node =
            select_automatic_candidate(&resolution.candidates).expect("checked automatic Node");
        return Ok(resolution);
    };
    let mut node = detect_node_runtime(executor, configuration)?;
    node.npm = probe_npm_beside(executor, selected);
    let mut candidates = discover_node_candidates_with_observation(executor, Some(&node));
    for command in &configuration.user_added_commands {
        if !candidates
            .iter()
            .any(|existing| existing.command.as_deref() == command.to_str())
            && let Some(candidate) = probe_node_candidate(executor, command, "added", Some(&node))
        {
            candidates.push(candidate);
        }
    }
    if !candidates
        .iter()
        .any(|candidate| candidate.command == node.command)
    {
        candidates.push(node.clone());
    }
    Ok(NodeRuntimeResolution {
        node,
        candidates,
        selection: "selected".into(),
    })
}

pub fn node_execution_basis(node: &NodeRuntimeStatus) -> Option<NodeExecutionBasis> {
    if !node.executable_ready() {
        return None;
    }
    let command = PathBuf::from(node.command.as_deref()?);
    let version = node.version.clone().unwrap_or_default();
    let mut digest = Sha256::new();
    digest.update(b"node-execution-basis-v1\0");
    digest.update(command.as_os_str().as_encoded_bytes());
    digest.update(b"\0");
    digest.update(node.version.as_deref().unwrap_or_default().as_bytes());

    Some(NodeExecutionBasis {
        command,
        version,
        digest: format!("sha256:{:x}", digest.finalize()),
    })
}

pub(crate) fn select_automatic_candidate(
    candidates: &[NodeRuntimeStatus],
) -> Option<NodeRuntimeStatus> {
    candidates
        .iter()
        .filter(|candidate| candidate.supported)
        .max_by_key(|candidate| {
            candidate
                .version
                .as_deref()
                .and_then(parse_node_version)
                .unwrap_or_default()
        })
        .cloned()
        .or_else(|| candidates.first().cloned())
}

fn discover_node_candidates_with_observation(
    executor: &dyn CommandExecutor,
    observed: Option<&NodeRuntimeStatus>,
) -> Vec<NodeRuntimeStatus> {
    thread::scope(|scope| {
        discover_node_paths()
            .into_iter()
            .map(|(path, source)| {
                scope.spawn(move || probe_node_candidate(executor, &path, source, observed))
            })
            .collect::<Vec<_>>()
            .into_iter()
            .filter_map(|handle| handle.join().ok().flatten())
            .collect()
    })
}

fn probe_node_candidate(
    executor: &dyn CommandExecutor,
    command: &Path,
    source: &str,
    observed: Option<&NodeRuntimeStatus>,
) -> Option<NodeRuntimeStatus> {
    if let Some(observed) = observed
        && let Some(original) = observed.command.as_deref().map(Path::new)
        && (original == command
            || original
                .canonicalize()
                .ok()
                .zip(command.canonicalize().ok())
                .is_some_and(|(left, right)| left == right))
    {
        let mut candidate = observed.clone();
        candidate.command = Some(command.to_string_lossy().into_owned());
        candidate.source = Some(source.into());
        if command != original {
            candidate.npm = probe_npm_beside(executor, command);
        }
        return Some(candidate);
    }
    probe_node_command(executor, command, source)
}

pub(crate) fn probe_node_command(
    executor: &dyn CommandExecutor,
    command: &Path,
    source: &str,
) -> Option<NodeRuntimeStatus> {
    let mut status = probe_node_command_checked(executor, command, source).ok()?;
    status.npm = probe_npm_beside(executor, command);
    Some(status)
}

fn probe_node_command_checked(
    executor: &dyn CommandExecutor,
    command: &Path,
    source: &str,
) -> Result<NodeRuntimeStatus, ErrorInput> {
    let probe = NodeProbe::new(command);
    let mut diagnostic = ProbeDiagnostic::new(probe.command(), NODE_TIMEOUT, probe_scope());
    let observation = probe
        .run(|process, _| command_output_checked(executor, process, &mut diagnostic))
        .map_err(|failure| match failure {
            ProbeError::Execution(error) => error,
            ProbeError::Exit => diagnostic
                .failure("exit", "Node version probe exited unsuccessfully", None)
                .into(),
            ProbeError::Encoding(error) => diagnostic
                .failure(
                    "parse",
                    "Node version output is not UTF-8",
                    Some(error.into()),
                )
                .into(),
            ProbeError::InvalidVersion => diagnostic
                .failure("parse", "Node version output is not a valid version", None)
                .into(),
        })?;
    Ok(NodeRuntimeStatus {
        available: true,
        supported: true,
        command: Some(observation.command.to_string_lossy().into_owned()),
        version: Some(observation.version),
        minimum_version: String::new(),
        source: Some(source.to_string()),
        npm: None,
    })
}

fn probe_npm_beside(executor: &dyn CommandExecutor, node: &Path) -> Option<NodeNpmRuntime> {
    let npm = node_runtime_probe::probe_npm_beside(node, |command, timeout| {
        executor.output(command, None, timeout, Box::new(()))
    })?;
    Some(NodeNpmRuntime {
        command: npm.command.to_string_lossy().into_owned(),
        version: npm.version,
    })
}

fn unavailable_node_status() -> NodeRuntimeStatus {
    NodeRuntimeStatus {
        available: false,
        supported: false,
        command: None,
        version: None,
        minimum_version: String::new(),
        source: None,
        npm: None,
    }
}

fn unavailable_selected_node_status(command: &Path) -> NodeRuntimeStatus {
    let mut status = unavailable_node_status();
    status.command = Some(command.to_string_lossy().to_string());
    status.source = Some("selected".to_string());
    status
}

pub fn unchecked_node_status(command: Option<&Path>) -> NodeRuntimeStatus {
    command
        .map(unavailable_selected_node_status)
        .unwrap_or_else(unavailable_node_status)
}
