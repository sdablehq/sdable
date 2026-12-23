use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    time::Duration,
};

mod discovery;
mod version;

pub use discovery::{
    discover_node_paths, node_binary_name, resolve_nvm_default, unique_candidates,
};
pub use version::{parse_node_version, parse_stable_node_version};

pub const NODE_TIMEOUT: Duration = Duration::from_secs(2);
pub const NPM_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Debug, PartialEq, Eq)]
pub struct Observation {
    pub command: PathBuf,
    pub version: String,
}

#[derive(Debug)]
pub enum ProbeError<E> {
    Execution(E),
    Exit,
    Encoding(std::str::Utf8Error),
    InvalidVersion,
}

pub struct NodeProbe {
    command: Command,
}

impl NodeProbe {
    pub fn new(path: &Path) -> Self {
        let mut command = Command::new(path);
        command.arg("--version");
        Self { command }
    }

    pub fn command(&self) -> &Command {
        &self.command
    }

    pub fn run<E>(
        self,
        execute: impl FnOnce(Command, Duration) -> Result<Output, E>,
    ) -> Result<Observation, ProbeError<E>> {
        let command = PathBuf::from(self.command.get_program());
        let output = execute(self.command, NODE_TIMEOUT).map_err(ProbeError::Execution)?;
        if !output.status.success() {
            return Err(ProbeError::Exit);
        }
        let version = std::str::from_utf8(&output.stdout)
            .map_err(ProbeError::Encoding)?
            .trim();
        parse_node_version(version).ok_or(ProbeError::InvalidVersion)?;
        Ok(Observation {
            command,
            version: version.to_owned(),
        })
    }
}

pub fn probe_npm_beside<E>(
    node: &Path,
    execute: impl FnOnce(Command, Duration) -> Result<Output, E>,
) -> Option<Observation> {
    let command = node
        .parent()?
        .join(if cfg!(windows) { "npm.cmd" } else { "npm" });
    if !command.is_file() {
        return None;
    }
    let mut probe = Command::new(&command);
    configure_node_runtime_path(&mut probe, node).ok()?;
    probe.arg("--version");
    let output = execute(probe, NPM_TIMEOUT).ok()?;
    if !output.status.success() {
        return None;
    }
    let version = String::from_utf8_lossy(&output.stdout).trim().to_string();
    Some(Observation {
        command,
        version: if version.is_empty() {
            String::from("unknown")
        } else {
            version
        },
    })
}

pub fn node_command_is_executable(command: &Path) -> bool {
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
