use super::OpenSpecRuntimeError;
use super::runtime_manifest::{read_runtime_manifest, verify_runtime_files};
use crate::command_execution::CommandExecutor;
use crate::error::ErrorInput;
use std::{
    ffi::{OsStr, OsString},
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    time::Duration,
};

#[cfg(test)]
const OPENSPEC_PACKAGE: &str = "@fission-ai/openspec";

pub(super) enum OpenSpecCommand<'a> {
    Init {
        language: Option<&'a str>,
    },
    NewChange {
        name: &'a str,
        description: &'a str,
        goal: &'a str,
        schema: &'a str,
    },
    Status {
        change: &'a str,
    },
    Instructions {
        artifact: &'a str,
        change: &'a str,
    },
    Context,
    SchemaWhich {
        name: &'a str,
    },
    SchemaValidate {
        name: &'a str,
    },
    ArtifactOutputs {
        change_dir: &'a Path,
        patterns: &'a str,
    },
    ShowDeltas {
        change: &'a str,
    },
    ShowSpec {
        spec: &'a str,
    },
    Validate {
        change: &'a str,
        strict: bool,
    },
    Archive {
        change: &'a str,
    },
}

impl OpenSpecCommand<'_> {
    pub(super) fn label(&self) -> &'static str {
        match self {
            Self::Init { .. } => "init",
            Self::NewChange { .. } => "new change",
            Self::Status { .. } => "status",
            Self::Instructions { .. } => "instructions",
            Self::Context => "context",
            Self::SchemaWhich { .. } => "schema which",
            Self::SchemaValidate { .. } => "schema validate",
            Self::ArtifactOutputs { .. } => "resolve artifact outputs",
            Self::ShowDeltas { .. } => "show",
            Self::ShowSpec { .. } => "show",
            Self::Validate { .. } => "validate",
            Self::Archive { .. } => "archive",
        }
    }

    fn reports_json_root(&self) -> bool {
        !matches!(
            self,
            Self::SchemaWhich { .. } | Self::SchemaValidate { .. } | Self::ArtifactOutputs { .. }
        )
    }

    fn append_arguments(&self, process: &mut Command) {
        match self {
            Self::Init { language } => {
                process.args(["init", "--tools", "none", "--profile", "core"]);
                if let Some(language) = language {
                    process.arg("--language").arg(language);
                }
            }
            Self::NewChange {
                name,
                description,
                goal,
                schema,
            } => {
                process.args([
                    "new",
                    "change",
                    name,
                    "--description",
                    description,
                    "--goal",
                    goal,
                    "--schema",
                    schema,
                    "--json",
                ]);
            }
            Self::Status { change } => {
                process.args(["status", "--change", change, "--json"]);
            }
            Self::Instructions { artifact, change } => {
                process.args(["instructions", artifact, "--change", change, "--json"]);
            }
            Self::Context => {
                process.args(["context", "--json"]);
            }
            Self::SchemaWhich { name } => {
                process.args(["schema", "which", name, "--json"]);
            }
            Self::SchemaValidate { name } => {
                process.args(["schema", "validate", name, "--json"]);
            }
            Self::ArtifactOutputs { .. } => {}
            Self::ShowDeltas { change } => {
                process.args([
                    "show",
                    change,
                    "--json",
                    "--deltas-only",
                    "--no-interactive",
                ]);
            }
            Self::ShowSpec { spec } => {
                process.args(["show", spec, "--type", "spec", "--json", "--no-interactive"]);
            }
            Self::Validate { change, strict } => {
                process.args(["validate", change, "--json", "--no-interactive"]);
                if *strict {
                    process.arg("--strict");
                }
            }
            Self::Archive { change } => {
                process.args(["archive", change, "--yes", "--json"]);
            }
        }
    }
}

#[derive(Debug)]
pub(super) struct OpenSpecJsonOutput {
    pub(super) value: serde_json::Value,
    pub(super) output: Output,
}

#[derive(Debug)]
pub(super) struct OpenSpecGateway {
    node_command: PathBuf,
    cli_path: PathBuf,
    package: String,
    version: String,
    manifest_digest: String,
}

impl OpenSpecGateway {
    pub(super) fn for_resource(
        resource_dir: &Path,
        selected_node_command: Option<&Path>,
    ) -> Result<Self, OpenSpecRuntimeError> {
        if !resource_dir.is_absolute() {
            return Err(OpenSpecRuntimeError::Manifest(
                "Managed OpenSpec resource directory must be absolute".into(),
            ));
        }
        let node_command = selected_node_command.ok_or_else(|| {
            OpenSpecRuntimeError::NodeUnavailable(
                "Node runtime has not been confirmed; open Settings".into(),
            )
        })?;
        let manifest = read_runtime_manifest(resource_dir)?;
        let cli_path = verify_runtime_files(resource_dir, &manifest)?;
        let manifest_digest = manifest.digest().to_string();
        Self::from_paths_with_identity(
            node_command,
            &cli_path,
            manifest.package,
            manifest.version,
            manifest_digest,
        )
    }

