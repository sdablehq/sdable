use crate::parse_node_version;
use std::{
    collections::BTreeSet,
    env, fs,
    path::{Path, PathBuf},
};

pub fn discover_node_paths() -> Vec<(PathBuf, &'static str)> {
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

    unique_candidates(paths.into_iter().filter(|(path, _)| path.is_file()))
}

pub fn unique_candidates<'a>(
    paths: impl IntoIterator<Item = (PathBuf, &'a str)>,
) -> Vec<(PathBuf, &'a str)> {
    let mut seen = BTreeSet::new();
    paths
        .into_iter()
        .filter(|(path, _)| seen.insert(path.canonicalize().unwrap_or_else(|_| path.clone())))
        .collect()
}

pub fn node_binary_name() -> &'static str {
    if cfg!(windows) { "node.exe" } else { "node" }
}

pub fn resolve_nvm_default(nvm_root: &Path) -> Option<PathBuf> {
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
