use sdable_core::error::{ErrorInput, ErrorScope};
use serde::Deserialize;
use std::{
    fs,
    path::{Component, Path, PathBuf},
};

#[cfg(not(windows))]
const DISTRIBUTION: &str = include_str!("../../../../third-party/git/distribution.json");
#[cfg(windows)]
const DISTRIBUTION: &str =
    include_str!("../../../../third-party/git/distribution.windows-x64.json");

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Distribution {
    schema_version: u32,
    version: String,
    platform: String,
    arch: String,
    directory: String,
    entry: String,
    exec_path: String,
    templates: String,
    system_config: String,
    required_entries: Vec<String>,
}

impl Distribution {
    fn parse() -> Result<Self, ErrorInput> {
        serde_json::from_str(DISTRIBUTION).map_err(|error| {
            runtime_scope()
                .capture(
                    ErrorInput::from(error)
                        .context("Managed Git distribution declaration is invalid"),
                )
                .into()
        })
    }

    fn validate(&self) -> Result<(), ErrorInput> {
        let platform = match (std::env::consts::OS, std::env::consts::ARCH) {
            ("macos", "aarch64") => "darwin-arm64",
            ("windows", "x86_64") => "win32-x64",
            _ => return Err(self.failure("unsupported runtime platform")),
        };
        if self.schema_version != 1
            || self.platform != platform
            || self.arch != std::env::consts::ARCH
            || semver::Version::parse(&self.version).is_err()
            || self.directory.contains(['/', '\\'])
            || self.directory.is_empty()
        {
            return Err(self.failure("distribution identity or platform is unsupported"));
        }
        for value in [
            &self.entry,
            &self.exec_path,
            &self.templates,
            &self.system_config,
        ]
        .into_iter()
        .chain(self.required_entries.iter())
        {
            self.relative_path(value)?;
        }
        if !self
            .required_entries
            .iter()
            .any(|value| value == &self.entry)
        {
            return Err(self.failure("required entries do not include the Git executable"));
        }
        Ok(())
    }

    fn relative_path(&self, value: &str) -> Result<(), ErrorInput> {
        let path = Path::new(value);
        let valid = !value.is_empty()
            && path
                .components()
                .all(|component| matches!(component, Component::Normal(_)));
        if valid {
            Ok(())
        } else {
            Err(self.failure(format!(
                "declared path is not a safe relative path: {value}"
            )))
        }
    }

    fn failure(&self, detail: impl Into<String>) -> ErrorInput {
        runtime_scope()
            .message(format!(
                "Git runtime {} for {} is unusable: {}",
                self.version,
                self.platform,
                detail.into()
            ))
            .into()
    }

