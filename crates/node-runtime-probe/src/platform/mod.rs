use std::{env, fs, path::PathBuf};

pub fn node_binary_name() -> &'static str {
    if cfg!(windows) { "node.exe" } else { "node" }
}

pub(super) const NPM_BINARY: &str = if cfg!(windows) { "npm.cmd" } else { "npm" };

pub(super) fn add_system_candidates(paths: &mut Vec<(PathBuf, &'static str)>) {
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
    if let Some(program_files) = std::env::var_os("ProgramFiles").map(PathBuf::from) {
        paths.push((program_files.join("nodejs/node.exe"), "system"));
    }
}

pub(super) fn has_execute_permission(metadata: &fs::Metadata) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        metadata.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        let _ = metadata;
        true
    }
}

pub fn system_search_directories() -> &'static [&'static str] {
    if cfg!(unix) {
        &["/usr/bin", "/bin"]
    } else {
        &[]
    }
}

#[cfg(unix)]
pub(super) fn add_user_candidates(paths: &mut Vec<(PathBuf, &'static str)>) {
    if let Some(home) = env::var_os("HOME").map(PathBuf::from) {
        paths.push((home.join(".volta/bin/node"), "volta"));
        paths.push((home.join(".local/share/mise/shims/node"), "mise"));
        paths.push((home.join(".asdf/shims/node"), "asdf"));
        paths.push((
            home.join(".local/share/fnm/aliases/default/bin/node"),
            "fnm",
        ));
        paths.push((home.join(".fnm/aliases/default/bin/node"), "fnm"));
        if let Some(default) = super::discovery::resolve_nvm_default(&home.join(".nvm")) {
            paths.push((default, "nvm"));
        }
    }
}

#[cfg(windows)]
pub(super) fn add_user_candidates(paths: &mut Vec<(PathBuf, &'static str)>) {
    for (variable, relative, provider) in [
        ("NVM_SYMLINK", "node.exe", "nvm"),
        ("VOLTA_HOME", "bin/node.exe", "volta"),
        ("LOCALAPPDATA", "Volta/bin/node.exe", "volta"),
        ("FNM_MULTISHELL_PATH", "node.exe", "fnm"),
        ("FNM_DIR", "aliases/default/node.exe", "fnm"),
        ("USERPROFILE", ".fnm/aliases/default/node.exe", "fnm"),
        ("USERPROFILE", "scoop/shims/node.exe", "scoop"),
    ] {
        if let Some(base) = env::var_os(variable)
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
        {
            paths.push((base.join(relative), provider));
        }
    }
}

pub(super) fn npm_probe(node: &std::path::Path) -> Option<(PathBuf, std::process::Command)> {
    let directory = node.parent()?;
    let entry = directory.join(NPM_BINARY);
    if !entry.is_file() {
        return None;
    }
    #[cfg(windows)]
    {
        let cli = directory.join("node_modules/npm/bin/npm-cli.js");
        if !cli.is_file() {
            return None;
        }
        let mut command = std::process::Command::new(node);
        command.arg(&cli);
        Some((cli, command))
    }
    #[cfg(unix)]
    {
        let command = std::process::Command::new(&entry);
        Some((entry, command))
    }
}

pub(super) fn search_key(key: &std::ffi::OsStr) -> bool {
    if cfg!(windows) {
        key.eq_ignore_ascii_case(std::ffi::OsStr::new("PATH"))
    } else {
        key == "PATH"
    }
}

pub(super) fn executable_name(path: &std::path::Path) -> bool {
    !cfg!(windows)
        || path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case(std::ffi::OsStr::new("exe")))
}
