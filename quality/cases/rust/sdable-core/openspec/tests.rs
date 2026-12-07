#![cfg(test)]
use super::*;
use crate::node_runtime::TestCommandExecutor;

trait ProjectRegistrationFixture {
    fn prepare_and_register_fixture(
        &mut self,
        source: &std::path::Path,
        root: &std::path::Path,
        consent: bool,
        git: bool,
    ) -> Result<crate::Project, crate::RegistryError>;
}
impl ProjectRegistrationFixture for crate::ProjectRegistry {
    fn prepare_and_register_fixture(
        &mut self,
        source: &std::path::Path,
        root: &std::path::Path,
        consent: bool,
        git: bool,
    ) -> Result<crate::Project, crate::RegistryError> {
        let project = crate::project::fixture::prepare_project_fixture(source, root, consent, git)?;
        self.register(project)
    }
}

#[test]
fn process_start_failure_keeps_native_cause_through_scope_capture() {
    let worktree = tempfile::tempdir().expect("worktree");
    let resources = tempfile::tempdir().expect("resources");
    let cli = resources.path().join("openspec.js");
    std::fs::write(&cli, "// test executable payload").expect("CLI placeholder");
    let missing_node = resources.path().join("missing-node");

    let failure = validate_openspec_change_with_paths(
        &TestCommandExecutor,
        worktree.path(),
        &missing_node,
        &cli,
        "sample-change",
    )
    .expect_err("process start must fail");
    assert!(matches!(
        failure.root_failure(),
        OpenSpecRuntimeError::ProcessFailed(_)
    ));
    let captured = crate::error::ErrorScope::named("inspect_project_semantics")
        .capture(crate::error::ErrorInput::source(failure));
    assert!(
        crate::error::ErrorInput::from(captured)
            .find_source::<std::io::Error>()
            .is_some()
    );
}

#[test]
fn empty_project_has_explicit_empty_spec_collection() {
    let folder = tempfile::tempdir().expect("temp folder");
    let catalog = OpenSpecCatalog::read_baseline(folder.path()).expect("baseline");
    assert!(catalog.specs.is_empty());
    assert!(!catalog.specs_root.exists());
}

#[test]
fn nonempty_project_requires_managed_runtime_for_current_projection() {
    let folder = tempfile::tempdir().expect("temp folder");
    let spec = folder.path().join("openspec/specs/area/spec.md");
    fs::create_dir_all(spec.parent().expect("spec parent")).expect("specs");
    fs::write(&spec, "# Area\n").expect("spec");
    let resources = tempfile::tempdir().expect("resources");

    let error = OpenSpecCatalog::inspect(
        &TestCommandExecutor,
        folder.path(),
        resources.path(),
        Some(Path::new("/missing-node")),
    )
    .expect_err("managed runtime is required");

    assert!(
        error.to_string().contains("manifest unavailable"),
        "{error}"
    );
}

#[test]
fn runtime_manifest_rejects_noncanonical_digest_identity() {
    let folder = tempfile::tempdir().expect("runtime");
    fs::create_dir(folder.path().join("openspec")).expect("runtime root");
    fs::write(
        folder.path().join("openspec/openspec-bundle.json"),
        format!(
            r#"{{"package":"@fission-ai/openspec","version":"2.1.1","node":">=22.20.0","workflowProfile":"core","integrity":"sha512-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA","cliEntry":"openspec/package/bin/openspec.js","cliDigest":"sha256:{}","packageDigest":"sha256:{}","runtimeTreeDigest":"sha256:{}"}}"#,
            "A".repeat(64),
            "0".repeat(64),
            "0".repeat(64)
        ),
    )
    .expect("manifest");

    let error = crate::openspec::read_runtime_manifest(folder.path())
        .expect_err("uppercase digest must be rejected");
    assert!(
        error
            .to_string()
            .contains("incomplete runtime file identity")
    );
}

#[test]
fn runtime_manifest_rejects_noncanonical_node_floor_grammar() {
    let folder = tempfile::tempdir().expect("runtime");
    fs::create_dir(folder.path().join("openspec")).expect("runtime root");
    for requirement in [
        ">= 22.20.0",
        ">=+22.20.0",
        ">=022.20.0",
        ">=9007199254740992.0.0",
        "\u{feff}>=22.20.0",
        "\u{85}>=22.20.0",
    ] {
        fs::write(
            folder.path().join("openspec/openspec-bundle.json"),
            format!(
                r#"{{"package":"@fission-ai/openspec","version":"2.1.1","node":"{requirement}","workflowProfile":"core","integrity":"sha512-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA","cliEntry":"openspec/package/bin/openspec.js","cliDigest":"sha256:{}","packageDigest":"sha256:{}","runtimeTreeDigest":"sha256:{}"}}"#,
                "0".repeat(64),
                "0".repeat(64),
                "0".repeat(64)
            ),
        )
        .expect("manifest");

        let error = crate::openspec::read_runtime_manifest(folder.path())
            .expect_err("noncanonical Node floor must be rejected");
        assert!(error.to_string().contains("unsupported Node requirement"));
    }
}

#[cfg(unix)]
#[test]
fn runtime_files_reject_a_sibling_flat_package() {
    let folder = tempfile::tempdir().expect("runtime");
    let flat_package = folder
        .path()
        .join("openspec/node_modules/@fission-ai/openspec");
    fs::create_dir_all(flat_package.parent().unwrap()).expect("flat package parent");
    std::os::unix::fs::symlink("missing-flat-package", &flat_package).expect("flat package link");
    fs::write(
        folder.path().join("openspec/openspec-bundle.json"),
        format!(
            r#"{{"package":"@fission-ai/openspec","version":"2.1.1","node":">=22.20.0","workflowProfile":"core","integrity":"sha512-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA","cliEntry":"openspec/package/bin/openspec.js","cliDigest":"sha256:{}","packageDigest":"sha256:{}","runtimeTreeDigest":"sha256:{}"}}"#,
            "0".repeat(64),
            "0".repeat(64),
            "0".repeat(64)
        ),
    )
    .expect("manifest");
    let manifest = crate::openspec::read_runtime_manifest(folder.path()).expect("manifest read");

    let error = crate::openspec::verify_runtime_files(folder.path(), &manifest)
        .expect_err("sibling flat package must be rejected");
    assert!(error.to_string().contains("sibling flat package"));

    fs::remove_file(&flat_package).expect("remove flat package link");
    let bin = folder.path().join("openspec/node_modules/.bin");
    std::os::unix::fs::symlink("missing-bin-target", &bin).expect("bin link");
    let error = crate::openspec::verify_runtime_files(folder.path(), &manifest)
        .expect_err("package-manager bin links must be rejected");
    assert!(error.to_string().contains("package-manager bin links"));
}

