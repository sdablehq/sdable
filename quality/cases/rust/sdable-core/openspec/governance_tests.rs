#![cfg(test)]
use super::governance::PURE_OPEN_SPEC_SCHEMA;
use super::*;
use crate::node_runtime::TestCommandExecutor;

fn write_schema_fixture(root: &std::path::Path, name: &str) {
    fs::create_dir_all(root.join("templates")).expect("templates");
    fs::write(
        root.join("schema.yaml"),
        format!(
            "name: {name}\nversion: 2\ndescription: Project schema fixture\nartifacts:\n  - id: proposal\n    generates: proposal.md\n    description: Proposal\n    template: proposal.md\n    requires: []\n  - id: specs\n    generates: \"specs/**/*.md\"\n    description: Specs\n    template: spec.md\n    requires: [proposal]\n  - id: design\n    generates: design.md\n    description: Design\n    template: design.md\n    requires: [proposal]\n  - id: tasks\n    generates: tasks.md\n    description: Tasks\n    template: tasks.md\n    requires: [specs, design]\napply:\n  requires: [tasks]\n  tracks: tasks.md\n"
        ),
    )
    .expect("schema yaml");
    for template in ["proposal.md", "spec.md", "design.md", "tasks.md"] {
        fs::write(root.join("templates").join(template), "fixture").expect("template");
    }
}

fn managed_node() -> std::path::PathBuf {
    let node = std::process::Command::new("/bin/sh")
        .args(["-c", "command -v node"])
        .output()
        .expect("find node");
    assert!(node.status.success());
    std::path::PathBuf::from(String::from_utf8(node.stdout).unwrap().trim())
}

fn write_local_declarations(root: &Path) -> std::path::PathBuf {
    let specs = root.join("openspec/specs");
    for id in ["store", "catalog"] {
        fs::create_dir_all(specs.join(id)).unwrap();
        fs::write(
            specs.join(id).join("context.yaml"),
            format!("name: {id}\nowns: {id} responsibilities\nboundary: explicit contracts\n"),
        )
        .unwrap();
    }
    let catalog = specs.join("catalog/context.yaml");
    fs::write(
        &catalog,
        "name: Catalog\nowns: read records\nboundary: read-only\noutgoing: [{to: store, contract: record read}]\n",
    )
    .unwrap();
    catalog
}

