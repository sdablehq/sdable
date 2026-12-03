#![cfg(test)]
use super::*;
use sha2::{Digest, Sha256};

fn digest(bytes: &[u8]) -> String {
    format!("sha256:{:x}", Sha256::digest(bytes))
}

#[test]
fn openspec_injection_is_reusable_and_preserves_project_specs() {
    let resources = tempfile::tempdir().unwrap();
    let source = resources.path().join("openspec");
    fs::create_dir_all(source.join("package/bin")).unwrap();
    fs::create_dir_all(source.join("node_modules")).unwrap();
    let package_json =
        r#"{"name":"@fission-ai/openspec","version":"2.1.1","engines":{"node":">=22.20.0"}}"#;
    fs::write(source.join("package/bin/openspec.js"), "cli").unwrap();
    fs::write(source.join("package/package.json"), package_json).unwrap();
    let runtime_tree_digest = sdable_core::openspec::digest_runtime_tree(
        &source.join("package"),
        &source.join("node_modules"),
    )
    .unwrap();
    fs::write(
        source.join("openspec-bundle.json"),
        format!(
            r#"{{"package":"@fission-ai/openspec","version":"2.1.1","node":">=22.20.0","workflowProfile":"core","integrity":"sha512-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA","cliEntry":"openspec/package/bin/openspec.js","cliDigest":"{}","packageDigest":"{}","runtimeTreeDigest":"{}"}}"#,
            digest(b"cli"),
            digest(package_json.as_bytes()),
            runtime_tree_digest
        ),
    )
    .unwrap();
    let workspace = tempfile::tempdir().unwrap();
    fs::create_dir(workspace.path().join("openspec")).unwrap();
    fs::write(
        workspace.path().join("openspec/spec.md"),
        "project authority",
    )
    .unwrap();
    let cli = prepare_openspec(resources.path(), workspace.path()).unwrap();
    assert_eq!(fs::read_to_string(&cli).unwrap(), "cli");
    assert!(
        !workspace
            .path()
            .join(".runtime/sdable-tools/openspec/node_modules/@fission-ai/openspec")
            .exists()
    );
    assert_eq!(
        prepare_openspec(resources.path(), workspace.path()).unwrap(),
        cli
    );
    assert_eq!(
        fs::read_to_string(workspace.path().join("openspec/spec.md")).unwrap(),
        "project authority"
    );
    let project_bundle = workspace.path().join(".runtime/openspec");
    fs::create_dir_all(&project_bundle).unwrap();
    fs::write(project_bundle.join("package.json"), "project build output").unwrap();
    assert_eq!(
        prepare_openspec(resources.path(), workspace.path()).unwrap(),
        cli
    );
    assert_eq!(
        fs::read_to_string(project_bundle.join("package.json")).unwrap(),
        "project build output"
    );
    fs::write(&cli, "damaged").unwrap();
    assert_eq!(prepare(resources.path(), workspace.path()).unwrap(), cli);
    assert_eq!(fs::read_to_string(&cli).unwrap(), "cli");
    assert!(!workspace.path().join(".runtime/tilt").exists());
    let unowned = tempfile::tempdir().unwrap();
    fs::create_dir_all(unowned.path().join(".runtime/sdable-tools/openspec")).unwrap();
    fs::write(
        unowned.path().join(".runtime/sdable-tools/openspec/keep"),
        "keep",
    )
    .unwrap();
    assert!(prepare_openspec(resources.path(), unowned.path()).is_err());
    assert_eq!(
        fs::read_to_string(unowned.path().join(".runtime/sdable-tools/openspec/keep")).unwrap(),
        "keep"
    );
}

#[test]
#[ignore = "requires installed OpenSpec bundle via SDABLE_TOOL_TEST_RESOURCES and Node"]
fn installed_openspec_runs_in_clean_workspace_without_project_setup() {
    let resources = PathBuf::from(std::env::var_os("SDABLE_TOOL_TEST_RESOURCES").unwrap());
    let workspace = tempfile::tempdir().unwrap();
    let cli = prepare_openspec(&resources, workspace.path()).unwrap();
    let output = std::process::Command::new("node")
        .arg(cli)
        .arg("--version")
        .current_dir(workspace.path())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let manifest: serde_json::Value =
        serde_json::from_slice(&fs::read(resources.join("openspec/openspec-bundle.json")).unwrap())
            .unwrap();
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        manifest["version"].as_str().unwrap()
    );
    assert!(
        std::process::Command::new("git")
            .args(["init", "-q"])
            .current_dir(workspace.path())
            .status()
            .unwrap()
            .success()
    );
    let status = std::process::Command::new("git")
        .args(["status", "--porcelain"])
        .current_dir(workspace.path())
        .output()
        .unwrap();
    assert!(status.status.success());
    assert!(
        status.stdout.is_empty(),
        "generated tools must not pollute project material"
    );
}