#[cfg(unix)]
#[test]
fn runtime_files_reject_a_cli_link_outside_the_package() {
    let folder = tempfile::tempdir().expect("runtime");
    let resources = folder.path().join("resources");
    let package = resources.join("openspec/package");
    let cli = package.join("bin/openspec.js");
    fs::create_dir_all(cli.parent().unwrap()).expect("CLI parent");
    fs::create_dir_all(resources.join("openspec/node_modules")).expect("dependencies");
    let package_json =
        r#"{"name":"@fission-ai/openspec","version":"2.1.1","engines":{"node":">=22.20.0"}}"#;
    fs::write(package.join("package.json"), package_json).expect("package identity");
    let outside = folder.path().join("outside-openspec.js");
    fs::write(&outside, "outside CLI").expect("outside CLI");
    std::os::unix::fs::symlink(&outside, &cli).expect("CLI link");
    let error =
        crate::openspec::digest_runtime_tree(&package, &resources.join("openspec/node_modules"))
            .expect_err("external CLI link must be rejected");
    assert!(matches!(
        error.root_failure(),
        OpenSpecRuntimeError::Manifest(_)
    ));
}

#[cfg(unix)]
#[test]
fn project_openspec_root_link_is_not_followed() {
    let folder = tempfile::tempdir().expect("project");
    let external = tempfile::tempdir().expect("external");
    let spec = external.path().join("specs/area/spec.md");
    fs::create_dir_all(spec.parent().expect("spec parent")).expect("external specs");
    fs::write(&spec, "# External\n").expect("external spec");
    std::os::unix::fs::symlink(external.path(), folder.path().join("openspec"))
        .expect("openspec link");

    let error = OpenSpecCatalog::read_baseline(folder.path()).expect_err("root link must fail");
    assert!(error.to_string().contains("OpenSpec root"), "{error}");
}

#[cfg(unix)]
#[test]
fn catalog_projects_official_json_and_keeps_raw_source() {
    let folder = tempfile::tempdir().expect("temp folder");
    let spec = folder.path().join("openspec/specs/area/checkout/spec.md");
    let project_spec = folder.path().join("docs/checkout/spec.md");
    fs::create_dir_all(spec.parent().unwrap()).expect("specs");
    fs::create_dir_all(project_spec.parent().unwrap()).expect("project docs");
    let source = "# Checkout\n\n### Requirement: Payment\nThe system SHALL accept payment.\n\n#### Scenario: Card\n- **WHEN** paid\n- **THEN** accepted\n";
    fs::write(&project_spec, source).expect("project spec");
    std::os::unix::fs::symlink(&project_spec, &spec).expect("spec link");
    fs::write(folder.path().join("openspec/specs/notes.md"), "ignore").expect("text");
    let cli = folder.path().join("fake-openspec.sh");
    fs::write(
        &cli,
        r#####"#!/bin/sh
if [ "$1" = "show" ] && [ "$2" = "area/checkout" ] && [ "$3" = "--type" ] && [ "$4" = "spec" ]; then
  printf '{"id":"area/checkout","title":"area/checkout","requirementCount":1,"requirements":[{"name":"Payment","text":"The system SHALL accept payment.","scenarios":[{"name":"Card","rawText":"#### Scenario: Card\\n- **WHEN** paid\\n- **THEN** accepted"}]}],"root":{"path":"%s"}}\n' "$(pwd)"
  exit 0
fi
exit 1
"#####,
    )
    .expect("fake CLI");

    let catalog = OpenSpecCatalog::inspect_with_paths(
        &TestCommandExecutor,
        folder.path(),
        Path::new("/bin/sh"),
        &cli,
    )
    .expect("inspect");

    assert_eq!(catalog.specs[0].key, "area/checkout/spec");
    assert_eq!(catalog.specs[0].title, "Checkout");
    assert_eq!(catalog.specs[0].raw_source, source);
    assert_eq!(catalog.specs[0].requirements[0].title, "Payment");
    assert_eq!(
        catalog.specs[0].requirements[0].content,
        "The system SHALL accept payment."
    );
    assert_eq!(catalog.specs[0].requirements[0].scenarios.len(), 1);
    assert_eq!(catalog.specs[0].requirements[0].scenarios[0].title, "Card");
    assert_eq!(
        catalog.specs[0].requirements[0].scenarios[0].content,
        "- **WHEN** paid\n- **THEN** accepted"
    );

    let external_schemas = tempfile::tempdir().expect("external schemas");
    fs::write(
        external_schemas.path().join("schema.yaml"),
        "name: external\n",
    )
    .expect("schema");
    fs::create_dir_all(folder.path().join("openspec/schemas")).expect("schemas root");
    std::os::unix::fs::symlink(
        external_schemas.path(),
        folder.path().join("openspec/schemas/external"),
    )
    .expect("schema directory symlink");
    OpenSpecCatalog::inspect_with_paths(
        &TestCommandExecutor,
        folder.path(),
        Path::new("/bin/sh"),
        &cli,
    )
    .expect("supported schema root symlink");
    std::os::unix::fs::symlink(
        external_schemas.path(),
        external_schemas.path().join("cycle"),
    )
    .expect("schema cycle");
    let error = OpenSpecCatalog::inspect_with_paths(
        &TestCommandExecutor,
        folder.path(),
        Path::new("/bin/sh"),
        &cli,
    )
    .expect_err("schema cycle must fail closed");
    assert!(error.to_string().contains("directory cycle"), "{error}");
}

