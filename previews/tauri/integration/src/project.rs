use ignore::WalkBuilder;
use sdable_core::preview_integration::{
    PREVIEW_INTEGRATION_PROTOCOL_VERSION, PreviewIntegrationRequest,
};
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct ProjectOptions {
    pub application_path: Option<PathBuf>,
    pub frontend_path: Option<PathBuf>,
    pub configuration_depth: usize,
}

impl Default for ProjectOptions {
    fn default() -> Self {
        Self {
            application_path: None,
            frontend_path: None,
            configuration_depth: 3,
        }
    }
}

impl ProjectOptions {
    pub fn from_environment() -> Result<Self, String> {
        let path = |name: &str| match std::env::var_os(name) {
            Some(value) if value.is_empty() => Err(format!("{name} must not be empty")),
            value => Ok(value.map(PathBuf::from)),
        };
        let configuration_depth = match std::env::var("TAURI_CLI_CONFIG_DEPTH") {
            Ok(value) => value
                .parse::<usize>()
                .ok()
                .filter(|value| *value > 0)
                .ok_or("TAURI_CLI_CONFIG_DEPTH must be a positive integer")?,
            Err(std::env::VarError::NotPresent) => 3,
            Err(error) => return Err(error.to_string()),
        };
        Ok(Self {
            application_path: path("TAURI_APP_PATH")?,
            frontend_path: path("TAURI_FRONTEND_PATH")?,
            configuration_depth,
        })
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TauriProject {
    pub project_root: PathBuf,
    pub application_directory: PathBuf,
    pub frontend_directory: PathBuf,
}

fn managed_path(scope: &Path, path: &Path) -> Result<PathBuf, String> {
    let resolved = path
        .canonicalize()
        .map_err(|error| format!("could not resolve {}: {error}", path.display()))?;
    if !resolved.starts_with(scope) {
        return Err(format!(
            "{} resolves outside the selected Service directory",
            path.display()
        ));
    }
    Ok(resolved)
}

fn application_directory(scope: &Path, options: &ProjectOptions) -> Result<PathBuf, String> {
    if let Some(path) = &options.application_path {
        let directory = managed_path(scope, &scope.join(path))?;
        managed_path(scope, &directory.join("tauri.conf.json"))?;
        return Ok(directory);
    }
    let mut walker = WalkBuilder::new(scope);
    walker
        .max_depth(Some(options.configuration_depth))
        .git_global(false)
        .parents(false)
        .require_git(false)
        .ignore(false)
        .add_custom_ignore_filename(".taurignore")
        .filter_entry(|entry| {
            entry.depth() == 0
                || !matches!(entry.file_name().to_str(), Some("node_modules" | "target"))
        });
    let mut candidates = std::collections::BTreeSet::new();
    for entry in walker.build() {
        let entry = entry.map_err(|error| format!("Tauri directory discovery failed: {error}"))?;
        if !entry.file_type().is_some_and(|kind| kind.is_dir()) {
            continue;
        }
        let config = entry.path().join("tauri.conf.json");
        if config
            .try_exists()
            .map_err(|error| format!("could not inspect {}: {error}", config.display()))?
        {
            managed_path(scope, &config)?;
            candidates.insert(managed_path(scope, entry.path())?);
        }
    }
    match candidates.len() {
        1 => Ok(candidates.into_iter().next().unwrap()),
        0 => Err(format!(
            "No tauri.conf.json found within {} (directory depth {}); set TAURI_APP_PATH for the selected application",
            scope.display(),
            options.configuration_depth
        )),
        _ => Err(format!(
            "Multiple Tauri applications found: {}; set TAURI_APP_PATH for the selected application",
            candidates
                .iter()
                .map(|path| path.display().to_string())
                .collect::<Vec<_>>()
                .join(", ")
        )),
    }
}

pub fn resolve(
    request: &PreviewIntegrationRequest,
    options: &ProjectOptions,
) -> Result<TauriProject, String> {
    if request.protocol_version != PREVIEW_INTEGRATION_PROTOCOL_VERSION {
        return Err("unsupported integration protocol".into());
    }
    let project_root = request
        .project_root
        .canonicalize()
        .map_err(|error| format!("could not resolve managed project root: {error}"))?;
    let scope = super::managed_service_root(&project_root, &request.working_directory)?;
    let application_directory = application_directory(&scope, options)?;
    let frontend_directory = if let Some(path) = &options.frontend_path {
        managed_path(&scope, &scope.join(path))?
    } else {
        application_directory
            .ancestors()
            .take_while(|path| path.starts_with(&scope))
            .find(|path| path.join("package.json").is_file())
            .map(Path::to_path_buf)
            .ok_or_else(|| {
                format!(
                    "No frontend package.json found for {}; set TAURI_FRONTEND_PATH within the selected Service directory",
                    application_directory.display()
                )
            })?
    };
    managed_path(&scope, &frontend_directory.join("package.json"))?;
    Ok(TauriProject {
        project_root,
        application_directory,
        frontend_directory,
    })
}

#[cfg(test)]
mod tests;
