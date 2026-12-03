#![cfg(test)]
use super::*;

fn fixture(root: &std::path::Path) {
    std::fs::create_dir_all(root.join("src-tauri/src")).unwrap();
    std::fs::create_dir_all(root.join("src-tauri/capabilities")).unwrap();
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::write(
        root.join("src-tauri/Cargo.toml"),
        "[package]\nname = \"demo\"\n",
    )
    .unwrap();
    std::fs::write(
        root.join("src-tauri/src/main.rs"),
        "fn main() { tauri::Builder::default().run(tauri::generate_context!()).unwrap(); }\n",
    )
    .unwrap();
    std::fs::write(
        root.join("src-tauri/capabilities/default.json"),
        "{\"identifier\":\"default\",\"permissions\":[]}",
    )
    .unwrap();
    std::fs::write(root.join("src-tauri/tauri.conf.json"), "{\"app\":{}}").unwrap();
    std::fs::write(root.join("package.json"), "{\"devDependencies\":{}}").unwrap();
    std::fs::write(root.join("src/main.ts"), "console.log('app');\n").unwrap();
}

#[test]
fn plan_is_read_only_and_apply_shape_becomes_ready() {
    let directory = tempfile::tempdir().unwrap();
    fixture(directory.path());
    let cargo_before =
        std::fs::read_to_string(directory.path().join("src-tauri/Cargo.toml")).unwrap();
    let (plan, mutations) = build_tauri_integration(directory.path(), ".").unwrap();
    assert_eq!(plan.status, "changesRequired");
    assert_eq!(
        std::fs::read_to_string(directory.path().join("src-tauri/Cargo.toml")).unwrap(),
        cargo_before
    );
    for mutation in mutations {
        std::fs::write(
            directory.path().join(mutation.relative_path),
            mutation.contents,
        )
        .unwrap();
    }
    assert_eq!(
        build_tauri_integration(directory.path(), ".")
            .unwrap()
            .0
            .status,
        "ready"
    );
}

#[test]
fn nested_layout_plans_only_the_resolved_application_and_frontend() {
    let directory = tempfile::tempdir().unwrap();
    let frontend = directory.path().join("apps/desktop");
    fixture(&frontend);
    std::fs::rename(frontend.join("src-tauri"), frontend.join("host")).unwrap();
    std::fs::write(
        directory.path().join("package.json"),
        "{\"name\":\"workspace\"}",
    )
    .unwrap();
    let (plan, mutations) = build_tauri_integration(directory.path(), ".").unwrap();
    assert_eq!(plan.status, "changesRequired");
    assert!(
        mutations
            .iter()
            .all(|mutation| mutation.relative_path.starts_with("apps/desktop/"))
    );
    assert!(
        mutations
            .iter()
            .any(|mutation| mutation.relative_path == "apps/desktop/package.json")
    );
    assert!(
        mutations
            .iter()
            .any(|mutation| mutation.relative_path == "apps/desktop/host/tauri.conf.json")
    );
    for mutation in mutations {
        std::fs::write(
            directory.path().join(mutation.relative_path),
            mutation.contents,
        )
        .unwrap();
    }
    assert_eq!(
        build_tauri_integration(directory.path(), ".")
            .unwrap()
            .0
            .status,
        "ready"
    );
    assert_eq!(
        std::fs::read_to_string(directory.path().join("package.json")).unwrap(),
        "{\"name\":\"workspace\"}"
    );
}

#[test]
fn managed_helper_titles_and_hides_debug_preview_windows() {
    let helper = helper_source();
    assert!(helper.contains("SDABLE_PREVIEW_WINDOW_TITLE"));
    assert!(helper.contains("sdable-preview-window"));
    assert!(helper.contains("api.prevent_close()"));
    assert!(helper.contains("window.hide()"));
    assert!(helper.contains("#[cfg(not(debug_assertions))]"));
}

