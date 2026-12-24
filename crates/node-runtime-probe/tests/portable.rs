#![cfg(test)]

use node_runtime_probe::{
    NODE_TIMEOUT, NPM_TIMEOUT, NodeProbe, ProbeError, configure_node_runtime_path,
    node_binary_name, node_command_is_executable, probe_npm_beside, unique_candidates,
};
use std::{
    env, fs,
    path::Path,
    process::{Command, ExitStatus, Output},
};

fn success(version: &str) -> Result<Output, ()> {
    Ok(Output {
        status: ExitStatus::default(),
        stdout: version.as_bytes().to_vec(),
        stderr: Vec::new(),
    })
}

#[test]
fn selected_command_and_probe_outcomes_are_preserved() {
    let root = tempfile::tempdir().unwrap();
    let node = root.path().join("项目 A").join(node_binary_name());
    assert_eq!(
        node_binary_name(),
        format!("node{}", env::consts::EXE_SUFFIX)
    );
    assert!(!node_command_is_executable(&node));
    assert!(!node_command_is_executable(root.path()));
    assert!(node_command_is_executable(&env::current_exe().unwrap()));
    let result = NodeProbe::new(&node)
        .run(|cmd, limit| {
            assert_eq!(cmd.get_program(), node.as_os_str());
            assert_eq!(cmd.get_args().collect::<Vec<_>>(), ["--version"]);
            assert_eq!(limit, NODE_TIMEOUT);
            success("v24.2.0\r\n")
        })
        .unwrap();
    assert_eq!(result.command, node);
    assert_eq!(result.version, "v24.2.0");
    assert!(matches!(
        NodeProbe::new(&node).run(|_, _| success("invalid")),
        Err(ProbeError::InvalidVersion)
    ));
    assert!(matches!(
        NodeProbe::new(&node).run(|_, _| Err("timeout")),
        Err(ProbeError::Execution("timeout"))
    ));
}

#[test]
fn adjacent_npm_keeps_the_selected_directory_first() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("工具 A");
    fs::create_dir(&dir).unwrap();
    let node = dir.join(node_binary_name());
    let npm = dir.join(if cfg!(windows) { "npm.cmd" } else { "npm" });
    assert!(probe_npm_beside(&node, |_, _| success("unexpected")).is_none());
    fs::write(&npm, "").unwrap();
    #[cfg(windows)]
    let npm = {
        assert!(probe_npm_beside(&node, |_, _| success("unexpected")).is_none());
        assert!(!node_command_is_executable(&npm));
        let cli = dir.join("node_modules/npm/bin/npm-cli.js");
        fs::create_dir_all(cli.parent().unwrap()).unwrap();
        fs::write(&cli, "").unwrap();
        cli
    };
    let observed = probe_npm_beside(&node, |cmd, limit| {
        assert_eq!(limit, NPM_TIMEOUT);
        if cfg!(windows) {
            assert_eq!(cmd.get_program(), node.as_os_str());
            assert_eq!(
                cmd.get_args().collect::<Vec<_>>(),
                [npm.as_os_str(), std::ffi::OsStr::new("--version")]
            );
        } else {
            assert_eq!(cmd.get_program(), npm.as_os_str());
            assert_eq!(cmd.get_args().collect::<Vec<_>>(), ["--version"]);
        }
        success("11.1.0\r\n")
    })
    .unwrap();
    assert_eq!(observed.command, npm);
    assert_eq!(observed.version, "11.1.0");
    let mut cmd = Command::new(&node);
    let other = root.path().join("other");
    cmd.env(
        if cfg!(windows) { "Path" } else { "PATH" },
        env::join_paths([&other]).unwrap(),
    );
    configure_node_runtime_path(&mut cmd, &node).unwrap();
    let path = cmd
        .get_envs()
        .find(|(key, _)| key.eq_ignore_ascii_case(std::ffi::OsStr::new("PATH")))
        .unwrap()
        .1
        .unwrap();
    assert_eq!(env::split_paths(path).collect::<Vec<_>>(), [dir, other]);
}

#[test]
fn canonical_duplicates_preserve_first_spelling() {
    let dir = tempfile::tempdir().unwrap();
    let node = dir.path().join(node_binary_name());
    fs::write(&node, "").unwrap();
    let nested = dir.path().join("nested");
    fs::create_dir(&nested).unwrap();
    let alias = nested.join(Path::new("..")).join(node_binary_name());
    let candidates = unique_candidates([(alias.clone(), "first"), (node, "other")]);
    assert_eq!(candidates, [(alias, "first")]);
}

#[test]
fn isolated_search_uses_only_fixed_system_directories() {
    let directories = node_runtime_probe::system_search_directories();
    if cfg!(unix) {
        assert_eq!(directories, ["/usr/bin", "/bin"]);
    } else {
        assert!(directories.is_empty());
    }
}