    fn io_failure(&self, detail: impl Into<String>, error: std::io::Error) -> ErrorInput {
        runtime_scope()
            .capture(ErrorInput::source(error).context(format!(
                "Git runtime {} for {} is unusable: {}",
                self.version,
                self.platform,
                detail.into()
            )))
            .into()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GitRuntimeDescriptor {
    version: String,
    platform: String,
    root: PathBuf,
    entry: PathBuf,
    exec_path: PathBuf,
    templates: PathBuf,
    system_config: PathBuf,
}

impl GitRuntimeDescriptor {
    pub fn locate(resource_root: &Path) -> Result<Self, ErrorInput> {
        let distribution = Distribution::parse()?;
        distribution.validate()?;
        let declared_root = resource_root.join(&distribution.directory);
        let metadata = fs::symlink_metadata(&declared_root).map_err(|error| {
            distribution.io_failure(
                format!(
                    "delivered directory is missing at {}",
                    declared_root.display()
                ),
                error,
            )
        })?;
        if !metadata.is_dir() || native_filesystem::is_link(&metadata) {
            return Err(distribution.failure(format!(
                "delivered directory is not a directory at {}",
                declared_root.display()
            )));
        }
        let root = fs::canonicalize(&declared_root).map_err(|error| {
            distribution.io_failure(
                format!(
                    "delivered directory could not be resolved at {}",
                    declared_root.display()
                ),
                error,
            )
        })?;
        for relative in &distribution.required_entries {
            verify_entry(&distribution, &root, relative)?;
        }
        let entry = root.join(&distribution.entry);
        verify_executable(&distribution, &entry)?;
        let exec_path = root.join(&distribution.exec_path);
        verify_directory(&distribution, &exec_path, "execution path")?;
        let templates = root.join(&distribution.templates);
        verify_directory(&distribution, &templates, "templates")?;
        let system_config = root.join(&distribution.system_config);
        verify_regular_file(&distribution, &system_config, "system configuration")?;
        Ok(Self {
            version: distribution.version,
            platform: distribution.platform,
            root,
            entry,
            exec_path,
            templates,
            system_config,
        })
    }

    pub fn version(&self) -> &str {
        &self.version
    }

    pub fn platform(&self) -> &str {
        &self.platform
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn entry(&self) -> &Path {
        &self.entry
    }

    pub fn exec_path(&self) -> &Path {
        &self.exec_path
    }

    pub fn templates(&self) -> &Path {
        &self.templates
    }

    pub fn system_config(&self) -> &Path {
        &self.system_config
    }
}

fn verify_entry(
    distribution: &Distribution,
    root: &Path,
    relative: &str,
) -> Result<(), ErrorInput> {
    let path = root.join(relative);
    let metadata = fs::symlink_metadata(&path).map_err(|error| {
        distribution.io_failure(
            format!("required entry {relative} is missing at {}", path.display()),
            error,
        )
    })?;
    if native_filesystem::is_link(&metadata) {
        if distribution.platform == "win32-x64" {
            return Err(distribution.failure(format!("unexpected Git reparse point: {relative}")));
        }
        let target = fs::read_link(&path).map_err(|error| {
            distribution.io_failure(
                format!("required entry {relative} could not be read"),
                error,
            )
        })?;
        if target.is_absolute() {
            return Err(distribution.failure(format!(
                "required entry {relative} links outside the runtime: {}",
                target.display()
            )));
        }
        let resolved = fs::canonicalize(&path).map_err(|error| {
            distribution.io_failure(
                format!(
                    "required entry {relative} has no resolvable target at {}",
                    path.display()
                ),
                error,
            )
        })?;
        if !resolved.starts_with(root) {
            return Err(distribution.failure(format!(
                "required entry {relative} links outside the runtime"
            )));
        }
        let target_metadata = fs::metadata(&resolved).map_err(|error| {
            distribution.io_failure(
                format!("required entry {relative} target is unavailable"),
                error,
            )
        })?;
        if !target_metadata.is_file() {
            return Err(distribution.failure(format!(
                "required entry {relative} does not resolve to a regular file"
            )));
        }
        return Ok(());
    }
    if !metadata.is_file() {
        return Err(
            distribution.failure(format!("required entry {relative} is not a regular file"))
        );
    }
    Ok(())
}

fn verify_executable(distribution: &Distribution, path: &Path) -> Result<(), ErrorInput> {
    let metadata = fs::symlink_metadata(path).map_err(|error| {
        distribution.io_failure(
            format!("executable is missing at {}", path.display()),
            error,
        )
    })?;
    if !metadata.is_file() || native_filesystem::is_link(&metadata) {
        return Err(distribution.failure(format!(
            "executable is not a regular file at {}",
            path.display()
        )));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if metadata.permissions().mode() & 0o111 == 0 {
            return Err(distribution.failure(format!(
                "executable is not executable at {}",
                path.display()
            )));
        }
    }
    Ok(())
}

fn verify_directory(
    distribution: &Distribution,
    path: &Path,
    label: &str,
) -> Result<(), ErrorInput> {
    let metadata = fs::symlink_metadata(path).map_err(|error| {
        distribution.io_failure(format!("{label} is missing at {}", path.display()), error)
    })?;
    if !metadata.is_dir() || native_filesystem::is_link(&metadata) {
        return Err(
            distribution.failure(format!("{label} is not a directory at {}", path.display()))
        );
    }
    Ok(())
}

fn verify_regular_file(
    distribution: &Distribution,
    path: &Path,
    label: &str,
) -> Result<(), ErrorInput> {
    let metadata = fs::symlink_metadata(path).map_err(|error| {
        distribution.io_failure(format!("{label} is missing at {}", path.display()), error)
    })?;
    if !metadata.is_file() || native_filesystem::is_link(&metadata) {
        return Err(distribution.failure(format!(
            "{label} is not a regular file at {}",
            path.display()
        )));
    }
    Ok(())
}

pub(crate) fn startup_failure(entry: &Path, error: ErrorInput) -> ErrorInput {
    runtime_scope()
        .capture(error.context(format!(
            "Delivered Git executable could not start at {}",
            entry.display()
        )))
        .into()
}

fn runtime_scope() -> ErrorScope {
    ErrorScope::named("managedGitRuntime")
}

#[cfg(test)]
mod tests;