    #[cfg(test)]
    pub(super) fn from_paths(
        node_command: &Path,
        cli_path: &Path,
    ) -> Result<Self, OpenSpecRuntimeError> {
        Self::from_paths_with_identity(
            node_command,
            cli_path,
            OPENSPEC_PACKAGE.into(),
            "explicit".into(),
            "explicit".into(),
        )
    }

    fn from_paths_with_identity(
        node_command: &Path,
        cli_path: &Path,
        package: String,
        version: String,
        manifest_digest: String,
    ) -> Result<Self, OpenSpecRuntimeError> {
        if !node_command.is_absolute() {
            return Err(OpenSpecRuntimeError::NodeUnavailable(
                "Node runtime must be an explicit absolute path".into(),
            ));
        }
        if !cli_path.is_absolute() || !cli_path.is_file() {
            return Err(OpenSpecRuntimeError::CliUnavailable(cli_path.to_path_buf()));
        }
        Ok(Self {
            node_command: node_command.to_path_buf(),
            cli_path: cli_path.to_path_buf(),
            package,
            version,
            manifest_digest,
        })
    }

    pub(super) fn node_command(&self) -> &Path {
        &self.node_command
    }

    pub(super) fn cli_path(&self) -> &Path {
        &self.cli_path
    }

    pub(super) fn version(&self) -> &str {
        &self.version
    }

    pub(super) fn manifest_digest(&self) -> &str {
        &self.manifest_digest
    }

    pub(super) fn execute_non_json(
        &self,
        executor: &dyn CommandExecutor,
        worktree: &Path,
        command: OpenSpecCommand<'_>,
        timeout: Duration,
        lease: Box<dyn Send>,
    ) -> Result<Output, OpenSpecRuntimeError> {
        let isolated = IsolatedEnvironment::create()
            .map_err(|error| command_error(&command, worktree, self, error))?;
        let process = self.command(
            worktree,
            &command,
            &isolated,
            std::env::vars_os().collect::<Vec<_>>(),
        )?;
        executor
            .output(process, None, timeout, lease)
            .map_err(|error| command_error(&command, worktree, self, error))
    }

    pub(super) fn execute_json(
        &self,
        executor: &dyn CommandExecutor,
        worktree: &Path,
        command: OpenSpecCommand<'_>,
        timeout: Duration,
        lease: Box<dyn Send>,
    ) -> Result<OpenSpecJsonOutput, OpenSpecRuntimeError> {
        let label = command.label();
        let reports_json_root = command.reports_json_root();
        let output = self.execute_non_json(executor, worktree, command, timeout, lease)?;
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        let value = serde_json::from_str::<serde_json::Value>(&stdout).map_err(|error| {
            if !output.status.success() {
                return OpenSpecRuntimeError::command_failed(label, &output)
                    .with_cause(ErrorInput::source(error));
            }
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            OpenSpecRuntimeError::ProcessFailed(format!(
                "OpenSpec {label} returned invalid JSON: {error}; exit={}; output={stdout}; stderr={}",
                output.status,
                if stderr.is_empty() { "<empty>" } else { &stderr }
            ))
            .with_cause(ErrorInput::source(error))
        })?;
        if reports_json_root {
            if !output.status.success() && value["root"].is_null() {
                return Err(OpenSpecRuntimeError::command_failed(label, &output));
            }
            verify_json_root(&value, worktree)?;
        }
        Ok(OpenSpecJsonOutput { value, output })
    }

    fn command(
        &self,
        worktree: &Path,
        operation: &OpenSpecCommand<'_>,
        isolated: &IsolatedEnvironment,
        inherited: Vec<(OsString, OsString)>,
    ) -> Result<Command, OpenSpecRuntimeError> {
        let mut process = Command::new(&self.node_command);
        if let OpenSpecCommand::ArtifactOutputs {
            change_dir,
            patterns,
        } = operation
        {
            process
                .args([
                    "--input-type=module",
                    "--eval",
                    include_str!("artifact_outputs.mjs"),
                    "--",
                ])
                .arg(&self.cli_path)
                .arg(change_dir)
                .arg(patterns);
        } else {
            process.arg(&self.cli_path);
            operation.append_arguments(&mut process);
        }
        process.current_dir(exact_command_root(worktree)?);

        for (key, _) in inherited {
            if unsafe_inherited_key(&key) {
                process.env_remove(key);
            }
        }

        let node_directory = self.node_command.parent().unwrap_or_else(|| Path::new(""));
        let mut search_path = vec![node_directory.to_path_buf()];
        search_path.extend(
            crate::node_runtime::system_search_directories()
                .iter()
                .map(PathBuf::from),
        );

        let path = std::env::join_paths(search_path).map_err(|error| {
            command_error(
                operation,
                worktree,
                self,
                ErrorInput::message(error.to_string()),
            )
        })?;
        process
            .env("PATH", path)
            .env("HOME", &isolated.home)
            .env("USERPROFILE", &isolated.home)
            .env("XDG_CONFIG_HOME", &isolated.config)
            .env("XDG_DATA_HOME", &isolated.data)
            .env("XDG_CACHE_HOME", &isolated.cache)
            .env("XDG_STATE_HOME", &isolated.state)
            .env("APPDATA", &isolated.config)
            .env("LOCALAPPDATA", &isolated.data)
            .env("TMPDIR", &isolated.temporary)
            .env("TEMP", &isolated.temporary)
            .env("TMP", &isolated.temporary)
            .env("OPENSPEC_TELEMETRY", "0")
            .env("OPENSPEC_NO_UPDATE_CHECK", "1")
            .env("DO_NOT_TRACK", "1")
            .env("NO_COLOR", "1");
        Ok(process)
    }
}