#[cfg(unix)]
#[test]
fn projection_rejects_a_spec_changed_during_the_official_read() {
    let folder = tempfile::tempdir().expect("temp folder");
    let spec = folder.path().join("openspec/specs/area/checkout/spec.md");
    fs::create_dir_all(spec.parent().unwrap()).expect("specs");
    fs::write(&spec, "# Checkout\noriginal\n").expect("spec");
    let cli = folder.path().join("fake-openspec.sh");
    fs::write(
        &cli,
        r#####"#!/bin/sh
printf '# Checkout\nchanged\n' > openspec/specs/area/checkout/spec.md
printf '{"id":"area/checkout","title":"area/checkout","requirementCount":0,"requirements":[],"root":{"path":"%s"}}\n' "$(pwd)"
"#####,
    )
    .expect("fake CLI");

    let error = OpenSpecCatalog::inspect_with_paths(
        &TestCommandExecutor,
        folder.path(),
        Path::new("/bin/sh"),
        &cli,
    )
    .expect_err("changed Spec must not publish the command result");

    assert!(
        error.to_string().contains("changed during projection"),
        "{error}"
    );
}

#[test]
fn catalog_directory_lists_keys_and_titles_without_a_managed_runtime() {
    let folder = tempfile::tempdir().expect("temp folder");
    let root = folder.path().join("openspec/specs");
    for (capability, title) in [
        ("area", "Area"),
        ("area/checkout", "Area checkout"),
        ("region/checkout", "Region checkout"),
    ] {
        let parent = root.join(capability);
        fs::create_dir_all(&parent).unwrap();
        fs::write(parent.join("spec.md"), format!("# {title}\n")).unwrap();
    }
    fs::create_dir(root.join("notes")).unwrap();
    fs::write(root.join("notes/overview.md"), "ignore").unwrap();

    let directory = OpenSpecCatalog::directory(folder.path()).expect("directory");

    assert_eq!(
        directory
            .entries
            .iter()
            .map(|entry| (entry.key.as_str(), entry.title.as_str()))
            .collect::<Vec<_>>(),
        [
            ("area/checkout/spec", "Area checkout"),
            ("area/spec", "Area"),
            ("region/checkout/spec", "Region checkout")
        ]
    );
    fs::write(root.join("region/checkout/spec.md"), [0xff]).unwrap();
    assert_eq!(
        OpenSpecCatalog::list_spec_ids(folder.path())
            .unwrap()
            .into_iter()
            .collect::<Vec<_>>(),
        ["area", "area/checkout", "region/checkout"]
    );
    assert!(OpenSpecCatalog::read_baseline(folder.path()).is_err());
}

#[test]
fn catalog_directory_stops_reading_at_the_first_heading() {
    let folder = tempfile::tempdir().expect("temp folder");
    let spec = folder.path().join("openspec/specs/area/checkout/spec.md");
    fs::create_dir_all(spec.parent().expect("spec parent")).expect("specs");
    let mut contents = b"# Checkout\n".to_vec();
    contents.extend_from_slice(&[0xff, 0xfe]);
    fs::write(&spec, contents).expect("spec");

    let directory = OpenSpecCatalog::directory(folder.path()).expect("directory");

    assert_eq!(directory.entries[0].title, "Checkout");
}

#[cfg(unix)]
#[test]
fn single_document_read_projects_only_the_selected_target() {
    let folder = tempfile::tempdir().expect("temp folder");
    for capability in ["payments/refunds/approval", "orders/refunds/approval"] {
        let spec = folder
            .path()
            .join(format!("openspec/specs/{capability}/spec.md"));
        fs::create_dir_all(spec.parent().expect("spec parent")).expect("specs");
        fs::write(
            &spec,
            format!(
                "# Approval\n\n### Requirement: Selected\nThe system SHALL accept {capability}.\n"
            ),
        )
        .expect("spec");
    }
    fs::write(
        folder
            .path()
            .join("openspec/specs/orders/refunds/approval/spec.md"),
        [b"# Approval\n".as_slice(), &[0xff, 0xfe]].concat(),
    )
    .expect("unreadable other leaf");
    let cli = folder.path().join("fake-openspec.sh");
    fs::write(
        &cli,
        r#####"#!/bin/sh
if [ "$1" = "show" ] && [ "$3" = "--type" ] && [ "$4" = "spec" ]; then
  printf '%s\n' "$2" >> calls.txt
  case "$2" in
    payments/refunds/approval|orders/refunds/approval)
      printf '{"id":"%s","title":"%s","requirementCount":1,"requirements":[{"name":"Selected","text":"The system SHALL accept %s.","scenarios":[]}],"root":{"path":"%s"}}\n' "$2" "$2" "$2" "$(pwd)"
      exit 0
      ;;
  esac
fi
exit 1
"#####,
    )
    .expect("fake CLI");

    let document = OpenSpecCatalog::read_document_with_paths(
        &TestCommandExecutor,
        folder.path(),
        "payments/refunds/approval/spec",
        Path::new("/bin/sh"),
        &cli,
    )
    .expect("selected document");

    assert_eq!(document.key, "payments/refunds/approval/spec");
    assert_eq!(document.title, "Approval");
    assert_eq!(
        document.requirements[0].content,
        "The system SHALL accept payments/refunds/approval."
    );
    assert_eq!(
        fs::read_to_string(folder.path().join("calls.txt")).expect("calls"),
        "payments/refunds/approval\n"
    );

    let cached = OpenSpecCatalog::read_document_with_paths(
        &TestCommandExecutor,
        folder.path(),
        "payments/refunds/approval/spec",
        Path::new("/bin/sh"),
        &cli,
    )
    .expect("cached document");

    assert_eq!(cached.requirements, document.requirements);
    assert_eq!(
        fs::read_to_string(folder.path().join("calls.txt")).expect("calls"),
        "payments/refunds/approval\n"
    );
}

#[cfg(unix)]
#[test]
fn single_document_read_uses_the_changed_file_on_a_later_read() {
    let folder = tempfile::tempdir().expect("temp folder");
    let spec = folder.path().join("openspec/specs/area/checkout/spec.md");
    fs::create_dir_all(spec.parent().expect("spec parent")).expect("specs");
    fs::write(&spec, "# Checkout\noriginal\n").expect("spec");
    let cli = folder.path().join("fake-openspec.sh");
    fs::write(
        &cli,
        r#####"#!/bin/sh
printf '{"id":"area/checkout","title":"area/checkout","requirementCount":1,"requirements":[{"name":"Selected","text":"%s","scenarios":[]}],"root":{"path":"%s"}}\n' "$(cat requirement.txt)" "$(pwd)"
"#####,
    )
    .expect("fake CLI");
    fs::write(folder.path().join("requirement.txt"), "original").expect("requirement");

    let first = OpenSpecCatalog::read_document_with_paths(
        &TestCommandExecutor,
        folder.path(),
        "area/checkout/spec",
        Path::new("/bin/sh"),
        &cli,
    )
    .expect("first read");
    assert_eq!(first.requirements[0].content, "original");

    fs::write(&spec, "# Checkout\nchanged\n").expect("changed spec");
    fs::write(folder.path().join("requirement.txt"), "changed").expect("changed requirement");
    let second = OpenSpecCatalog::read_document_with_paths(
        &TestCommandExecutor,
        folder.path(),
        "area/checkout/spec",
        Path::new("/bin/sh"),
        &cli,
    )
    .expect("second read");

    assert_eq!(second.requirements[0].content, "changed");
}

