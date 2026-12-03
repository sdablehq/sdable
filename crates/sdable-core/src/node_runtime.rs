use crate::command_execution::CommandExecutor;
use crate::error::ErrorInput;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet,
    env, fs,
    path::{Path, PathBuf},
    process::Command,
    thread,
    time::Duration,
};

mod probe;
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
    pub fn storage_identity() -> crate::configuration_storage::ConfigurationIdentity {
        crate::configuration_storage::ConfigurationIdentity::application("app.node-runtime")
    }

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

fn node_command_is_executable(command: &Path) -> bool {
    if !command.is_absolute() {
        return false;
    }
    let Ok(metadata) = fs::metadata(command) else {
        return false;
    };
    if !metadata.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        metadata.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        true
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

pub fn configure_node_runtime_path(command: &mut Command, node: &Path) -> Result<(), String> {
    let Some(directory) = node.parent() else {
        return Err("configured Node Runtime has no executable directory".to_string());
    };
    let mut paths = vec![directory.to_path_buf()];
    let explicit_path = command
        .get_envs()
        .find(|(key, _)| *key == "PATH")
        .map(|(_, value)| value.map(std::ffi::OsStr::to_os_string));
    let path = explicit_path.unwrap_or_else(|| env::var_os("PATH"));
    if let Some(path) = path {
        paths.extend(env::split_paths(&path));
    }
    command.env(
        "PATH",
        env::join_paths(paths).map_err(|error| error.to_string())?,
    );
    Ok(())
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
    let mut seen = BTreeSet::new();
    paths.retain(|(path, _)| seen.insert(path.canonicalize().unwrap_or_else(|_| path.clone())));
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
            ProbeDiagnostic::new(&Command::new(node_binary_name()), Duration::from_secs(2))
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

fn discover_node_paths() -> Vec<(PathBuf, &'static str)> {
    let mut paths = Vec::<(PathBuf, &'static str)>::new();
    if let Some(path) = env::var_os("PATH") {
        for directory in env::split_paths(&path) {
            paths.push((directory.join(node_binary_name()), "environment"));
        }
    }
    #[cfg(target_os = "macos")]
    {
        paths.push((PathBuf::from("/opt/homebrew/bin/node"), "homebrew"));
        paths.push((PathBuf::from("/usr/local/bin/node"), "system"));
    }
    #[cfg(target_os = "linux")]
    {
        paths.push((PathBuf::from("/usr/local/bin/node"), "system"));
        paths.push((PathBuf::from("/usr/bin/node"), "system"));
        paths.push((
            PathBuf::from("/home/linuxbrew/.linuxbrew/bin/node"),
            "homebrew",
        ));
    }
    #[cfg(target_os = "windows")]
    if let Some(program_files) = env::var_os("ProgramFiles").map(PathBuf::from) {
        paths.push((program_files.join("nodejs/node.exe"), "system"));
    }
    if let Some(home) = env::var_os("HOME").map(PathBuf::from) {
        paths.push((home.join(".volta/bin/node"), "volta"));
        paths.push((home.join(".local/share/mise/shims/node"), "mise"));
        paths.push((home.join(".asdf/shims/node"), "asdf"));
        paths.push((
            home.join(".local/share/fnm/aliases/default/bin/node"),
            "fnm",
        ));
        paths.push((home.join(".fnm/aliases/default/bin/node"), "fnm"));
        if let Some(default) = resolve_nvm_default(&home.join(".nvm")) {
            paths.push((default, "nvm"));
        }
    }

    let mut seen = BTreeSet::new();
    let mut unique_paths = Vec::new();
    for (path, source) in paths {
        if !path.is_file() {
            continue;
        }
        let identity = path
            .canonicalize()
            .unwrap_or_else(|_| path.clone())
            .to_string_lossy()
            .to_string();
        if !seen.insert(identity) {
            continue;
        }
        unique_paths.push((path, source));
    }
    unique_paths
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

fn node_binary_name() -> &'static str {
    if cfg!(windows) { "node.exe" } else { "node" }
}

pub(crate) fn resolve_nvm_default(nvm_root: &Path) -> Option<PathBuf> {
    let versions_root = nvm_root.join("versions/node");
    let mut versions = fs::read_dir(&versions_root)
        .ok()?
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().to_string();
            let parsed = parse_node_version(&name)?;
            let command = entry.path().join("bin/node");
            command.is_file().then_some((parsed, name, command))
        })
        .collect::<Vec<_>>();
    versions.sort_by(|left, right| right.0.cmp(&left.0));
    let alias = fs::read_to_string(nvm_root.join("alias/default"))
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());
    let resolved_alias = alias
        .as_deref()
        .and_then(|alias| resolve_nvm_alias(nvm_root, alias, 0));
    let selected = match resolved_alias.as_deref() {
        Some("node" | "stable") | None => versions.first(),
        Some(alias) => versions.iter().find(|(_, name, _)| {
            name.trim_start_matches('v') == alias
                || name
                    .trim_start_matches('v')
                    .starts_with(&format!("{alias}."))
        }),
    }?;
    Some(selected.2.clone())
}