fn exact_command_root(worktree: &Path) -> Result<PathBuf, OpenSpecRuntimeError> {
    let metadata = fs::symlink_metadata(worktree).map_err(|error| {
        OpenSpecRuntimeError::ProcessFailed(format!("OpenSpec command root is unreadable: {error}"))
            .with_cause(ErrorInput::from(error))
    })?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(OpenSpecRuntimeError::SourceMissing(worktree.to_path_buf()));
    }
    worktree.canonicalize().map_err(|error| {
        OpenSpecRuntimeError::ProcessFailed(format!("OpenSpec command root is unreadable: {error}"))
            .with_cause(ErrorInput::from(error))
    })?;
    Ok(worktree.to_path_buf())
}

pub(super) fn verify_json_root(
    value: &serde_json::Value,
    worktree_path: &Path,
) -> Result<(), OpenSpecRuntimeError> {
    let reported = value
        .get("root")
        .and_then(|root| root.get("path"))
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| {
            OpenSpecRuntimeError::ProcessFailed(
                "OpenSpec JSON result did not report its project root".into(),
            )
        })?;
    verify_reported_root(Path::new(reported), worktree_path)
}

fn verify_reported_root(reported: &Path, worktree_path: &Path) -> Result<(), OpenSpecRuntimeError> {
    let reported = reported.canonicalize().map_err(|error| {
        OpenSpecRuntimeError::ProcessFailed(format!(
            "OpenSpec reported an unreadable project root: {error}"
        ))
        .with_cause(ErrorInput::from(error))
    })?;
    let expected = worktree_path.canonicalize().map_err(|error| {
        OpenSpecRuntimeError::ProcessFailed(format!("OpenSpec target root is unreadable: {error}"))
            .with_cause(ErrorInput::from(error))
    })?;
    if reported != expected {
        return Err(OpenSpecRuntimeError::ProcessFailed(format!(
            "OpenSpec selected a different project root: {}",
            reported.display()
        )));
    }
    Ok(())
}

struct IsolatedEnvironment {
    _root: tempfile::TempDir,
    config: PathBuf,
    data: PathBuf,
    cache: PathBuf,
    state: PathBuf,
    home: PathBuf,
    temporary: PathBuf,
}

impl IsolatedEnvironment {
    fn create() -> Result<Self, ErrorInput> {
        let root = tempfile::Builder::new()
            .prefix("sdable-openspec-")
            .tempdir()
            .map_err(ErrorInput::from)?;
        let environment = Self {
            config: root.path().join("config"),
            data: root.path().join("data"),
            cache: root.path().join("cache"),
            state: root.path().join("state"),
            home: root.path().join("home"),
            temporary: root.path().join("tmp"),
            _root: root,
        };
        for directory in [
            &environment.config,
            &environment.data,
            &environment.cache,
            &environment.state,
            &environment.home,
            &environment.temporary,
        ] {
            fs::create_dir_all(directory).map_err(ErrorInput::from)?;
        }
        Ok(environment)
    }
}

fn unsafe_inherited_key(key: &OsStr) -> bool {
    let key = key.to_string_lossy().to_ascii_lowercase();
    key.starts_with("openspec_")
        || key.starts_with("node_")
        || key.starts_with("npm_config_")
        || key.starts_with("git_")
        || matches!(
            key.as_str(),
            "bash_env"
                | "editor"
                | "env"
                | "http_proxy"
                | "https_proxy"
                | "all_proxy"
                | "no_proxy"
                | "shell"
                | "visual"
                | "zdotdir"
        )
}

fn command_error(
    operation: &OpenSpecCommand<'_>,
    worktree: &Path,
    runtime: &OpenSpecGateway,
    error: ErrorInput,
) -> OpenSpecRuntimeError {
    OpenSpecRuntimeError::ProcessFailed(format!(
        "OpenSpec {}@{} [manifest {}] {} execution failed; cwd={}; command={} {}; cause={}",
        runtime.package,
        runtime.version,
        runtime.manifest_digest,
        operation.label(),
        worktree.display(),
        runtime.node_command.display(),
        runtime.cli_path.display(),
        error.as_error()
    ))
    .with_cause(error)
}

#[cfg(test)]
#[path = "gateway/tests.rs"]
mod tests;
