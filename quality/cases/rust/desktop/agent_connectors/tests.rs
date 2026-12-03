#![cfg(test)]
use super::*;

pub(super) fn fixture_definition(adapter: &str) -> Option<ConnectorDefinition> {
    let package = npm_directory::managed_package(adapter)?;
    Some(ConnectorDefinition {
        adapter: adapter.into(),
        package: package.into(),
        version: "1.12.0-sdable.1".into(),
        entry: Some(format!("node_modules/{package}/dist/index.js")),
        upstream_version: None,
        verified_against: None,
    })
}
fn shipped(adapter: &str) -> String {
    fixture_definition(adapter).unwrap().version
}

#[test]
fn launching_reports_a_connector_that_needs_installing_again() {
    let root = tempfile::tempdir().unwrap();
    fs::create_dir_all(root.path().join("codex").join("1.6.0")).unwrap();
    let error = entry_path(root.path(), "codex").unwrap_err();
    assert!(
        error.as_error().to_string().contains("install it again"),
        "{error}",
        error = error.as_error()
    );
    assert_eq!(status(root.path(), "codex").state, "repairRequired");

    let absent = tempfile::tempdir().unwrap();
    let error = entry_path(absent.path(), "codex").unwrap_err();
    assert!(
        error.as_error().to_string().contains("is not installed"),
        "{error}",
        error = error.as_error()
    );
    assert_eq!(status(absent.path(), "codex").state, "missing");
}

#[test]
fn only_bridge_based_agents_require_managed_connectors() {
    let root = tempfile::tempdir().unwrap();
    assert_eq!(status(root.path(), "codex").state, "missing");
    assert_eq!(status(root.path(), "claude").state, "missing");
    assert_eq!(status(root.path(), "deepseek").state, "notRequired");
}

#[test]
fn installed_package_manifest_errors_keep_their_native_sources() {
    let root = tempfile::tempdir().unwrap();
    let mut connector = fixture_definition("codex").unwrap();
    connector.entry = None;
    let manifest = root
        .path()
        .join("node_modules")
        .join(&connector.package)
        .join("package.json");

    let missing = resolve_entry(root.path(), &connector).expect_err("manifest is missing");
    assert!(
        missing
            .as_error()
            .to_string()
            .contains("has no package manifest")
    );
    assert!(missing.find_source::<std::io::Error>().is_some());

    fs::create_dir_all(manifest.parent().unwrap()).unwrap();
    fs::write(&manifest, "{ malformed json").unwrap();
    let malformed = resolve_entry(root.path(), &connector).expect_err("manifest is malformed");
    assert!(
        malformed
            .as_error()
            .to_string()
            .contains("manifest is invalid")
    );
    assert!(malformed.find_source::<serde_json::Error>().is_some());
}

#[test]
fn exact_declared_entry_never_falls_back_to_manifest_main() {
    let root = tempfile::tempdir().unwrap();
    let definition = fixture_definition("codex").unwrap();
    let package = root.path().join("node_modules/@agentclientprotocol/codex-acp");
    fs::create_dir_all(&package).unwrap();
    fs::write(
        package.join("package.json"),
        r#"{"name":"@agentclientprotocol/codex-acp","version":"1.12.0-sdable.1","main":"fallback.js"}"#,
    )
    .unwrap();
    fs::write(package.join("fallback.js"), "unconfirmed entry").unwrap();
    assert!(resolve_entry(root.path(), &definition).is_err());
}

#[cfg(unix)]
#[test]
fn malformed_download_manifest_is_cleaned_up_and_can_be_retried() {
    use std::os::unix::fs::PermissionsExt;

    let root = tempfile::tempdir().unwrap();
    let npm = root.path().join("fake-npm");
    fs::write(
        &npm,
        r#"#!/bin/sh
prefix=""
previous=""
for argument in "$@"; do
  if [ "$previous" = "--prefix" ]; then prefix="$argument"; fi
  previous="$argument"
done
mkdir -p "$prefix/node_modules/@agentclientprotocol/codex-acp/dist"
printf '%s' '{ malformed json' > "$prefix/node_modules/@agentclientprotocol/codex-acp/package.json"
"#,
    )
    .unwrap();
    let mut permissions = fs::metadata(&npm).unwrap().permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&npm, permissions).unwrap();

    let error = install(root.path(), "codex", &npm, Path::new("/usr/bin/node"))
        .expect_err("malformed manifest rejects install");
    assert!(error.find_source::<serde_json::Error>().is_some());
    assert_eq!(status(root.path(), "codex").state, "missing");
    assert!(fs::read_dir(root.path()).unwrap().all(|entry| {
        !entry
            .unwrap()
            .file_name()
            .to_string_lossy()
            .ends_with(".staging")
    }));

    fake_npm(&npm, "@agentclientprotocol/codex-acp", &shipped("codex"));
    assert_eq!(
        install(root.path(), "codex", &npm, Path::new("/usr/bin/node"))
            .expect("valid retry installs")
            .state,
        "ready"
    );
}