#[cfg(unix)]
#[test]
fn formal_v1_pins_exact_material_validates_context_and_recovers_archive() {
    let repository = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let resources = repository.join("apps/desktop/.runtime");
    let node = managed_node();
    let root = tempfile::tempdir().expect("project root");
    let source = root.path().join("project");
    std::fs::create_dir(&source).unwrap();
    let project =
        crate::project::fixture::prepare_project_fixture(&source, root.path(), true, true)
            .expect("prepare project");

    let initialized = init_project(
        &TestCommandExecutor,
        &project.source_path,
        &resources,
        Some(&node),
        None,
    )
    .expect("initialize");
    assert!(initialized.initialized);
    let local = write_local_declarations(&project.source_path);
    let declaration = fs::read_to_string(&local).unwrap();
    let shadow = project
        .source_path
        .join("openspec/schemas/sdable-schema-v1");
    write_schema_fixture(&shadow, SDABLE_SCHEMA_NAME);
    resolve_schema(
        &TestCommandExecutor,
        &project.source_path,
        &resources,
        Some(&node),
        SDABLE_SCHEMA_NAME,
    )
    .expect_err("project-local reserved schema must shadow fail closed");
    fs::remove_dir_all(&shadow).unwrap();
    let selected = select_project_schema(
        &TestCommandExecutor,
        &project.source_path,
        &resources,
        Some(&node),
        SDABLE_SCHEMA_NAME,
    )
    .expect("select schema");
    assert_eq!(selected.identity().source, "package");
    assert_eq!(selected.schema(), SDABLE_SCHEMA_NAME);
    assert_eq!(selected.identity().version, 1);
    assert!(selected.uses_local_context());
    let model = selected.identity().model.as_ref().expect("formal model");
    assert_eq!(model.name, CONTEXT_GOVERNANCE_MODEL_NAME);
    assert_eq!(model.version, 1);
    let projection = inspect_local_context_map(&project.source_path).unwrap();
    assert_eq!(projection.contexts["catalog"].owns, "read records");
    assert_eq!(projection.contexts["catalog"].outgoing[0].to, "store");
    assert_eq!(
        projection.contexts["catalog"].outgoing[0].contract,
        "record read"
    );

    let change = create_openspec_change(
        &TestCommandExecutor,
        &project.source_path,
        &resources,
        Some(&node),
        "governed-change",
        "Governed change",
        "Pin the exact schema",
    )
    .expect("create governed change");
    let pin = change.path.join(".sdable-governance.yaml");
    assert!(pin.is_file());
    let valid_pin = fs::read(&pin).unwrap();
    fs::remove_file(&pin).unwrap();
    create_openspec_change(
        &TestCommandExecutor,
        &project.source_path,
        &resources,
        Some(&node),
        "governed-change",
        "Governed change",
        "Pin the exact schema",
    )
    .expect_err("create must not adopt existing material without a pin");
    assert!(!pin.exists());
    fs::write(&pin, &valid_pin).unwrap();
    assert!(
        change_governance_binding_digest(&project.source_path, &change.path)
            .unwrap()
            .is_some()
    );
    let pinned = verify_change_governance(
        &TestCommandExecutor,
        &project.source_path,
        &resources,
        Some(&node),
        "governed-change",
    )
    .expect("read the exact new binding");
    assert_eq!(selected.identity(), pinned.identity());

    for (field, digest) in [
        (
            "schema",
            "sha256:ca1186489e99ab5f039a4970cff0a39802d463399a8a3b95b86f474b6cbe70f7",
        ),
        (
            "model",
            "sha256:0000000000000000000000000000000000000000000000000000000000000000",
        ),
    ] {
        let mut binding: serde_yaml::Value = serde_yaml::from_slice(&valid_pin).unwrap();
        assert_ne!(binding[field]["digest"].as_str(), Some(digest));
        binding[field]["digest"] = serde_yaml::Value::String(digest.into());
        let mismatched_pin = serde_yaml::to_string(&binding).unwrap();
        fs::write(&pin, &mismatched_pin).unwrap();

        let error = inspect_openspec_change_instructions(
            &TestCommandExecutor,
            &project.source_path,
            &resources,
            Some(&node),
            "governed-change",
        )
        .expect_err("same-name schema with a different pinned digest must fail");
        assert!(matches!(
            error.root_failure(),
            OpenSpecRuntimeError::Governance(_)
        ));
        assert_eq!(fs::read_to_string(&pin).unwrap(), mismatched_pin);
    }

    fs::write(&pin, &valid_pin).unwrap();
    fs::write(
        change.path.join("proposal.md"),
        "## Why\n\nRead stored records from the catalog.\n\n## What Changes\n\nAdd a record reader.\n",
    )
    .unwrap();
    let instructions = inspect_openspec_change_instructions(
        &TestCommandExecutor,
        &project.source_path,
        &resources,
        Some(&node),
        "governed-change",
    )
    .expect("formal schema instructions");
    let artifacts = instructions["instructions"].as_object().unwrap();
    assert_eq!(
        artifacts.keys().map(String::as_str).collect::<Vec<_>>(),
        ["design", "proposal", "specs", "tasks"]
    );
    let delta = change.path.join("specs/catalog/read");
    fs::create_dir_all(&delta).unwrap();
    fs::write(
        delta.join("spec.md"),
        "## ADDED Requirements\n\n### Requirement: Read records\n\nThe catalog SHALL read records.\n\n#### Scenario: A record exists\n\n- **WHEN** a record exists\n- **THEN** the catalog returns the record\n",
    )
    .unwrap();
    fs::remove_file(project.sdable_path.join("manifest.json")).unwrap();
    fs::write(&local, declaration.replace("to: store", "to: missing")).unwrap();
    let error = validate_openspec_change_strict(
        &TestCommandExecutor,
        &project.source_path,
        &resources,
        Some(&node),
        "governed-change",
    )
    .expect_err("invalid candidate must fail governance validation");
    assert!(matches!(
        error.root_failure(),
        OpenSpecRuntimeError::Context(error) if error.message.contains("catalog -> missing")
    ));
    assert!(
        archive_openspec_change(
            &TestCommandExecutor,
            &project.source_path,
            &resources,
            Some(&node),
            "governed-change",
        )
        .is_err()
    );
    assert!(change.path.is_dir());
    fs::write(&local, declaration).unwrap();
    assert!(
        validate_openspec_change_strict(
            &TestCommandExecutor,
            &project.source_path,
            &resources,
            Some(&node),
            "governed-change",
        )
        .unwrap()
        .valid
    );
    let archived = archive_openspec_change(
        &TestCommandExecutor,
        &project.source_path,
        &resources,
        Some(&node),
        "governed-change",
    )
    .expect("archive governed change");
    let archived_pin = archived.path.join(".sdable-governance.yaml");
    assert_eq!(fs::read(&archived_pin).unwrap(), valid_pin);
    assert!(archived.specs_updated);
    assert!(
        project
            .source_path
            .join("openspec/specs/catalog/read/spec.md")
            .is_file()
    );
    assert!(
        inspect_local_context_map(&project.source_path)
            .unwrap()
            .spec_keys
            .contains("catalog/read")
    );
    let archived_resolution = verify_archived_change_material(
        &TestCommandExecutor,
        &project.source_path,
        &resources,
        Some(&node),
        "governed-change",
        Some(selected.workflow().binding()),
    )
    .expect("read the exact archived binding");
    assert_eq!(archived_resolution.identity(), selected.identity());
    let recovered = archive_openspec_change(
        &TestCommandExecutor,
        &project.source_path,
        &resources,
        Some(&node),
        "governed-change",
    )
    .expect("recover already archived change");
    assert!(recovered.already_archived);
    assert_eq!(recovered.path, archived.path);
    assert!(!recovered.specs_updated);
    fs::write(
        &archived_pin,
        "schema:\n  source: package\n  version: 1\n  digest: sha256:0000000000000000000000000000000000000000000000000000000000000000\n",
    )
    .unwrap();
    archive_openspec_change(
        &TestCommandExecutor,
        &project.source_path,
        &resources,
        Some(&node),
        "governed-change",
    )
    .expect_err("tampered archived pin must fail recovery");
}

