#![cfg(test)]
use super::*;
use crate::node_runtime::TestCommandExecutor;
use sha2::{Digest, Sha256};
use std::path::PathBuf;
use std::{env, ffi::OsString, fs};

fn executable(path: &Path, body: &str) {
    fs::write(path, body).expect("write fixture");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).expect("executable fixture");
    }
}

fn runtime_manifest(resources: &Path, cli_entry: &str) -> PathBuf {
    runtime_manifest_with_cli(resources, cli_entry, "fixture")
}

fn runtime_manifest_with_cli(resources: &Path, cli_entry: &str, cli_body: &str) -> PathBuf {
    let root = resources.join("openspec");
    fs::create_dir_all(&root).expect("runtime root");
    let package_json =
        r#"{"name":"@fission-ai/openspec","version":"2.1.1","engines":{"node":">=22.20.0"}}"#;
    fs::create_dir_all(root.join("package")).expect("package root");
    fs::write(root.join("package/package.json"), package_json).expect("package identity");
    let cli = resources.join(cli_entry);
    fs::create_dir_all(cli.parent().expect("CLI parent")).expect("CLI directory");
    fs::write(&cli, cli_body).expect("CLI fixture");
    fs::create_dir_all(root.join("node_modules")).expect("Node modules fixture");
    let runtime_tree_digest =
        crate::openspec::digest_runtime_tree(&root.join("package"), &root.join("node_modules"))
            .unwrap();
    fs::write(
        root.join("openspec-bundle.json"),
        serde_json::json!({
            "package": "@fission-ai/openspec",
            "version": "2.1.1",
            "node": ">=22.20.0",
            "workflowProfile": "core",
            "integrity": "sha512-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
            "cliEntry": cli_entry,
            "cliDigest": format!("sha256:{:x}", Sha256::digest(cli_body.as_bytes())),
            "packageDigest": format!("sha256:{:x}", Sha256::digest(package_json.as_bytes())),
            "runtimeTreeDigest": runtime_tree_digest,
        })
        .to_string(),
    )
    .expect("runtime manifest");
    resources.join(cli_entry)
}

fn last_environment(command: &Command, key: &str) -> Option<Option<OsString>> {
    command
        .get_envs()
        .filter(|(candidate, _)| *candidate == OsStr::new(key))
        .last()
        .map(|(_, value)| value.map(OsStr::to_os_string))
}