#[cfg(unix)]
#[test]
fn connector_install_is_pinned_validated_and_atomically_published() {
    use std::os::unix::fs::PermissionsExt;

    let root = tempfile::tempdir().unwrap();
    let npm = root.path().join("fake-npm");
    fs::write(
        &npm,
        r#"#!/bin/sh
prefix=""
previous=""
for argument in "$@"; do
  if [ "$previous" = "--prefix" ]; then prefix="$argument"; fi
  previous="$argument"
done
mkdir -p "$prefix/node_modules/@agentclientprotocol/codex-acp/dist"
cat > "$prefix/node_modules/@agentclientprotocol/codex-acp/package.json" <<'JSON'
{"name":"@agentclientprotocol/codex-acp","version":"__VERSION__"}
JSON
cat > "$prefix/node_modules/@agentclientprotocol/codex-acp/dist/index.js" <<'JS'
console.log("codex-acp fixture entry");
JS
"#
        .replace("__VERSION__", &shipped("codex")),
    )
    .unwrap();
    let mut permissions = fs::metadata(&npm).unwrap().permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&npm, permissions).unwrap();

    let installed = install(root.path(), "codex", &npm, Path::new("/usr/bin/node")).unwrap();
    assert_eq!(installed.state, "ready");
    assert_eq!(
        installed.version.as_deref(),
        Some(shipped("codex").as_str())
    );
    assert!(entry_path(root.path(), "codex").unwrap().unwrap().is_file());
    assert!(fs::read_dir(root.path()).unwrap().all(|entry| {
        !entry
            .unwrap()
            .file_name()
            .to_string_lossy()
            .ends_with(".staging")
    }));
}

#[cfg(unix)]
fn fake_npm(path: &Path, package: &str, version: &str) {
    use std::os::unix::fs::PermissionsExt;

    let script = format!(
        r#"#!/bin/sh
prefix=""
previous=""
for argument in "$@"; do
  if [ "$previous" = "--prefix" ]; then prefix="$argument"; fi
  previous="$argument"
done
mkdir -p "$prefix/node_modules/{package}/dist"
cat > "$prefix/node_modules/{package}/package.json" <<'JSON'
{{"name":"{package}","version":"{version}"}}
JSON
cat > "$prefix/node_modules/{package}/dist/index.js" <<'JS'
console.log("connector fixture entry");
JS
"#
    );
    fs::write(path, script).unwrap();
    let mut permissions = fs::metadata(path).unwrap().permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(path, permissions).unwrap();
}

#[cfg(unix)]
#[test]
fn install_rejects_a_downloaded_package_that_does_not_match_the_manifest() {
    let root = tempfile::tempdir().unwrap();
    let npm = root.path().join("fake-npm");
    fake_npm(&npm, "@agentclientprotocol/codex-acp", "9.9.9");

    let error = install(root.path(), "codex", &npm, Path::new("/usr/bin/node")).unwrap_err();
    assert!(
        error.as_error().to_string().contains("is not"),
        "unexpected diagnostic: {error}",
        error = error.as_error()
    );
    assert_eq!(status(root.path(), "codex").state, "missing");
}

#[cfg(unix)]
#[test]
fn connector_install_exposes_the_configured_node_to_npm_shebang() {
    use std::os::unix::fs::PermissionsExt;

    let root = tempfile::tempdir().unwrap();
    let runtime_bin = root.path().join("runtime-bin");
    let package_bin = root.path().join("package-bin");
    fs::create_dir_all(&runtime_bin).unwrap();
    fs::create_dir_all(&package_bin).unwrap();
    let node = runtime_bin.join("node");
    fs::write(
        &node,
        "#!/bin/sh\nscript=\"$1\"\nshift\nexec /bin/sh \"$script\" \"$@\"\n",
    )
    .unwrap();
    let npm = package_bin.join("npm");
    fs::write(
        &npm,
        r#"#!/usr/bin/env node
prefix=""
previous=""
for argument in "$@"; do
  if [ "$previous" = "--prefix" ]; then prefix="$argument"; fi
  previous="$argument"
done
mkdir -p "$prefix/node_modules/@agentclientprotocol/claude-agent-acp/dist"
cat > "$prefix/node_modules/@agentclientprotocol/claude-agent-acp/package.json" <<'JSON'
{"name":"@agentclientprotocol/claude-agent-acp","version":"__VERSION__"}
JSON
touch "$prefix/node_modules/@agentclientprotocol/claude-agent-acp/dist/index.js"
"#
        .replace("__VERSION__", &shipped("claude")),
    )
    .unwrap();
    for executable in [&node, &npm] {
        let mut permissions = fs::metadata(executable).unwrap().permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(executable, permissions).unwrap();
    }

    let installed = install(root.path(), "claude", &npm, &node).unwrap();

    assert_eq!(installed.state, "ready");
    assert_eq!(
        installed.version.as_deref(),
        Some(shipped("claude").as_str())
    );
}