#[cfg(unix)]
#[test]
fn single_document_read_rejects_a_target_changed_during_projection() {
    let folder = tempfile::tempdir().expect("temp folder");
    let spec = folder.path().join("openspec/specs/area/checkout/spec.md");
    fs::create_dir_all(spec.parent().expect("spec parent")).expect("specs");
    fs::write(&spec, "# Checkout\noriginal\n").expect("spec");
    let cli = folder.path().join("fake-openspec.sh");
    fs::write(
        &cli,
        r#####"#!/bin/sh
printf '# Checkout\nchanged\n' > openspec/specs/area/checkout/spec.md
printf '{"id":"area/checkout","title":"area/checkout","requirementCount":0,"requirements":[],"root":{"path":"%s"}}\n' "$(pwd)"
"#####,
    )
    .expect("fake CLI");

    let error = OpenSpecCatalog::read_document_with_paths(
        &TestCommandExecutor,
        folder.path(),
        "area/checkout/spec",
        Path::new("/bin/sh"),
        &cli,
    )
    .expect_err("changed Spec must not publish the command result");

    assert!(
        error.to_string().contains("changed during projection"),
        "{error}"
    );
}

#[cfg(unix)]
#[test]
fn single_document_read_failure_keeps_other_documents_readable() {
    let folder = tempfile::tempdir().expect("temp folder");
    for capability in ["area/broken", "area/healthy"] {
        let spec = folder
            .path()
            .join(format!("openspec/specs/{capability}/spec.md"));
        fs::create_dir_all(spec.parent().expect("spec parent")).expect("specs");
        fs::write(&spec, format!("# {capability}\n")).expect("spec");
    }
    let cli = folder.path().join("fake-openspec.sh");
    fs::write(
        &cli,
        r#####"#!/bin/sh
if [ "$2" = "area/broken" ]; then
  exit 1
fi
printf '{"id":"area/healthy","title":"area/healthy","requirementCount":0,"requirements":[],"root":{"path":"%s"}}\n' "$(pwd)"
"#####,
    )
    .expect("fake CLI");

    let failure = OpenSpecCatalog::read_document_with_paths(
        &TestCommandExecutor,
        folder.path(),
        "area/broken/spec",
        Path::new("/bin/sh"),
        &cli,
    )
    .expect_err("failed projection must be reported");
    assert!(
        failure.to_string().contains("show exited with"),
        "{failure}"
    );

    let healthy = OpenSpecCatalog::read_document_with_paths(
        &TestCommandExecutor,
        folder.path(),
        "area/healthy/spec",
        Path::new("/bin/sh"),
        &cli,
    )
    .expect("other document remains readable");
    assert_eq!(healthy.key, "area/healthy/spec");
}

#[test]
fn semantic_fingerprint_stays_compatible_without_exposing_requirement_keys() {
    use sha2::Digest;

    let catalog = OpenSpecCatalog {
        cli_available: true,
        cli_version: Some("1.10.0".into()),
        specs_root: PathBuf::from("openspec/specs"),
        specs: vec![SemanticDocument {
            path: PathBuf::from("openspec/specs/checkout.md"),
            key: "checkout".into(),
            title: "Checkout".into(),
            fingerprint: "sha256:document".into(),
            requirements: vec![SemanticRequirement {
                title: "Payment".into(),
                content: "The system SHALL accept payment.".into(),
                scenarios: vec![SemanticScenario {
                    title: "Card".into(),
                    content: "- **WHEN** paid\n- **THEN** accepted".into(),
                }],
            }],
            raw_source: String::new(),
        }],
    };
    let historical_json = br#"[{"path":"openspec/specs/checkout.md","key":"checkout","title":"Checkout","fingerprint":"sha256:document","requirements":[{"key":"checkout#payment","title":"Payment","scenarioCount":1}]}]"#;
    let expected = format!("sha256:{:x}", sha2::Sha256::digest(historical_json));

    assert_eq!(catalog.semantic_fingerprint(), expected);
}

#[test]
fn physical_fingerprint_can_compare_equivalent_checkout_roots() {
    let first = tempfile::tempdir().expect("first checkout");
    let second = tempfile::tempdir().expect("second checkout");
    for checkout in [first.path(), second.path()] {
        let specs = checkout.join("openspec/specs");
        fs::create_dir_all(&specs).expect("specs");
        fs::create_dir_all(specs.join("checkout")).expect("checkout spec directory");
        fs::write(
            specs.join("checkout/spec.md"),
            "# Checkout\n\n## Requirements\n\n### Requirement: Pay\nThe system SHALL pay.\n",
        )
        .expect("spec");
    }

    let first_catalog = OpenSpecCatalog::read_baseline(first.path()).expect("first catalog");
    let second_catalog = OpenSpecCatalog::read_baseline(second.path()).expect("second catalog");

    assert_ne!(
        first_catalog.physical_fingerprint(),
        second_catalog.physical_fingerprint(),
        "the historical digest remains rooted at its checkout"
    );
    assert_eq!(
        first_catalog.physical_fingerprint(),
        second_catalog.physical_fingerprint_with_specs_root(&first_catalog.specs_root),
    );

    fs::write(
        second.path().join("openspec/specs/checkout/spec.md"),
        "# Checkout\n\n## Requirements\n\n### Requirement: Pay\nThe system SHALL reject payment.\n",
    )
    .expect("changed spec");
    let changed_catalog = OpenSpecCatalog::read_baseline(second.path()).expect("changed catalog");
    assert_ne!(
        first_catalog.physical_fingerprint(),
        changed_catalog.physical_fingerprint_with_specs_root(&first_catalog.specs_root),
        "content drift must remain visible after path normalization"
    );
}