#[test]
fn isolated_command_owns_runtime_cwd_and_machine_state() {
    let runtime = tempfile::tempdir().expect("runtime root");
    let hostile_root = tempfile::tempdir().expect("hostile global state");
    let worktree = tempfile::tempdir().expect("worktree");
    let node = runtime.path().join("node");
    let cli = runtime.path().join("openspec/package/bin/openspec.js");
    fs::create_dir_all(cli.parent().expect("CLI parent")).expect("CLI directory");
    executable(&node, "fixture");
    fs::write(&cli, "fixture").expect("CLI fixture");
    let hostile_bin = hostile_root.path().join("bin");
    let hostile_config = hostile_root.path().join("config");
    let hostile_data = hostile_root.path().join("data");
    let hostile_appdata = hostile_root.path().join("appdata");
    let hostile_localappdata = hostile_root.path().join("localappdata");
    let hostile_home = hostile_root.path().join("home");
    for directory in [
        &hostile_bin,
        &hostile_config,
        &hostile_data,
        &hostile_appdata,
        &hostile_localappdata,
        &hostile_home,
    ] {
        fs::create_dir_all(directory).expect("hostile directory");
    }
    fs::write(hostile_bin.join("openspec"), "hostile executable").expect("hostile OpenSpec");
    fs::create_dir_all(hostile_config.join("openspec")).expect("hostile config directory");
    fs::write(hostile_config.join("openspec/config.json"), "{not-json")
        .expect("malformed hostile config");
    let gateway = OpenSpecGateway::from_paths(&node, &cli).expect("explicit gateway");
    let isolated = IsolatedEnvironment::create().expect("isolated environment");
    let hostile = [
        ("PATH", hostile_bin.to_string_lossy().into_owned()),
        (
            "XDG_CONFIG_HOME",
            hostile_config.to_string_lossy().into_owned(),
        ),
        ("XDG_DATA_HOME", hostile_data.to_string_lossy().into_owned()),
        ("APPDATA", hostile_appdata.to_string_lossy().into_owned()),
        (
            "LOCALAPPDATA",
            hostile_localappdata.to_string_lossy().into_owned(),
        ),
        ("HOME", hostile_home.to_string_lossy().into_owned()),
        ("OPENSPEC_PROFILE", "custom".into()),
        ("OPENSPEC_TELEMETRY", "1".into()),
        ("NODE_OPTIONS", "--require /hostile/node-hook.js".into()),
        ("NODE_PATH", "/hostile/node-modules".into()),
        ("NPM_CONFIG_USERCONFIG", "/hostile/npmrc".into()),
        ("GIT_CONFIG_GLOBAL", "/hostile/gitconfig".into()),
    ]
    .into_iter()
    .map(|(key, value)| (OsString::from(key), OsString::from(value)))
    .collect();

    let command = gateway
        .command(
            worktree.path(),
            &OpenSpecCommand::Validate {
                change: "sample-change",
                strict: true,
            },
            &isolated,
            hostile,
        )
        .expect("isolated command");

    assert_eq!(command.get_program(), node.as_os_str());
    assert_eq!(
        command.get_args().next(),
        Some(cli.as_os_str()),
        "the explicit CLI remains the first Node argument"
    );
    assert_eq!(command.get_current_dir(), Some(worktree.path()));
    let path = last_environment(&command, "PATH")
        .flatten()
        .expect("isolated PATH");
    assert_eq!(
        env::split_paths(&path).next(),
        Some(node.parent().expect("Node parent").to_path_buf())
    );
    assert!(
        !path
            .to_string_lossy()
            .contains(hostile_bin.to_string_lossy().as_ref())
    );
    assert_eq!(
        last_environment(&command, "XDG_CONFIG_HOME").flatten(),
        Some(isolated.config.clone().into_os_string())
    );
    assert_eq!(
        last_environment(&command, "XDG_DATA_HOME").flatten(),
        Some(isolated.data.clone().into_os_string())
    );
    assert_eq!(
        last_environment(&command, "APPDATA").flatten(),
        Some(isolated.config.clone().into_os_string())
    );
    assert_eq!(
        last_environment(&command, "LOCALAPPDATA").flatten(),
        Some(isolated.data.clone().into_os_string())
    );
    assert_eq!(
        last_environment(&command, "HOME").flatten(),
        Some(isolated.home.clone().into_os_string())
    );
    assert_eq!(
        last_environment(&command, "OPENSPEC_TELEMETRY").flatten(),
        Some(OsString::from("0"))
    );
    for key in [
        "OPENSPEC_PROFILE",
        "NODE_OPTIONS",
        "NODE_PATH",
        "NPM_CONFIG_USERCONFIG",
        "GIT_CONFIG_GLOBAL",
    ] {
        assert_eq!(
            last_environment(&command, key),
            Some(None),
            "{key} must be removed rather than inherited"
        );
    }
}

#[test]
fn workflow_materialization_uses_the_core_profile() {
    let runtime = tempfile::tempdir().expect("runtime");
    let cli = runtime.path().join("openspec.js");
    fs::write(&cli, "fixture").expect("CLI");
    let node = std::env::current_exe().expect("node-shaped executable");
    let gateway = OpenSpecGateway::from_paths(&node, &cli).expect("gateway");
    let isolated = IsolatedEnvironment::create().expect("isolated environment");
    let command = gateway
        .command(
            runtime.path(),
            &OpenSpecCommand::Init { language: None },
            &isolated,
            Vec::new(),
        )
        .expect("init command");
    let arguments = command
        .get_args()
        .map(|argument| argument.to_string_lossy().into_owned())
        .collect::<Vec<_>>();
    assert!(
        arguments
            .windows(2)
            .any(|window| window[0] == "--profile" && window[1] == "core")
    );
}

