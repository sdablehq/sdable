use std::{fs, path::PathBuf};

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