#[test]
fn unavailable_project_is_not_silently_empty() {
    let folder = tempfile::tempdir().expect("temp folder");
    let missing = folder.path().join("gone");
    let result = OpenSpecCatalog::read_baseline(&missing);
    assert!(matches!(result, Err(OpenSpecError::SourceMissing(_))));
}

#[test]
fn existing_openspec_is_reported_without_claiming_ownership() {
    let folder = tempfile::tempdir().expect("temp folder");
    let openspec = folder.path().join("openspec");
    fs::create_dir_all(&openspec).expect("openspec");
    fs::write(openspec.join("README.md"), "external").expect("external file");

    let result = init_project_with_paths(
        &TestCommandExecutor,
        folder.path(),
        Path::new("/missing-node"),
        Path::new("/missing-openspec-cli"),
        None,
    )
    .expect("existing OpenSpec should be a fact, not a failure");
    assert!(!result.initialized);
    assert!(result.already_present);
    assert!(result.files.is_empty());
}

#[test]
fn parses_official_validation_result_and_issues() {
    let envelope: OpenSpecValidationEnvelope = serde_json::from_str(
        r#"{
                "items": [{
                    "id": "demo-change",
                    "type": "change",
                    "valid": false,
                    "issues": [{
                        "level": "ERROR",
                        "path": "file",
                        "message": "Change must have at least one delta."
                    }],
                    "durationMs": 2
                }],
                "summary": {"totals": {"items": 1, "passed": 0, "failed": 1}},
                "version": "1.0"
            }"#,
    )
    .expect("official validation JSON");
    let item = envelope.items.into_iter().next().expect("item");
    assert_eq!(item.id, "demo-change");
    assert_eq!(item.item_type, "change");
    assert!(!item.valid);
    assert_eq!(item.issues[0].level, "ERROR");
    assert_eq!(item.issues[0].path, "file");
}

#[cfg(unix)]
#[test]
fn official_validation_failure_is_not_treated_as_transport_failure() {
    let folder = tempfile::tempdir().expect("temp folder");
    let worktree = folder.path().join("worktree");
    fs::create_dir_all(&worktree).expect("worktree");
    let cli = folder.path().join("fake-openspec.sh");
    fs::write(
            &cli,
            "#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then printf '1.10.0\\n'; exit 0; fi\nif [ \"$1\" = \"validate\" ]; then printf '{\"items\":[{\"id\":\"demo-change\",\"type\":\"change\",\"valid\":false,\"issues\":[{\"level\":\"ERROR\",\"path\":\"file\",\"message\":\"invalid\"}]}],\"root\":{\"path\":\"%s\"},\"version\":\"1.0\"}\\n' \"$(pwd)\"; exit 1; fi\nexit 1\n",
        )
        .expect("fake cli");

    let result = validate_openspec_change_with_paths(
        &TestCommandExecutor,
        &worktree,
        Path::new("/bin/sh"),
        &cli,
        "demo-change",
    )
    .expect("structured validation result");
    assert!(!result.valid);
    assert_eq!(result.name, "demo-change");
    assert_eq!(result.issues[0].message, "invalid");
    assert_eq!(result.cli_version.as_deref(), Some("explicit"));
}

#[cfg(unix)]
#[test]
fn official_change_json_projects_requirements_from_multiple_specs() {
    let folder = tempfile::tempdir().expect("temp folder");
    let worktree = folder.path().join("worktree");
    fs::create_dir_all(&worktree).expect("worktree");
    let cli = folder.path().join("fake-openspec.sh");
    fs::write(
            &cli,
            r#"#!/bin/sh
if [ "$1" = "show" ]; then
  printf '{"id":"multi-spec-change","title":"Multi spec","deltaCount":2,"deltas":[{"spec":"board-layout","operation":"ADDED","requirements":[{"name":"Desktop width","text":"Stages have a fixed desktop width.","scenarios":[{"name":"Narrow board","rawText":"- **WHEN** the board is narrow\\n- **THEN** it scrolls horizontally"}]}]},{"spec":"mobile-layout","operation":"MODIFIED","requirement":{"name":"Single column","text":"Mobile remains a single column.","scenarios":[{"name":"Narrow viewport","rawText":"- **WHEN** width is 760px or less\\n- **THEN** stages fill the column"}]}}],"root":{"path":"%s","source":"nearest"}}\n' "$(pwd)"
  exit 0
fi
exit 1
"#,
        )
        .expect("fake cli");

    let requirements = inspect_openspec_change_requirements_with_paths(
        &TestCommandExecutor,
        &worktree,
        Path::new("/bin/sh"),
        &cli,
        "multi-spec-change",
    )
    .expect("official requirements");

    assert_eq!(requirements.len(), 2);
    assert_eq!(requirements[0].spec, "board-layout");
    assert_eq!(requirements[0].name, "Desktop width");
    assert_eq!(requirements[0].operation, OpenSpecDeltaOperation::Added);
    assert_eq!(requirements[0].scenarios.len(), 1);
    assert_eq!(requirements[0].scenarios[0].name, "Narrow board");
    assert_eq!(requirements[1].spec, "mobile-layout");
    assert_eq!(requirements[1].name, "Single column");
    assert_eq!(requirements[1].operation, OpenSpecDeltaOperation::Modified);
    assert_eq!(requirements[1].content, "Mobile remains a single column.");
}

#[cfg(unix)]
#[test]
fn forwards_the_current_artifact_graph_and_instructions_without_parsing_templates() {
    let folder = tempfile::tempdir().expect("temp folder");
    let worktree = folder.path().join("worktree");
    fs::create_dir_all(&worktree).expect("worktree");
    let cli = folder.path().join("fake-openspec.sh");
    fs::write(
            &cli,
            "#!/bin/sh\nif [ \"$1\" = \"status\" ]; then printf '{\"changeName\":\"localized-review\",\"artifacts\":[{\"id\":\"proposal\"},{\"id\":\"custom-review\"}],\"root\":{\"path\":\"%s\"}}' \"$(pwd)\"; exit 0; fi\nif [ \"$1\" = \"instructions\" ]; then printf '{\"artifactId\":\"%s\",\"changeName\":\"localized-review\",\"template\":\"## Machine Key\",\"root\":{\"path\":\"%s\"}}' \"$2\" \"$(pwd)\"; exit 0; fi\nexit 1\n",
        )
        .expect("fake cli");

    let result = inspect_openspec_change_instructions_with_paths(
        &TestCommandExecutor,
        &worktree,
        Path::new("/bin/sh"),
        &cli,
        "localized-review",
    )
    .expect("instruction envelope");

    assert_eq!(result["status"]["artifacts"].as_array().unwrap().len(), 2);
    assert_eq!(
        result["instructions"]["proposal"]["template"],
        "## Machine Key"
    );
    assert_eq!(
        result["instructions"]["custom-review"]["artifactId"],
        "custom-review"
    );
}