fn resolve_nvm_alias(nvm_root: &Path, alias: &str, depth: usize) -> Option<String> {
    if depth > 8 {
        return None;
    }
    let alias = alias.trim().trim_start_matches('v');
    if alias.is_empty() {
        return None;
    }
    if matches!(alias, "node" | "stable") {
        return Some(alias.to_string());
    }
    let alias_path = nvm_root.join("alias").join(alias);
    match fs::read_to_string(alias_path) {
        Ok(value) => resolve_nvm_alias(nvm_root, value.trim(), depth + 1),
        Err(_) => Some(alias.to_string()),
    }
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
    let mut process = Command::new(command);
    process.arg("--version");
    let mut diagnostic = ProbeDiagnostic::new(&process, Duration::from_secs(2));
    let output = command_output_checked(executor, process, &mut diagnostic)?;
    if !output.status.success() {
        return Err(diagnostic
            .failure("exit", "Node version probe exited unsuccessfully", None)
            .into());
    }
    let version = std::str::from_utf8(&output.stdout)
        .map_err(|error| {
            diagnostic.failure(
                "parse",
                "Node version output is not UTF-8",
                Some(error.into()),
            )
        })?
        .trim()
        .to_string();
    parse_node_version(&version).ok_or_else(|| {
        diagnostic.failure("parse", "Node version output is not a valid version", None)
    })?;
    Ok(NodeRuntimeStatus {
        available: true,
        supported: true,
        command: Some(command.to_string_lossy().to_string()),
        version: Some(version),
        minimum_version: String::new(),
        source: Some(source.to_string()),
        npm: None,
    })
}

pub(crate) fn parse_stable_node_version(value: &str) -> Option<(u64, u64, u64)> {
    let value = value.trim().strip_prefix('v').unwrap_or(value.trim());
    if value.contains('-') {
        return None;
    }
    let core = value.split('+').next().unwrap_or(value);
    parse_node_version(core)
}

fn probe_npm_beside(executor: &dyn CommandExecutor, node: &Path) -> Option<NodeNpmRuntime> {
    let directory = node.parent()?;
    let command = directory.join(if cfg!(windows) { "npm.cmd" } else { "npm" });
    if !command.is_file() {
        return None;
    }
    let mut probe = Command::new(&command);
    if configure_node_runtime_path(&mut probe, node).is_err() {
        return None;
    }
    probe.arg("--version");
    let output = command_output_with_timeout(executor, probe, Duration::from_secs(5))?;
    if !output.status.success() {
        return None;
    }
    let version = String::from_utf8_lossy(&output.stdout).trim().to_string();
    Some(NodeNpmRuntime {
        command: command.to_string_lossy().to_string(),
        version: if version.is_empty() {
            String::from("unknown")
        } else {
            version
        },
    })
}

pub(crate) fn command_output_with_timeout(
    executor: &dyn CommandExecutor,
    command: Command,
    timeout: Duration,
) -> Option<std::process::Output> {
    let mut diagnostic = ProbeDiagnostic::new(&command, timeout);
    command_output_checked(executor, command, &mut diagnostic).ok()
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

pub(crate) fn parse_node_version(value: &str) -> Option<(u64, u64, u64)> {
    let value = value.trim().strip_prefix('v').unwrap_or(value.trim());
    let valid_identifiers = |suffix: &str, prerelease: bool| {
        suffix.split('.').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
                && !(prerelease
                    && part.len() > 1
                    && part.starts_with('0')
                    && part.bytes().all(|byte| byte.is_ascii_digit()))
        })
    };
    let (value, build) = value
        .split_once('+')
        .map_or((value, None), |(value, build)| (value, Some(build)));
    if build.is_some_and(|build| !valid_identifiers(build, false)) {
        return None;
    }
    let (value, prerelease) = value
        .split_once('-')
        .map_or((value, None), |(value, suffix)| (value, Some(suffix)));
    if prerelease.is_some_and(|suffix| !valid_identifiers(suffix, true)) {
        return None;
    }
    let mut parts = value.split('.');
    let mut number = || {
        let part = parts.next()?;
        if part.is_empty()
            || !part.bytes().all(|byte| byte.is_ascii_digit())
            || (part.len() > 1 && part.starts_with('0'))
        {
            return None;
        }
        part.parse::<u64>().ok()
    };
    let version = (number()?, number()?, number()?);
    if parts.next().is_some() {
        return None;
    }
    Some(version)
}

pub fn unchecked_node_status(command: Option<&Path>) -> NodeRuntimeStatus {
    command
        .map(unavailable_selected_node_status)
        .unwrap_or_else(unavailable_node_status)
}
