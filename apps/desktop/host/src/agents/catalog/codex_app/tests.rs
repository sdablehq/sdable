#![cfg(test)]
use super::*;
use crate::agents::runtime_identity_for_executable_blocking;
use std::os::unix::fs::{PermissionsExt, symlink};

fn package(app: &Path) -> PathBuf {
    let root = app.join("Contents/Resources/runtime-area/distribution");
    fs::create_dir_all(&root).unwrap();
    root
}

fn manifest(app: &Path, value: serde_json::Value) {
    fs::write(
        package(app).join("codex-package.json"),
        serde_json::to_vec(&value).unwrap(),
    )
    .unwrap();
}

fn declare(app: &Path, entrypoint: &str) {
    manifest(
        app,
        serde_json::json!({
            "layoutVersion": 1,
            "entrypoint": entrypoint,
            "version": "manifest-is-not-version-evidence",
            "resourcesDir": "codex-resources"
        }),
    );
}

fn launcher(app: &Path, entrypoint: &str, version: &str) -> PathBuf {
    let target = package(app).join(entrypoint);
    fs::create_dir_all(target.parent().unwrap()).unwrap();
    fs::write(
        &target,
        format!("#!/bin/sh\n[ \"$1\" = \"--version\" ] || exit 7\nprintf '%s\\n' '{version}'\n"),
    )
    .unwrap();
    fs::set_permissions(&target, fs::Permissions::from_mode(0o755)).unwrap();
    target
}

#[test]
fn declared_launcher_identity_follows_package_updates() {
    let root = tempfile::tempdir().unwrap();
    let app = root.path().join("Applications With Spaces/Codex.app");
    declare(&app, "bin/codex");
    let first = launcher(&app, "bin/codex", "codex-cli 0.158.0");
    let resolved = executable_in(&app).unwrap();
    assert_eq!(resolved, first);
    let identity =
        runtime_identity_for_executable_blocking("codex", &resolved, Path::new("/bin/sh")).unwrap();
    assert_eq!(identity.executable_path, first);
    assert_eq!(identity.version, "codex-cli 0.158.0");

    let next = launcher(&app, "launch/current codex", "codex-cli 0.159.0");
    declare(&app, "launch/current codex");
    let resolved = executable_in(&app).unwrap();
    assert_eq!(resolved, next);
    assert_eq!(
        runtime_identity_for_executable_blocking("codex", &resolved, Path::new("/bin/sh"))
            .unwrap()
            .version,
        "codex-cli 0.159.0"
    );
}

#[test]
fn invalid_package_metadata_never_borrows_the_retired_binary() {
    let root = tempfile::tempdir().unwrap();
    let app = root.path();
    let package = package(app);
    fs::write(app.join("Contents/Resources/codex"), "retired").unwrap();
    assert!(
        executable_in(app)
            .unwrap_err()
            .as_error()
            .to_string()
            .contains("package declaration was not found")
    );
    fs::write(package.join("codex-package.json"), "not json").unwrap();
    let failure = executable_in(app).unwrap_err();
    assert!(
        failure
            .as_error()
            .to_string()
            .contains("metadata is invalid")
    );
    assert!(failure.find_source::<serde_json::Error>().is_some());
    manifest(app, serde_json::json!({"layoutVersion": 1}));
    let failure = executable_in(app).unwrap_err();
    assert!(
        failure
            .as_error()
            .to_string()
            .contains("metadata is invalid")
    );
    assert!(failure.find_source::<serde_json::Error>().is_some());
    manifest(
        app,
        serde_json::json!({"layoutVersion": 2, "entrypoint": "bin/codex"}),
    );
    assert!(
        executable_in(app)
            .unwrap_err()
            .as_error()
            .to_string()
            .contains("layout 2 is unsupported")
    );
}

#[test]
fn entrypoint_must_stay_relative_to_its_package() {
    let root = tempfile::tempdir().unwrap();
    for entrypoint in ["", "/bin/sh", "../codex", "bin/../../codex", "."] {
        declare(root.path(), entrypoint);
        let error = executable_in(root.path()).unwrap_err();
        assert!(
            error.as_error().to_string().contains("package-relative"),
            "{entrypoint}: {error}",
            error = error.as_error()
        );
    }
}