#[cfg(unix)]
#[test]
fn creates_prospective_change_inside_the_managed_worktree() {
    let folder = tempfile::tempdir().expect("temp folder");
    let worktree = folder.path().join("worktree");
    fs::create_dir_all(&worktree).expect("worktree");
    let cli = folder.path().join("openspec/package/bin/fake-openspec.js");
    let schema = folder.path().join("openspec/package/schemas/spec-driven");
    fs::create_dir_all(&schema).expect("schema");
    fs::write(
        schema.join("schema.yaml"),
        "name: spec-driven\nversion: 1\n",
    )
    .expect("schema yaml");
    fs::create_dir_all(schema.join("templates")).expect("templates");
    for template in ["proposal.md", "spec.md", "design.md", "tasks.md"] {
        fs::write(schema.join("templates").join(template), "fixture").expect("template");
    }
    fs::create_dir_all(cli.parent().unwrap()).expect("cli parent");
    fs::write(
            &cli,
            "#!/bin/sh\nschema_dir=$(cd \"$(dirname \"$0\")/../schemas/spec-driven\" && pwd)\nif [ \"$1\" = \"schema\" ] && [ \"$2\" = \"which\" ]; then printf '{\"name\":\"spec-driven\",\"source\":\"package\",\"path\":\"%s\",\"shadows\":[]}\\n' \"$schema_dir\"; exit 0; fi\nif [ \"$1\" = \"schema\" ] && [ \"$2\" = \"validate\" ]; then printf '{\"valid\":true,\"issues\":[]}\\n'; exit 0; fi\nif [ \"$1\" = \"new\" ] && [ \"$2\" = \"change\" ]; then mkdir -p \"openspec/changes/$3\"; printf 'schema: spec-driven\\ncreated: 2026-08-06\\ngoal: %s\\n' \"$7\" > \"openspec/changes/$3/.openspec.yaml\"; printf '# %s\\n\\n%s\\n' \"$3\" \"$5\" > \"openspec/changes/$3/README.md\"; printf '{\"change\":{\"id\":\"%s\",\"path\":\"%s/openspec/changes/%s\",\"schema\":\"spec-driven\"},\"root\":{\"path\":\"%s\",\"source\":\"nearest\"}}\\n' \"$3\" \"$PWD\" \"$3\" \"$PWD\"; exit 0; fi\nexit 1\n",
        )
        .expect("fake cli");

    let result = create_openspec_change_with_paths(
        &TestCommandExecutor,
        &worktree,
        Path::new("/bin/sh"),
        &cli,
        "add-payment",
        "Add payment",
        "Collect payment safely",
    )
    .expect("create change");
    assert_eq!(result.name, "add-payment");
    assert_eq!(result.path, worktree.join("openspec/changes/add-payment"));
    assert_eq!(result.schema, "spec-driven");
    assert!(result.path.join(".openspec.yaml").is_file());
    let retry = create_openspec_change_with_paths(
        &TestCommandExecutor,
        &worktree,
        Path::new("/bin/sh"),
        &cli,
        "add-payment",
        "Add payment",
        "Collect payment safely",
    )
    .expect("idempotent retry");
    assert_eq!(retry.path, result.path);
}

#[cfg(unix)]
#[test]
fn nested_managed_worktree_anchors_change_creation_before_parent_openspec_root() {
    let folder = tempfile::tempdir().expect("temp folder");
    let parent_changes = folder.path().join("openspec/changes");
    fs::create_dir_all(&parent_changes).expect("parent OpenSpec root");
    fs::write(
        folder.path().join("openspec/config.yaml"),
        "schema: spec-driven\n",
    )
    .expect("parent OpenSpec config");
    let worktree = folder.path().join(".sdable/worktree/definition-change");
    fs::create_dir_all(&worktree).expect("nested worktree");
    let cli = folder
        .path()
        .join("openspec/package/bin/fake-nearest-root-openspec.sh");
    let schema = folder.path().join("openspec/package/schemas/spec-driven");
    fs::create_dir_all(&schema).expect("schema");
    fs::write(
        schema.join("schema.yaml"),
        "name: spec-driven\nversion: 1\n",
    )
    .expect("schema yaml");
    fs::create_dir_all(schema.join("templates")).expect("templates");
    for template in ["proposal.md", "spec.md", "design.md", "tasks.md"] {
        fs::write(schema.join("templates").join(template), "fixture").expect("template");
    }
    fs::create_dir_all(cli.parent().unwrap()).expect("cli parent");
    fs::write(
            &cli,
            "#!/bin/sh\nschema_dir=$(cd \"$(dirname \"$0\")/../schemas/spec-driven\" && pwd)\nif [ \"$1\" = \"schema\" ] && [ \"$2\" = \"which\" ]; then printf '{\"name\":\"spec-driven\",\"source\":\"package\",\"path\":\"%s\",\"shadows\":[]}\\n' \"$schema_dir\"; exit 0; fi\nif [ \"$1\" = \"schema\" ] && [ \"$2\" = \"validate\" ]; then printf '{\"valid\":true,\"issues\":[]}\\n'; exit 0; fi\nif [ \"$1\" = \"new\" ] && [ \"$2\" = \"change\" ]; then root=\"$PWD\"; while [ ! -d \"$root/openspec/changes\" ] && [ \"$root\" != \"/\" ]; do root=${root%/*}; done; mkdir -p \"$root/openspec/changes/$3\"; printf 'schema: spec-driven\\ncreated: 2026-08-12\\ngoal: %s\\n' \"$7\" > \"$root/openspec/changes/$3/.openspec.yaml\"; printf '# %s\\n\\n%s\\n' \"$3\" \"$5\" > \"$root/openspec/changes/$3/README.md\"; printf '{\"change\":{\"id\":\"%s\",\"path\":\"%s/openspec/changes/%s\",\"schema\":\"spec-driven\"},\"root\":{\"path\":\"%s\",\"source\":\"nearest\"}}\\n' \"$3\" \"$root\" \"$3\" \"$root\"; exit 0; fi\nexit 1\n",
        )
        .expect("fake CLI");

    let result = create_openspec_change_with_paths(
        &TestCommandExecutor,
        &worktree,
        Path::new("/bin/sh"),
        &cli,
        "nested-change",
        "Nested change",
        "Keep writes in the managed worktree",
    )
    .expect("create nested change");

    assert_eq!(result.path, worktree.join("openspec/changes/nested-change"));
    assert!(!parent_changes.join("nested-change").exists());
}

