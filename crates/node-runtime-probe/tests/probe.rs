#![cfg(test)]
#![cfg(unix)]

use node_runtime_probe::{
    NodeProbe, ProbeError, configure_node_runtime_path, node_command_is_executable,
    parse_stable_node_version, probe_npm_beside, resolve_nvm_default, unique_candidates,
};
use std::{
    fs, io,
    os::unix::fs::{PermissionsExt, symlink},
    path::Path,
    process::{Command, Output},
    time::Duration,
};

fn executable(path: &Path, body: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, format!("#!/bin/sh\n{body}\n")).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

fn run(mut command: Command, timeout: Duration) -> io::Result<Output> {
    assert_eq!(timeout, Duration::from_secs(2));
    assert_eq!(command.get_args().collect::<Vec<_>>(), ["--version"]);
    command.output()
}

#[test]
fn absent_non_executable_invalid_and_timed_out_probes_are_distinct() {
    let dir = tempfile::tempdir().unwrap();
    let node = dir.path().join("node");
    assert!(matches!(NodeProbe::new(&node).run(run),
        Err(ProbeError::Execution(error)) if error.kind() == io::ErrorKind::NotFound));
    fs::write(&node, "v20.0.1").unwrap();
    assert!(!node_command_is_executable(&node));
    executable(&node, "echo v20.0.1.2");
    assert!(node_command_is_executable(&node));
    assert!(matches!(
        NodeProbe::new(&node).run(run),
        Err(ProbeError::InvalidVersion)
    ));
    executable(&node, "exit 19");
    assert!(matches!(
        NodeProbe::new(&node).run(run),
        Err(ProbeError::Exit)
    ));
    executable(&node, "exec /bin/sleep 5");
    let result = NodeProbe::new(&node).run(|mut command, timeout| {
        assert_eq!(timeout, Duration::from_secs(2));
        let mut child = command.spawn()?;
        std::thread::sleep(timeout);
        let status = child.try_wait()?;
        if status.is_none() {
            child.kill()?;
            child.wait()?;
            return Err(io::Error::from(io::ErrorKind::TimedOut));
        }
        child.wait_with_output()
    });
    assert!(
        matches!(result, Err(ProbeError::Execution(error)) if error.kind() == io::ErrorKind::TimedOut)
    );
}

#[test]
fn candidates_keep_the_first_alias_and_nvm_resolves_the_selected_line() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let first = root.join("versions/node/v20.1.0/bin/node");
    let last = root.join("versions/node/v22.5.0/bin/node");
    let alias = root.join("alias-node");
    executable(&first, "echo v20.1.0");
    executable(&last, "echo v22.5.0");
    symlink(&first, &alias).unwrap();
    assert_eq!(resolve_nvm_default(root), Some(last.clone()));
    fs::create_dir(root.join("alias")).unwrap();
    fs::write(root.join("alias/default"), "20").unwrap();
    assert_eq!(resolve_nvm_default(root), Some(first.clone()));
    let paths = unique_candidates([
        (alias.clone(), "path"),
        (first, "nvm"),
        (last.clone(), "custom"),
    ]);
    assert_eq!(paths, [(alias, "path"), (last, "custom")]);
    let versions = paths
        .iter()
        .map(|(path, _)| NodeProbe::new(path).run(run).unwrap().version)
        .collect::<Vec<_>>();
    assert_eq!(versions, ["v20.1.0", "v22.5.0"]);
    assert_eq!(parse_stable_node_version("v22.5.0-rc.1"), None);
}

#[test]
fn npm_uses_adjacent_node_and_preserves_the_callers_search_path() {
    let dir = tempfile::tempdir().unwrap();
    let node = dir.path().join("node");
    executable(&node, "echo v24.1.0");
    assert!(probe_npm_beside(&node, run).is_none());
    executable(
        &dir.path().join("npm"),
        "test \"$1\" = --version && test \"$(node --version)\" = v24.1.0 && echo 11.1.0",
    );
    let npm = probe_npm_beside(&node, |mut command, timeout| {
        assert_eq!(timeout, Duration::from_secs(5));
        command.output()
    })
    .unwrap();
    assert_eq!(npm.version, "11.1.0");
    let mut child = Command::new("node");
    child.env("PATH", "/custom/bin:/bin");
    configure_node_runtime_path(&mut child, &node).unwrap();
    let path = child
        .get_envs()
        .find(|(key, _)| *key == "PATH")
        .unwrap()
        .1
        .unwrap();
    assert_eq!(
        std::env::split_paths(path).collect::<Vec<_>>(),
        [dir.path(), Path::new("/custom/bin"), Path::new("/bin")]
    );
}