#[test]
fn default_permissions_do_not_require_redundant_identity_grants() {
    for defaults in [
        vec!["core:default"],
        vec!["core:app:default", "core:path:default"],
    ] {
        let value = serde_json::json!({"permissions":defaults});
        let output: serde_json::Value =
            serde_json::from_str(&json_with_permissions(&value.to_string()).unwrap()).unwrap();
        let permissions = output["permissions"].as_array().unwrap();
        assert!(
            !permissions
                .iter()
                .any(|v| v == "core:app:allow-identifier"
                    || v == "core:path:allow-resolve-directory")
        );
    }
    let output = json_with_permissions(r#"{"permissions":[]}"#).unwrap();
    assert!(output.contains("core:app:allow-identifier"));
    assert!(output.contains("core:path:allow-resolve-directory"));
}

#[test]
fn complete_json_is_not_rewritten_but_changed_values_are_planned() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("config.json");
    let mut mutations = Vec::new();
    push_mutation(
        &mut mutations,
        directory.path(),
        path.clone(),
        Some("{\"z\":1,\"a\":true}\n".into()),
        "{\n  \"a\": true,\n  \"z\": 1\n}\n".into(),
        "no change",
    );
    assert!(mutations.is_empty());
    push_mutation(
        &mut mutations,
        directory.path(),
        path,
        Some("{\"a\":false}".into()),
        "{\"a\":true}".into(),
        "changed",
    );
    assert_eq!(mutations.len(), 1);
}

#[test]
fn delegated_builder_integration_is_ready() {
    let directory = tempfile::tempdir().unwrap();
    fixture(directory.path());
    let (_, mutations) = build_tauri_integration(directory.path(), ".").unwrap();
    for mutation in mutations {
        std::fs::write(
            directory.path().join(mutation.relative_path),
            mutation.contents,
        )
        .unwrap();
    }
    std::fs::write(
        directory.path().join("src-tauri/src/main.rs"),
        "mod app_bootstrap;\nmod sdable_preview;\n\nfn main() { app_bootstrap::run(); }\n",
    )
    .unwrap();
    std::fs::write(
        directory.path().join("src-tauri/src/app_bootstrap.rs"),
        "use super::*;\n\npub fn run() { let _ = sdable_preview::configure(tauri::Builder::default()); }\n",
    )
    .unwrap();

    assert_eq!(
        build_tauri_integration(directory.path(), ".")
            .unwrap()
            .0
            .status,
        "ready"
    );
}

#[test]
fn delegated_builder_with_different_integration_fails_closed() {
    let directory = tempfile::tempdir().unwrap();
    fixture(directory.path());
    std::fs::write(
        directory.path().join("src-tauri/src/main.rs"),
        "mod app_bootstrap;\nmod sdable_preview;\n\nfn main() { app_bootstrap::run(); }\n",
    )
    .unwrap();
    std::fs::write(
        directory.path().join("src-tauri/src/app_bootstrap.rs"),
        "pub fn run() { let _ = sdable_preview::configure(custom_builder()); }\n",
    )
    .unwrap();

    assert!(
        build_tauri_integration(directory.path(), ".")
            .unwrap_err()
            .contains("different sdable_preview integration")
    );
}

#[test]
fn existing_conflicting_dependency_fails_without_changes() {
    let directory = tempfile::tempdir().unwrap();
    fixture(directory.path());
    let path = directory.path().join("src-tauri/Cargo.toml");
    std::fs::write(&path, "[dependencies]\ntauri-plugin-wdio = \"0.1\"\n").unwrap();
    let before = std::fs::read_to_string(&path).unwrap();
    assert!(
        build_tauri_integration(directory.path(), ".")
            .unwrap_err()
            .contains("different definition")
    );
    assert_eq!(std::fs::read_to_string(path).unwrap(), before);
}

#[test]
fn partial_dependency_setup_adds_only_the_missing_package() {
    let contents = format!(
        "[dependencies]\ntauri-plugin-wdio = \"{WDIO_INTEGRATION_VERSION}\"\n# tauri-plugin-wdio-webdriver = \"old\"\n"
    );
    let next = cargo_with_wdio(&contents).unwrap();
    assert_eq!(next.matches("tauri-plugin-wdio =").count(), 1);
    assert!(next.contains(&format!(
        "tauri-plugin-wdio-webdriver = \"{WDIO_INTEGRATION_VERSION}\""
    )));
}

#[test]
fn revision_changes_when_reviewed_input_changes() {
    let directory = tempfile::tempdir().unwrap();
    fixture(directory.path());
    let first = build_tauri_integration(directory.path(), ".")
        .unwrap()
        .0
        .revision;
    std::fs::write(
        directory.path().join("src/main.ts"),
        "\nconsole.log('app');\n",
    )
    .unwrap();
    let second = build_tauri_integration(directory.path(), ".")
        .unwrap()
        .0
        .revision;
    assert_ne!(first, second);
}

#[cfg(unix)]
#[test]
fn symlinked_service_cannot_escape_the_managed_project() {
    let project = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    std::os::unix::fs::symlink(outside.path(), project.path().join("service")).unwrap();
    assert!(
        managed_service_root(project.path(), "service")
            .unwrap_err()
            .contains("outside the managed project")
    );
}