#[cfg(unix)]
#[test]
fn retired_selection_requires_explicit_formal_v1_selection() {
    let repository = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let resources = repository.join("apps/desktop/.runtime");
    let node = managed_node();
    let root = tempfile::tempdir().expect("project root");
    let source = root.path().join("project");
    std::fs::create_dir(&source).unwrap();
    let project =
        crate::project::fixture::prepare_project_fixture(&source, root.path(), true, true)
            .expect("prepare project");
    init_project(
        &TestCommandExecutor,
        &project.source_path,
        &resources,
        Some(&node),
        None,
    )
    .expect("initialize");
    let yaml = project.source_path.join("openspec/config.yaml");
    let config = project.source_path.join("openspec/config.yml");
    fs::rename(&yaml, &config).unwrap();
    let original = "schema: sdable-schema-v3\ncontext: |\n  preserve this\nrules:\n  proposal:\n    - preserve that\n";
    fs::write(&config, original).unwrap();
    assert_eq!(
        governance_selection(&project.source_path).unwrap().schema,
        "sdable-schema-v3"
    );
    let error = create_openspec_change(
        &TestCommandExecutor,
        &project.source_path,
        &resources,
        Some(&node),
        "first-schema-change",
        "First schema change",
        "Keep the first schema pin",
    )
    .expect_err("retired project selection must fail");
    assert!(
        error
            .to_string()
            .contains("sdable-schema-v3 is unavailable")
    );
    assert_eq!(fs::read_to_string(&config).unwrap(), original);
    assert!(
        !project
            .source_path
            .join("openspec/changes/first-schema-change")
            .exists()
    );
    for retired in ["sdable-schema-v2", "sdable-schema-v3"] {
        assert!(
            select_project_schema(
                &TestCommandExecutor,
                &project.source_path,
                &resources,
                Some(&node),
                retired,
            )
            .is_err()
        );
        assert_eq!(fs::read_to_string(&config).unwrap(), original);
    }
    write_local_declarations(&project.source_path);

    select_project_schema(
        &TestCommandExecutor,
        &project.source_path,
        &resources,
        Some(&node),
        SDABLE_SCHEMA_NAME,
    )
    .expect("select Sdable schema");
    let selected_config = fs::read_to_string(&config).unwrap();
    assert!(selected_config.contains("preserve this"));
    assert!(selected_config.contains("preserve that"));
    assert!(!yaml.exists());
    let first = create_openspec_change(
        &TestCommandExecutor,
        &project.source_path,
        &resources,
        Some(&node),
        "first-schema-change",
        "First schema change",
        "Keep the first schema pin",
    )
    .expect("first governed change");
    let first_pin = fs::read(first.path.join(".sdable-governance.yaml")).unwrap();

    select_project_schema(
        &TestCommandExecutor,
        &project.source_path,
        &resources,
        Some(&node),
        PURE_OPEN_SPEC_SCHEMA,
    )
    .expect("upgrade default schema");
    let second = create_openspec_change(
        &TestCommandExecutor,
        &project.source_path,
        &resources,
        Some(&node),
        "second-schema-change",
        "Second schema change",
        "Use only the upgraded default",
    )
    .expect("second governed change");

    assert_eq!(
        fs::read(first.path.join(".sdable-governance.yaml")).unwrap(),
        first_pin
    );
    assert!(
        fs::read_to_string(second.path.join(".sdable-governance.yaml"))
            .unwrap()
            .contains("schema:\n  source: package")
    );
}