#[test]
fn missing_or_unexecutable_entrypoint_recovers_after_external_repair() {
    let root = tempfile::tempdir().unwrap();
    let app = root.path();
    declare(app, "bin/codex");
    let failure = executable_in(app).unwrap_err();
    assert!(
        failure
            .as_error()
            .to_string()
            .contains("entrypoint is unavailable")
    );
    assert_eq!(
        failure.find_source::<std::io::Error>().unwrap().kind(),
        std::io::ErrorKind::NotFound
    );
    let diagnostic = sdable_core::error::ErrorScope::named("get_agent_catalog")
        .capture(failure)
        .diagnostic_data();
    assert!(
        diagnostic["sources"]
            .as_array()
            .unwrap()
            .iter()
            .any(|source| source["ioKind"] == "NotFound" && source["rawOsError"].is_i64())
    );
    let target = package(app).join("bin/codex");
    fs::create_dir_all(&target).unwrap();
    assert!(
        executable_in(app)
            .unwrap_err()
            .as_error()
            .to_string()
            .contains("entrypoint is not a file")
    );
    fs::remove_dir(&target).unwrap();
    launcher(app, "bin/codex", "codex-cli repaired");
    fs::set_permissions(&target, fs::Permissions::from_mode(0o644)).unwrap();
    let resolved = executable_in(app).unwrap();
    assert!(
        runtime_identity_for_executable_blocking("codex", &resolved, Path::new("/bin/sh")).is_err()
    );
    fs::set_permissions(&target, fs::Permissions::from_mode(0o755)).unwrap();
    let resolved = executable_in(app).unwrap();
    assert_eq!(
        runtime_identity_for_executable_blocking("codex", &resolved, Path::new("/bin/sh"))
            .unwrap()
            .version,
        "codex-cli repaired"
    );
}

#[test]
fn symlink_entrypoints_are_contained_without_replacing_the_launcher_path() {
    let root = tempfile::tempdir().unwrap();
    let app = root.path().join("Codex.app");
    declare(&app, "bin/codex");
    let target = launcher(&app, "current/codex", "codex-cli linked");
    let link = package(&app).join("bin/codex");
    fs::create_dir_all(link.parent().unwrap()).unwrap();
    symlink("../current/codex", &link).unwrap();
    assert_eq!(executable_in(&app).unwrap(), link);
    assert_ne!(executable_in(&app).unwrap(), target);
    fs::remove_file(&link).unwrap();
    let outside = root.path().join("other-runtime");
    fs::write(&outside, "outside").unwrap();
    symlink(outside, &link).unwrap();
    assert!(
        executable_in(&app)
            .unwrap_err()
            .as_error()
            .to_string()
            .contains("escapes its package")
    );
}

#[test]
fn discovery_follows_app_and_package_moves_without_fixed_paths() {
    let root = tempfile::tempdir().unwrap();
    let app = root.path().join("Original.app");
    declare(&app, "bin/codex");
    launcher(&app, "bin/codex", "codex-cli moved");
    let previous_package = package(&app);
    let next_package = app.join("Contents/Resources/new-location/engine");
    fs::create_dir_all(next_package.parent().unwrap()).unwrap();
    fs::rename(previous_package, &next_package).unwrap();
    assert_eq!(executable_in(&app).unwrap(), next_package.join("bin/codex"));
    let moved_app = root.path().join("Renamed Application.app");
    fs::rename(&app, &moved_app).unwrap();
    assert_eq!(
        executable_in(&moved_app).unwrap(),
        moved_app.join("Contents/Resources/new-location/engine/bin/codex")
    );
}

#[test]
fn ambiguous_package_declarations_do_not_choose_by_scan_order() {
    let root = tempfile::tempdir().unwrap();
    declare(root.path(), "bin/codex");
    launcher(root.path(), "bin/codex", "codex-cli first");
    let other = root.path().join("Contents/Resources/another-package");
    fs::create_dir_all(&other).unwrap();
    fs::write(other.join("codex-package.json"), "{}").unwrap();
    assert!(
        executable_in(root.path())
            .unwrap_err()
            .as_error()
            .to_string()
            .contains("2 package declarations")
    );
    fs::remove_dir_all(other).unwrap();
    assert!(executable_in(root.path()).is_ok());
}

#[test]
fn discovery_does_not_follow_directory_links_or_scan_inside_a_package() {
    let root = tempfile::tempdir().unwrap();
    let app = root.path().join("Codex.app");
    let outside = root.path().join("Other.app");
    declare(&outside, "bin/codex");
    launcher(&outside, "bin/codex", "codex-cli other");
    let resources = app.join("Contents/Resources");
    fs::create_dir_all(&resources).unwrap();
    symlink(outside.join("Contents/Resources"), resources.join("linked")).unwrap();
    assert!(
        executable_in(&app)
            .unwrap_err()
            .as_error()
            .to_string()
            .contains("package declaration was not found")
    );
    declare(&app, "bin/codex");
    let executable = launcher(&app, "bin/codex", "codex-cli own");
    let nested = package(&app).join("dependencies/another");
    fs::create_dir_all(&nested).unwrap();
    fs::write(nested.join("codex-package.json"), "{}").unwrap();
    assert_eq!(executable_in(&app).unwrap(), executable);
}