#[cfg(unix)]
#[test]
fn archives_change_from_official_json_result() {
    let folder = tempfile::tempdir().expect("temp folder");
    let worktree = folder.path().join("worktree");
    let active = worktree.join("openspec/changes/archive-me");
    fs::create_dir_all(&active).expect("active change");
    fs::write(active.join("README.md"), "# Archive me\n").expect("artifact");
    let cli = folder.path().join("fake-openspec.js");
    fs::write(
            &cli,
            "#!/bin/sh\nif [ \"$1\" = \"status\" ]; then printf '{\"changeName\":\"archive-me\",\"artifacts\":[],\"root\":{\"path\":\"%s\"}}' \"$PWD\"; exit 0; fi\nif [ \"$1\" = \"archive\" ]; then archive=\"2026-08-06-$2\"; mkdir -p \"openspec/changes/archive/$archive\"; mv \"openspec/changes/$2\"/* \"openspec/changes/archive/$archive/\"; rmdir \"openspec/changes/$2\"; printf '{\"archive\":{\"change\":\"%s\",\"archivedAs\":\"%s\",\"path\":\"%s/openspec/changes/archive/%s\",\"specsUpdated\":false},\"root\":{\"path\":\"%s\"}}\\n' \"$2\" \"$archive\" \"$PWD\" \"$archive\" \"$PWD\"; exit 0; fi\nexit 1\n",
        )
        .expect("fake cli");

    let result = archive_openspec_change_with_paths(
        &TestCommandExecutor,
        &worktree,
        Path::new("/bin/sh"),
        &cli,
        "archive-me",
    )
    .expect("archive change");
    assert_eq!(result.name, "archive-me");
    assert_eq!(result.archive_name, "2026-08-06-archive-me");
    assert!(!result.already_archived);
    assert!(result.path.is_dir());
    assert!(!worktree.join("openspec/changes/archive-me").exists());
}

#[cfg(unix)]
#[test]
fn archive_rejects_a_result_root_that_differs_from_the_worktree() {
    let folder = tempfile::tempdir().expect("temp folder");
    let worktree = folder.path().join("worktree");
    let active = worktree.join("openspec/changes/archive-root-check");
    fs::create_dir_all(&active).expect("active change");
    let cli = folder.path().join("archive-root.js");
    fs::write(
        &cli,
        format!(
            "#!/bin/sh\nif [ \"$1\" = \"status\" ]; then printf '{{\"changeName\":\"archive-root-check\",\"artifacts\":[],\"root\":{{\"path\":\"%s\"}}}}' \"$PWD\"; exit 0; fi\nif [ \"$1\" = \"archive\" ]; then printf '{{\"archive\":{{\"change\":\"archive-root-check\",\"archivedAs\":\"2026-08-06-archive-root-check\",\"path\":\"/tmp/not-created\",\"specsUpdated\":false}},\"root\":{{\"path\":\"%s\"}}}}\\n' \"{}\"; exit 0; fi\nexit 1\n",
            folder.path().display()
        ),
    )
    .expect("fake CLI");

    let error = archive_openspec_change_with_paths(
        &TestCommandExecutor,
        &worktree,
        Path::new("/bin/sh"),
        &cli,
        "archive-root-check",
    )
    .expect_err("archive root must match the worktree");

    assert!(
        error.to_string().contains("different project root"),
        "{error}"
    );
    assert!(active.is_dir());
}

#[cfg(unix)]
#[test]
fn init_context_rejects_a_nearest_ancestor_root() {
    let folder = tempfile::tempdir().expect("temp folder");
    let parent = folder.path().join("parent");
    let child = parent.join("nested");
    fs::create_dir_all(parent.join("openspec")).expect("parent OpenSpec root");
    fs::create_dir_all(&child).expect("nested project");
    let cli = folder.path().join("fake-context.js");
    fs::write(
        &cli,
        format!(
            "#!/bin/sh\nprintf '{{\"root\":{{\"path\":\"{}\",\"source\":\"nearest\"}},\"members\":[],\"status\":[]}}\\n'\n",
            parent.display()
        ),
    )
    .expect("fake CLI");
    let gateway =
        gateway::OpenSpecGateway::from_paths(Path::new("/bin/sh"), &cli).expect("gateway");

    let error = filesystem::verify_init_target_root(&TestCommandExecutor, &child, &gateway)
        .expect_err("ancestor root must not be accepted");
    assert!(
        error.to_string().contains("different project root"),
        "{error}"
    );
}

#[cfg(unix)]
#[test]
fn init_forwards_chinese_only_when_requested() {
    let chinese = tempfile::tempdir().expect("Chinese temp folder");
    fs::create_dir(chinese.path().join(".git")).expect("git marker");
    crate::ProjectRegistry::default()
        .prepare_and_register_fixture(chinese.path(), &chinese.path().join("managed"), true, true)
        .expect("register Chinese project");
    let cli = chinese.path().join("fake-openspec.js");
    fs::write(
            &cli,
            "#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then printf '1.10.0\\n'; exit 0; fi\nprintf '%s\\n' \"$*\" > init-args.txt\nmkdir -p openspec/specs\nprintf '# Seed\\n' > openspec/specs/seed.md\n",
        )
        .expect("fake cli");

    init_project_with_paths(
        &TestCommandExecutor,
        chinese.path(),
        Path::new("/bin/sh"),
        &cli,
        Some("Chinese"),
    )
    .expect("init");

    let arguments = fs::read_to_string(chinese.path().join("init-args.txt")).expect("args");
    assert!(arguments.contains("--language Chinese"));

    let english = tempfile::tempdir().expect("English temp folder");
    fs::create_dir(english.path().join(".git")).expect("git marker");
    crate::ProjectRegistry::default()
        .prepare_and_register_fixture(english.path(), &english.path().join("managed"), true, true)
        .expect("register English project");
    let english_cli = english.path().join("fake-openspec.js");
    fs::copy(&cli, &english_cli).expect("copy fake cli");
    init_project_with_paths(
        &TestCommandExecutor,
        english.path(),
        Path::new("/bin/sh"),
        &english_cli,
        None,
    )
    .expect("init");
    let arguments = fs::read_to_string(english.path().join("init-args.txt")).expect("args");
    assert!(!arguments.contains("--language"));
}