#[test]
fn legacy_global_catalog_is_preserved_and_cannot_authorize_a_source() {
    let root = tempfile::tempdir().unwrap();
    let original = br#"{"schemaVersion":1,"connectors":[]}"#;
    fs::write(root.path().join("catalog.json"), original).unwrap();
    recover_installed_material(root.path()).unwrap();
    assert_eq!(
        fs::read(root.path().join("catalog.json")).unwrap(),
        original
    );
    assert_eq!(status(root.path(), "codex").state, "missing");
    assert!(support::historical_source(&root.path().join("codex")).is_none());
}

#[cfg(unix)]
#[test]
fn an_installed_older_build_keeps_working_without_a_bundled_offer() {
    let root = tempfile::tempdir().unwrap();
    let npm = root.path().join("fake-npm");
    fake_npm(&npm, "@agentclientprotocol/codex-acp", &shipped("codex"));

    assert_eq!(
        install(root.path(), "codex", &npm, Path::new("/usr/bin/node"))
            .unwrap()
            .state,
        "ready"
    );
    let connector = fixture_definition("codex").unwrap();
    let target = install_root(root.path(), &connector);
    let record_path = artifact_record_path(&target);
    let mut record: ArtifactRecord =
        serde_json::from_str(&fs::read_to_string(&record_path).unwrap()).unwrap();
    record.version = "1.0.0".to_string();
    fs::write(&record_path, serde_json::to_string(&record).unwrap()).unwrap();

    let status = status(root.path(), "codex");
    assert_eq!(status.state, "ready");
    assert_eq!(status.version.as_deref(), Some("1.0.0"));
    assert!(status.detail.is_none());
    assert!(entry_path(root.path(), "codex").unwrap().unwrap().is_file());
}

#[test]
fn newer_installed_connector_is_not_a_downgrade_offer() {
    let root = tempfile::tempdir().unwrap();
    let npm = root.path().join("fake-npm");
    fake_npm(&npm, "@agentclientprotocol/codex-acp", &shipped("codex"));

    assert_eq!(
        install(root.path(), "codex", &npm, Path::new("/usr/bin/node"))
            .unwrap()
            .state,
        "ready"
    );
    let connector = fixture_definition("codex").unwrap();
    let target = install_root(root.path(), &connector);
    let record_path = artifact_record_path(&target);
    let mut record: ArtifactRecord =
        serde_json::from_str(&fs::read_to_string(&record_path).unwrap()).unwrap();
    record.version = "999.0.0".to_string();
    fs::write(&record_path, serde_json::to_string(&record).unwrap()).unwrap();
    assert_eq!(status(root.path(), "codex").state, "ready");
    assert_eq!(
        status(root.path(), "codex").version.as_deref(),
        Some("999.0.0")
    );
}

#[allow(
    clippy::disallowed_methods,
    reason = "Test fixture installer explicitly drives a finite child outside the production selected Registry path"
)]
pub(super) fn download_fixture(
    staging: &Path,
    definition: &ConnectorDefinition,
    npm: &Path,
    node: &Path,
) -> Result<(), ErrorInput> {
    let mut command = Command::new(npm);
    command.current_dir(staging);
    sdable_core::node_runtime::configure_node_runtime_path(&mut command, node)
        .map_err(ErrorInput::message)?;
    command.args([
        "install",
        "--prefix",
        staging.to_string_lossy().as_ref(),
        &format!("{}@{}", definition.package, definition.version),
    ]);
    let output =
        tauri::async_runtime::block_on(crate::control_plane::process::output_with_timeout_async(
            command,
            std::time::Duration::from_secs(15 * 60),
            "Connector material fixture",
        ))?;
    if output.status.success() {
        Ok(())
    } else {
        Err("Connector material fixture failed".into())
    }
}