#[cfg(unix)]
#[test]
fn external_project_schema_uses_exact_project_material() {
    let repository = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let resources = repository.join("apps/desktop/.runtime");
    let node = managed_node();
    let root = tempfile::tempdir().expect("project root");
    let source = root.path().join("project");
    std::fs::create_dir(&source).unwrap();
    let project =
        crate::project::fixture::prepare_project_fixture(&source, root.path(), true, true)
            .expect("prepare project");
    init_project(
        &TestCommandExecutor,
        &project.source_path,
        &resources,
        Some(&node),
        None,
    )
    .expect("initialize");
    let external = project.source_path.join("openspec/schemas/acme-schema");
    write_schema_fixture(&external, "acme-schema");
    let schema_file = external.join("schema.yaml");
    let schema = fs::read_to_string(&schema_file).unwrap();
    fs::write(
        &schema_file,
        schema.replace("tracks: tasks.md", "tracks: manual.md"),
    )
    .unwrap();
    let config = project.source_path.join("openspec/config.yaml");
    let original = "schema: spec-driven\nrules: 17\nx-extension: retain\n";
    fs::write(&config, original).unwrap();
    fs::write(
        external.join("templates/proposal-real.md"),
        "linked proposal",
    )
    .unwrap();
    fs::remove_file(external.join("templates/proposal.md")).unwrap();
    std::os::unix::fs::symlink("proposal-real.md", external.join("templates/proposal.md")).unwrap();
    let selected = select_project_schema(
        &TestCommandExecutor,
        &project.source_path,
        &resources,
        Some(&node),
        "acme-schema",
    )
    .expect("select external schema");
    assert_eq!(selected.identity().source, "project");
    assert_eq!(selected.identity().version, 2);
    assert_eq!(
        serde_yaml::from_slice::<serde_yaml::Value>(&fs::read(config).unwrap()).unwrap(),
        serde_yaml::from_str::<serde_yaml::Value>(&original.replace("spec-driven", "acme-schema"))
            .unwrap()
    );
    assert!(matches!(selected.warnings.as_slice(), [warning]
        if warning.path == "apply.tracks" && warning.message.contains("manual.md")));

    let change = create_openspec_change(
        &TestCommandExecutor,
        &project.source_path,
        &resources,
        Some(&node),
        "external-schema-change",
        "External schema change",
        "Pin Project Git material",
    )
    .expect("external governed change");
    let change_pin = change.path.join(".sdable-governance.yaml");
    let valid_pin = fs::read(&change_pin).unwrap();
    let pin = String::from_utf8(valid_pin.clone()).unwrap();
    assert!(pin.contains("source: project"));
    assert!(pin.contains("version: 2"));
    fs::write(
        external.join("templates/proposal-real.md"),
        "changed proposal",
    )
    .unwrap();
    create_openspec_change(
        &TestCommandExecutor,
        &project.source_path,
        &resources,
        Some(&node),
        "external-schema-change",
        "External schema change",
        "Pin Project Git material",
    )
    .expect_err("duplicate create must not rewrite an existing pin");
    assert_eq!(fs::read(&change_pin).unwrap(), valid_pin);
    fs::write(
        external.join("templates/proposal-real.md"),
        "linked proposal",
    )
    .unwrap();
    verify_change_governance(
        &TestCommandExecutor,
        &project.source_path,
        &resources,
        Some(&node),
        "external-schema-change",
    )
    .expect("the original Project schema again matches its exact pin");
    assert_eq!(fs::read(&change_pin).unwrap(), valid_pin);

    let legacy = project.source_path.join("openspec/changes/legacy-change");
    fs::create_dir_all(&legacy).unwrap();
    let metadata = legacy.join(".openspec.yaml");
    fs::write(&metadata, "schema: acme-schema\ncreated: 2026-01-01\n").unwrap();
    let original_metadata = fs::read(&metadata).unwrap();
    let missing = verify_change_governance(
        &TestCommandExecutor,
        &project.source_path,
        &resources,
        Some(&node),
        "legacy-change",
    )
    .expect_err("legacy Change must remain unbound");
    assert!(matches!(
        missing.root_failure(),
        OpenSpecRuntimeError::Governance(_)
    ));
    assert_eq!(fs::read(&metadata).unwrap(), original_metadata);
    assert!(!legacy.join(".sdable-governance.yaml").exists());

    fs::write(external.join("outside-template.md"), "outside").unwrap();
    fs::remove_file(external.join("templates/proposal.md")).unwrap();
    std::os::unix::fs::symlink(
        "../outside-template.md",
        external.join("templates/proposal.md"),
    )
    .unwrap();
    resolve_schema(
        &TestCommandExecutor,
        &project.source_path,
        &resources,
        Some(&node),
        "acme-schema",
    )
    .expect_err("template links must remain inside templates");

    let outside_openspec = root.path().join("outside-openspec");
    let project_openspec = project.source_path.join("openspec");
    let outside_config = project_openspec.join("config.yaml");
    let original_config = fs::read(&outside_config).unwrap();
    fs::rename(&project_openspec, &outside_openspec).unwrap();
    std::os::unix::fs::symlink(&outside_openspec, &project_openspec).unwrap();
    select_project_schema(
        &TestCommandExecutor,
        &project.source_path,
        &resources,
        Some(&node),
        PURE_OPEN_SPEC_SCHEMA,
    )
    .expect_err("Project config writer must reject a linked openspec root");
    assert_eq!(
        fs::read(outside_openspec.join("config.yaml")).unwrap(),
        original_config
    );
}
