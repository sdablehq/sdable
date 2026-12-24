#![cfg(test)]

use node_runtime_probe::{NodeProbe, discover_node_paths, probe_npm_beside};

#[test]
#[ignore = "requires a selected installation of Node with npm"]
fn installed_node_and_its_own_npm_execute_twice() {
    let node = std::path::PathBuf::from(std::env::var_os("SDABLE_TEST_NODE").unwrap());
    let resolved = node.canonicalize().unwrap();
    assert!(
        discover_node_paths()
            .iter()
            .any(|(p, _)| p.canonicalize().ok().as_ref() == Some(&resolved))
    );
    let run = || {
        let observed = NodeProbe::new(&node)
            .run(|mut command, _| command.output())
            .unwrap();
        let npm = probe_npm_beside(&node, |mut command, _| command.output()).unwrap();
        assert!(node_runtime_probe::parse_node_version(&npm.version).is_some());
        (observed, npm)
    };
    assert_eq!(run(), run());
}

#[test]
#[ignore = "requires a selected installation of Node with npm"]
fn discovery_and_selected_program_survive_fresh_processes() {
    use node_runtime_probe::{node_binary_name, node_command_is_executable};
    use std::{env, fs, path::PathBuf, process::Command};
    if let Some(selected) = env::var_os("SDABLE_SELECTED_FIXTURE") {
        let selected = PathBuf::from(selected);
        let from_path = discover_node_paths();
        let path = PathBuf::from(env::var_os("SDABLE_PATH_FIXTURE").unwrap());
        assert_eq!(from_path.first().unwrap().0, path);
        assert!(node_command_is_executable(&selected));
        assert!(!node_command_is_executable(
            &selected.with_extension("missing")
        ));
        assert!(!node_command_is_executable(std::path::Path::new(
            node_binary_name()
        )));
        let observed = NodeProbe::new(&selected)
            .run(|mut cmd, _| cmd.output())
            .unwrap();
        assert_eq!(observed.command, selected);
        return;
    }
    let root = tempfile::tempdir().unwrap();
    let source = PathBuf::from(env::var_os("SDABLE_TEST_NODE").unwrap())
        .canonicalize()
        .unwrap();
    let programs = ["first 入口", "second 入口"].map(|name| {
        let parent = root.path().join(name);
        fs::create_dir(&parent).unwrap();
        let entry = parent.join(node_binary_name());
        #[cfg(unix)]
        std::os::unix::fs::symlink(&source, &entry).unwrap();
        #[cfg(windows)]
        fs::copy(&source, &entry).unwrap();
        entry
    });
    for (first, selected) in [(0, 1), (1, 0), (1, 1)] {
        let mut cmd = Command::new(env::current_exe().unwrap());
        cmd.args([
            "--exact",
            "discovery_and_selected_program_survive_fresh_processes",
            "--ignored",
        ])
        .env("SDABLE_SELECTED_FIXTURE", &programs[selected])
        .env("SDABLE_PATH_FIXTURE", &programs[first])
        .env(
            if cfg!(windows) { "Path" } else { "PATH" },
            programs[first].parent().unwrap(),
        );
        assert!(cmd.status().unwrap().success());
    }
}
