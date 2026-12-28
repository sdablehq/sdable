#![cfg(test)]
use super::*;
use crate::node_runtime::{
    NodeNpmRuntime, NodeRuntimeConfiguration, NodeRuntimeStatus, node_execution_basis,
    parse_node_version, probe_node_command, resolve_node_runtime_checked, resolve_nvm_default,
    select_automatic_candidate,
};
use std::process::Command;

fn runtime_status(version: &str, supported: bool, source: &str) -> NodeRuntimeStatus {
    NodeRuntimeStatus {
        available: true,
        supported,
        command: Some(format!("/{source}/node")),
        version: Some(version.to_string()),
        minimum_version: String::new(),
        source: Some(source.to_string()),
        npm: Some(NodeNpmRuntime {
            command: format!("/{source}/npm"),
            version: "11.5.0".to_string(),
        }),
    }
}

#[test]
fn automatic_runtime_prefers_the_newest_observed_candidate() {
    let candidates = vec![
        runtime_status("v16.13.1", false, "environment"),
        runtime_status("v24.15.0", true, "nvm"),
        runtime_status("v26.0.0", true, "homebrew"),
    ];
    let selected = select_automatic_candidate(&candidates).expect("runtime");
    assert_eq!(selected.source.as_deref(), Some("homebrew"));
}

#[test]
fn automatic_runtime_keeps_an_unsupported_candidate_observable() {
    let candidates = vec![runtime_status("v16.13.1", false, "environment")];
    let selected = select_automatic_candidate(&candidates).expect("runtime");
    assert!(!selected.supported);
    assert_eq!(selected.version.as_deref(), Some("v16.13.1"));
}

#[test]
fn invalid_explicit_runtime_never_falls_back_to_discovered_candidates() {
    let folder = tempfile::tempdir().expect("temp folder");
    let selected = folder.path().join("missing-node");
    let mut configuration = NodeRuntimeConfiguration::default();
    configuration.select(Some(selected.clone()));
    assert!(resolve_node_runtime_checked(&TestCommandExecutor, &configuration).is_err());
    assert_eq!(
        configuration.execution_status().unwrap().command.as_deref(),
        selected.to_str()
    );
    assert_eq!(configuration.selected_command(), Some(selected.as_path()));
}

#[test]
fn runtime_selection_persists_selected_and_added_commands() {
    let folder = tempfile::tempdir().expect("temp folder");
    let path = folder.path().join("node-runtime.sqlite3");
    let first = PathBuf::from("/custom/node-a");
    let second = PathBuf::from("/custom/node-b");
    let mut configuration = NodeRuntimeConfiguration::default();
    configuration.add_and_select(first.clone());
    configuration.add_and_select(second.clone());
    let reloaded = persist_and_reopen(&path, configuration);
    assert_eq!(reloaded.selected_command(), Some(second.as_path()));
    assert_eq!(reloaded.user_added_commands, vec![first, second]);
}

#[cfg(unix)]
#[test]
fn restarted_runtime_projects_saved_node_outside_discovery_paths() {
    use std::os::unix::fs::PermissionsExt;
    let folder = tempfile::tempdir().unwrap();
    let node = folder.path().join("custom-node");
    fs::write(&node, "#!/bin/sh\necho v22.20.0\n").unwrap();
    fs::set_permissions(&node, fs::Permissions::from_mode(0o755)).unwrap();
    let path = folder.path().join("node-runtime.sqlite3");
    let mut configuration = NodeRuntimeConfiguration::default();
    configuration.select(Some(node.clone()));
    let resolution = resolve_node_runtime_checked(&TestCommandExecutor, &configuration).unwrap();
    configuration.record_discovered(&resolution.node);
    let loaded = persist_and_reopen(&path, configuration);
    fs::remove_file(&node).unwrap();
    let status = loaded.execution_status().unwrap();
    assert!(!status.available);
    assert!(!status.supported);
    assert_eq!(status.command.as_deref(), node.to_str());
}