#[test]
fn unavailable_or_non_absolute_runtime_fails_closed() {
    let resources = tempfile::tempdir().expect("resources");
    let missing_manifest =
        OpenSpecGateway::for_resource(resources.path(), Some(Path::new("/managed/node")))
            .expect_err("missing runtime manifest must be rejected");
    assert!(matches!(
        missing_manifest.root_failure(),
        OpenSpecRuntimeError::Manifest(_)
    ));
    let cli = runtime_manifest(resources.path(), "openspec/package/bin/openspec.js");
    fs::create_dir_all(cli.parent().expect("CLI parent")).expect("CLI directory");
    fs::write(&cli, "fixture").expect("CLI fixture");
    let relative = OpenSpecGateway::for_resource(resources.path(), Some(Path::new("node")))
        .expect_err("relative Node must be rejected");
    assert!(matches!(
        relative.root_failure(),
        OpenSpecRuntimeError::NodeUnavailable(_)
    ));

    fs::remove_file(&cli).expect("remove CLI");
    let node = std::env::current_exe().expect("current executable");
    let missing = OpenSpecGateway::for_resource(resources.path(), Some(&node))
        .expect_err("missing CLI must be rejected");
    assert!(matches!(
        missing,
        OpenSpecRuntimeError::CliUnavailable(path)
            if path == cli
    ));
}

#[cfg(unix)]
#[test]
fn gateway_returns_raw_status_and_streams() {
    let runtime = tempfile::tempdir().expect("runtime root");
    let worktree = tempfile::tempdir().expect("worktree");
    let node = runtime.path().join("node");
    let cli = runtime.path().join("openspec/package/bin/openspec.js");
    fs::create_dir_all(cli.parent().expect("CLI parent")).expect("CLI directory");
    executable(
        &node,
        r#"#!/bin/sh
if [ "$2" = "show" ]; then
    printf '{"status":[{"code":"invalid_proposal","message":"Change must have a Why section"}]}'
else
    printf 'raw:%s' "$1"
fi
printf 'failure' >&2
exit 7
"#,
    );
    fs::write(&cli, "fixture").expect("CLI fixture");

    let gateway = OpenSpecGateway::from_paths(&node, &cli).expect("explicit gateway");
    let output = gateway
        .execute_non_json(
            &TestCommandExecutor,
            worktree.path(),
            OpenSpecCommand::Archive {
                change: "sample-change",
            },
            Duration::from_secs(2),
            Box::new(()),
        )
        .expect("raw command output");

    assert_eq!(output.status.code(), Some(7));
    assert_eq!(
        String::from_utf8(output.stdout).expect("UTF-8 stdout"),
        format!("raw:{}", cli.display())
    );
    assert_eq!(
        String::from_utf8(output.stderr).expect("UTF-8 stderr"),
        "failure"
    );

    let error = gateway
        .execute_json(
            &TestCommandExecutor,
            worktree.path(),
            OpenSpecCommand::ShowDeltas {
                change: "sample-change",
            },
            Duration::from_secs(2),
            Box::new(()),
        )
        .unwrap_err();
    let OpenSpecRuntimeError::CommandFailed { detail, issues } = error else {
        panic!("expected the CLI failure");
    };
    assert!(detail.contains("7") && detail.contains("failure"));
    assert_eq!(issues[0]["message"], "Change must have a Why section");
}

#[cfg(unix)]
#[test]
fn strict_validation_keeps_the_existing_json_contract() {
    let resources = tempfile::tempdir().expect("resources");
    let worktree = tempfile::tempdir().expect("worktree");
    let cli = runtime_manifest_with_cli(
        resources.path(),
        "openspec/package/custom/bin/openspec.js",
        &format!(
            "#!/bin/sh\nprintf '%s\\n' '{{\"items\":[{{\"id\":\"sample-change\",\"type\":\"change\",\"valid\":true,\"issues\":[]}}],\"root\":{{\"path\":\"{}\"}},\"version\":\"1.0\"}}'\nexit 0\n",
            worktree.path().display()
        ),
    );
    let node = resources.path().join("node");
    executable(&node, "#!/bin/sh\nexec /bin/sh \"$@\"\n");
    fs::create_dir_all(cli.parent().expect("CLI parent")).expect("CLI directory");
    let gateway = OpenSpecGateway::for_resource(resources.path(), Some(&node)).expect("gateway");
    let result = super::super::change_operations::validate_change_gateway_mode(
        &TestCommandExecutor,
        worktree.path(),
        &gateway,
        "sample-change",
        true,
    )
    .expect("validation result");

    assert!(result.valid);
    assert_eq!(result.name, "sample-change");
    assert!(result.issues.is_empty());
    assert_eq!(result.cli_version.as_deref(), Some("2.1.1"));
}
