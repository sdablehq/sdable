#![cfg(test)]
use super::*;

fn write(root: &Path, path: &str, value: &str) {
    let path = root.join(path);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, value).unwrap();
}

fn request(root: &Path) -> PreviewIntegrationRequest {
    PreviewIntegrationRequest {
        protocol_version: PREVIEW_INTEGRATION_PROTOCOL_VERSION,
        project_root: root.to_path_buf(),
        working_directory: ".".into(),
    }
}

#[test]
fn default_and_nested_projects_select_the_owning_frontend_package() {
    for (app, frontend) in [("src-tauri", "."), ("apps/desktop/host", "apps/desktop")] {
        let root = tempfile::tempdir().unwrap();
        write(root.path(), "package.json", "{\"name\":\"workspace\"}");
        write(root.path(), &format!("{app}/tauri.conf.json"), "{}");
        write(root.path(), &format!("{frontend}/package.json"), "{}");
        let project = resolve(&request(root.path()), &ProjectOptions::default()).unwrap();
        assert_eq!(
            project.application_directory,
            root.path().join(app).canonicalize().unwrap()
        );
        assert_eq!(
            project.frontend_directory,
            root.path().join(frontend).canonicalize().unwrap()
        );
    }
}

#[test]
fn discovery_excludes_dependencies_builds_and_ignored_projects() {
    let root = tempfile::tempdir().unwrap();
    write(root.path(), "package.json", "{}");
    write(root.path(), "apps/desktop/host/tauri.conf.json", "{}");
    write(root.path(), ".gitignore", "ignored/\n");
    write(root.path(), ".taurignore", "tools/\n");
    for directory in [
        "node_modules/demo",
        "target/release",
        ".runtime",
        "ignored/app",
        "tools/demo",
    ] {
        write(root.path(), &format!("{directory}/tauri.conf.json"), "{}");
    }
    let project = resolve(&request(root.path()), &ProjectOptions::default()).unwrap();
    assert!(project.application_directory.ends_with("apps/desktop/host"));
}

#[test]
fn ambiguous_projects_recover_with_explicit_application_and_frontend_paths() {
    let root = tempfile::tempdir().unwrap();
    write(root.path(), "package.json", "{}");
    for app in ["apps/one/host", "apps/two/host"] {
        write(root.path(), &format!("{app}/tauri.conf.json"), "{}");
    }
    write(root.path(), "frontends/ui/package.json", "{}");
    assert!(
        resolve(&request(root.path()), &ProjectOptions::default())
            .unwrap_err()
            .contains("Multiple Tauri applications")
    );
    let options = ProjectOptions {
        application_path: Some("apps/two/host".into()),
        frontend_path: Some("frontends/ui".into()),
        ..Default::default()
    };
    let project = resolve(&request(root.path()), &options).unwrap();
    assert!(project.application_directory.ends_with("apps/two/host"));
    assert!(project.frontend_directory.ends_with("frontends/ui"));
}

#[test]
fn invalid_explicit_paths_do_not_select_another_existing_project() {
    let root = tempfile::tempdir().unwrap();
    write(root.path(), "package.json", "{}");
    write(root.path(), "src-tauri/tauri.conf.json", "{}");
    for options in [
        ProjectOptions {
            application_path: Some("missing".into()),
            ..Default::default()
        },
        ProjectOptions {
            frontend_path: Some("missing".into()),
            ..Default::default()
        },
    ] {
        assert!(
            resolve(&request(root.path()), &options)
                .unwrap_err()
                .contains("missing")
        );
    }
}

#[test]
fn missing_material_can_be_corrected_without_cached_failure() {
    let root = tempfile::tempdir().unwrap();
    let options = ProjectOptions::default();
    assert!(
        resolve(&request(root.path()), &options)
            .unwrap_err()
            .contains("No tauri.conf.json")
    );
    write(root.path(), "src-tauri/tauri.conf.json", "{}");
    assert!(
        resolve(&request(root.path()), &options)
            .unwrap_err()
            .contains("No frontend package.json")
    );
    write(root.path(), "package.json", "{}");
    assert!(resolve(&request(root.path()), &options).is_ok());
}

#[test]
fn discovery_depth_is_bounded_and_explicit_paths_can_select_deeper_targets() {
    let root = tempfile::tempdir().unwrap();
    write(root.path(), "package.json", "{}");
    write(root.path(), "a/b/c/host/tauri.conf.json", "{}");
    assert!(
        resolve(&request(root.path()), &ProjectOptions::default())
            .unwrap_err()
            .contains("directory depth 3")
    );
    for options in [
        ProjectOptions {
            application_path: Some("a/b/c/host".into()),
            ..Default::default()
        },
        ProjectOptions {
            configuration_depth: 4,
            ..Default::default()
        },
    ] {
        assert!(
            resolve(&request(root.path()), &options)
                .unwrap()
                .application_directory
                .ends_with("a/b/c/host")
        );
    }
}

#[cfg(unix)]
#[test]
fn explicit_paths_and_symlinks_cannot_leave_the_selected_service() {
    let root = tempfile::tempdir().unwrap();
    write(root.path(), "selected/package.json", "{}");
    write(root.path(), "other/tauri.conf.json", "{}");
    std::os::unix::fs::symlink(root.path().join("other"), root.path().join("selected/link"))
        .unwrap();
    let mut request = request(root.path());
    request.working_directory = "selected".into();
    for path in ["../other", "link"] {
        let options = ProjectOptions {
            application_path: Some(path.into()),
            ..Default::default()
        };
        assert!(
            resolve(&request, &options)
                .unwrap_err()
                .contains("outside the selected Service")
        );
    }
    write(root.path(), "selected/src-tauri/tauri.conf.json", "{}");
    std::fs::remove_file(root.path().join("selected/src-tauri/tauri.conf.json")).unwrap();
    std::os::unix::fs::symlink(
        root.path().join("other/tauri.conf.json"),
        root.path().join("selected/src-tauri/tauri.conf.json"),
    )
    .unwrap();
    assert!(
        resolve(&request, &ProjectOptions::default())
            .unwrap_err()
            .contains("outside the selected Service")
    );
}