#[cfg(unix)]
#[test]
fn init_records_owned_files_and_uninstall_removes_only_unchanged_files() {
    let folder = tempfile::tempdir().expect("temp folder");
    fs::create_dir(folder.path().join(".git")).expect("git marker");
    let management = folder.path().join("managed");
    let mut registry = crate::ProjectRegistry::default();
    registry
        .prepare_and_register_fixture(folder.path(), &management, true, true)
        .expect("register");

    let cli = folder.path().join("fake-openspec.js");
    fs::write(
            &cli,
            "#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then printf '1.5.0\\n'; exit 0; fi\nmkdir -p openspec/specs\nprintf '# Seed\\n' > openspec/specs/seed.md\n",
        )
        .expect("fake cli");

    let result = init_project_with_paths(
        &TestCommandExecutor,
        folder.path(),
        Path::new("/bin/sh"),
        &cli,
        None,
    )
    .expect("init");
    assert!(result.initialized);
    assert_eq!(result.cli_version.as_deref(), Some("explicit"));
    assert_eq!(result.files, vec![PathBuf::from("openspec/specs/seed.md")]);

    let manifest = crate::load_sdable_manifest(folder.path()).expect("manifest");
    assert!(manifest.open_spec.is_some());
    let uninstall = uninstall_project(folder.path()).expect("uninstall");
    assert_eq!(
        uninstall.removed_files,
        vec![PathBuf::from("openspec/specs/seed.md")]
    );
    assert!(!folder.path().join("openspec").exists());
    assert!(
        crate::load_sdable_manifest(folder.path())
            .expect("manifest after uninstall")
            .open_spec
            .is_none()
    );
}

#[cfg(unix)]
#[test]
fn manifest_lease_conflict_stops_open_spec_effects_before_files_change() {
    let folder = tempfile::tempdir().unwrap();
    fs::create_dir(folder.path().join(".git")).unwrap();
    let mut registry = crate::ProjectRegistry::default();
    registry
        .prepare_and_register_fixture(folder.path(), &folder.path().join("managed"), true, true)
        .unwrap();
    let manifest_path = folder.path().join(".sdable/manifest.json");
    let original = fs::read(&manifest_path).unwrap();
    let cli = folder.path().join("fake-openspec.js");
    fs::write(
        &cli,
        "#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then printf '1.5.0\\n'; exit 0; fi\nmkdir -p openspec/specs\nprintf '# New\\n' > openspec/specs/new.md\n",
    )
    .unwrap();
    let lease = crate::project::lease_sdable_manifest(folder.path()).unwrap();
    let rejected = init_project_with_paths(
        &TestCommandExecutor,
        folder.path(),
        Path::new("/bin/sh"),
        &cli,
        None,
    );
    let rejected = rejected.unwrap_err();
    assert!(matches!(
        rejected.root_failure(),
        OpenSpecRuntimeError::Manifest(_)
    ));
    let source = crate::error::ErrorInput::source(rejected);
    assert!(matches!(
        source
            .find_source::<crate::project::RegistryError>()
            .unwrap()
            .root_failure(),
        crate::project::RegistryError::ProjectControlBusy(_)
    ));
    assert!(!folder.path().join("openspec/specs/new.md").exists());
    assert_eq!(fs::read(&manifest_path).unwrap(), original);
    drop(lease);

    init_project_with_paths(
        &TestCommandExecutor,
        folder.path(),
        Path::new("/bin/sh"),
        &cli,
        None,
    )
    .unwrap();
    let owned_file = folder.path().join("openspec/specs/new.md");
    let owned = fs::read(&owned_file).unwrap();
    let manifest_before_remove = fs::read(&manifest_path).unwrap();
    let lease = crate::project::lease_sdable_manifest(folder.path()).unwrap();
    let rejected = uninstall_project(folder.path());
    let rejected = rejected.unwrap_err();
    assert!(matches!(
        rejected.root_failure(),
        OpenSpecRuntimeError::Manifest(_)
    ));
    let source = crate::error::ErrorInput::source(rejected);
    assert!(matches!(
        source
            .find_source::<crate::project::RegistryError>()
            .unwrap()
            .root_failure(),
        crate::project::RegistryError::ProjectControlBusy(_)
    ));
    assert_eq!(fs::read(&owned_file).unwrap(), owned);
    assert_eq!(fs::read(&manifest_path).unwrap(), manifest_before_remove);
    drop(lease);
    uninstall_project(folder.path()).unwrap();
    assert!(!owned_file.exists());
}

#[cfg(unix)]
#[test]
fn uninstall_refuses_user_modified_owned_files() {
    let folder = tempfile::tempdir().expect("temp folder");
    fs::create_dir(folder.path().join(".git")).expect("git marker");
    let management = folder.path().join("managed");
    let mut registry = crate::ProjectRegistry::default();
    registry
        .prepare_and_register_fixture(folder.path(), &management, true, true)
        .expect("register");

    let cli = folder.path().join("fake-openspec.js");
    fs::write(
            &cli,
            "#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then printf '1.5.0\\n'; exit 0; fi\nmkdir -p openspec/specs\nprintf '# Seed\\n' > openspec/specs/seed.md\n",
        )
        .expect("fake cli");
    init_project_with_paths(
        &TestCommandExecutor,
        folder.path(),
        Path::new("/bin/sh"),
        &cli,
        None,
    )
    .expect("init");
    fs::write(
        folder.path().join("openspec/specs/seed.md"),
        "# Human edit\n",
    )
    .expect("edit");

    let result = uninstall_project(folder.path());
    assert!(matches!(
        result,
        Err(OpenSpecRuntimeError::UserModified(path))
            if path.ends_with("openspec/specs/seed.md")
    ));
    assert!(folder.path().join("openspec/specs/seed.md").exists());
}

#[cfg(test)]
#[path = "node_runtime_tests.rs"]
mod node_runtime_tests;