#[cfg(unix)]
#[test]
fn execution_basis_puts_the_selected_node_first_for_child_processes() {
    use std::os::unix::fs::PermissionsExt;

    let folder = tempfile::tempdir().expect("temp folder");
    let node = folder.path().join("node");
    fs::write(
            &node,
            "#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then echo v22.20.0; else echo selected-node; fi\n",
        )
        .expect("fake node");
    let mut permissions = fs::metadata(&node).expect("metadata").permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&node, permissions).expect("permissions");
    let status =
        probe_node_command(&TestCommandExecutor, &node, "selected").expect("runtime status");
    let basis = node_execution_basis(&status).expect("execution basis");
    let mut command = Command::new("node");
    command.arg("--selected");
    basis
        .configure_command(&mut command)
        .expect("configure path");

    let output = command.output().expect("run selected node");

    assert!(output.status.success());
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        "selected-node"
    );
    assert!(basis.digest.starts_with("sha256:"));
}

#[test]
fn nvm_default_alias_resolves_the_highest_installed_node() {
    let folder = tempfile::tempdir().expect("temp folder");
    for version in ["v20.19.0", "v24.15.0"] {
        let binary = folder
            .path()
            .join("versions/node")
            .join(version)
            .join("bin/node");
        fs::create_dir_all(binary.parent().expect("bin parent")).expect("version folder");
        fs::write(binary, "").expect("node marker");
    }
    fs::create_dir_all(folder.path().join("alias")).expect("alias folder");
    fs::write(folder.path().join("alias/default"), "node\n").expect("default alias");
    assert!(
        resolve_nvm_default(folder.path())
            .expect("default")
            .ends_with("v24.15.0/bin/node")
    );
}

// nvm-sh stores its wildcard alias as a literal "*" file, unlike nvm-windows.
#[cfg(unix)]
#[test]
fn nvm_lts_default_follows_the_manager_alias_chain() {
    let folder = tempfile::tempdir().expect("temp folder");
    for version in ["v24.15.0", "v26.0.0"] {
        let binary = folder
            .path()
            .join("versions/node")
            .join(version)
            .join("bin/node");
        fs::create_dir_all(binary.parent().expect("bin parent")).expect("version folder");
        fs::write(binary, "").expect("node marker");
    }
    fs::create_dir_all(folder.path().join("alias/lts")).expect("alias folder");
    fs::write(folder.path().join("alias/default"), "lts/*\n").expect("default alias");
    fs::write(folder.path().join("alias/lts/*"), "lts/krypton\n").expect("current lts alias");
    fs::write(folder.path().join("alias/lts/krypton"), "v24.15.0\n").expect("named lts alias");
    assert!(
        resolve_nvm_default(folder.path())
            .expect("default")
            .ends_with("v24.15.0/bin/node")
    );
}

#[test]
fn node_version_parser_accepts_v_prefix_and_rejects_malformed_values() {
    assert_eq!(parse_node_version("v20.19.0"), Some((20, 19, 0)));
    assert_eq!(parse_node_version("22.1.4\n"), Some((22, 1, 4)));
    assert_eq!(parse_node_version("node"), None);
    assert_eq!(parse_node_version("20.19"), None);
}

#[test]
fn selected_node_preserves_explicit_service_path() {
    let mut command = std::process::Command::new("/bin/sh");
    command.env(
        "PATH",
        std::env::join_paths(["/project/tools", "/usr/bin"]).unwrap(),
    );
    crate::node_runtime::configure_node_runtime_path(
        &mut command,
        std::path::Path::new("/selected/node/bin/node"),
    )
    .unwrap();
    let path = command
        .get_envs()
        .find(|(key, _)| *key == "PATH")
        .unwrap()
        .1
        .unwrap();
    assert_eq!(
        path,
        std::env::join_paths(["/selected/node/bin", "/project/tools", "/usr/bin"]).unwrap()
    );
}

fn persist_and_reopen(
    path: &Path,
    configuration: NodeRuntimeConfiguration,
) -> NodeRuntimeConfiguration {
    let identity = crate::configuration_storage::node_runtime_identity();
    let db = rusqlite::Connection::open(path).unwrap();
    crate::configuration_storage::initialize_schema(&db).unwrap();
    crate::configuration_storage::insert_initial(
        &db,
        &identity,
        &serde_json::to_value(configuration).unwrap(),
    )
    .unwrap();
    drop(db);
    crate::configuration_storage::SqliteConfiguration::open(path, identity, |_| Ok(()))
        .unwrap()
        .verified_snapshot()
        .unwrap()
        .value
}
