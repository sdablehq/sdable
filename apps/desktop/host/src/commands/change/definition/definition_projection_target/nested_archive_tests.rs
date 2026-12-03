#![cfg(test)]
use super::tests::{Fixture, documents};
use super::*;
use sdable_core::{
    authority::{DefinitionDocuments, DefinitionSpecDocument},
    openspec::{OpenSpecCatalog, archive_openspec_change, validate_openspec_change_strict},
};
use std::{fs, process::Command};

#[test]
#[ignore = "requires staged managed OpenSpec and Node"]
fn nested_definition_round_trips_through_managed_archive() {
    use super::super::super::definition_documents::write_named_documents;
    let fixture = Fixture::new();
    let workspace = &fixture.workspace.path;
    let resources = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.runtime");
    let executor = crate::control_plane::process::command_executor();
    let output = Command::new("/bin/sh")
        .args(["-c", "command -v node"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let node = PathBuf::from(String::from_utf8(output.stdout).unwrap().trim());
    let current = workspace.join("openspec/specs");
    let requirement = |marker: &str| {
        format!(
            "### Requirement: Status\nThe system SHALL return {marker}.\n\n#### Scenario: Read status\n- **WHEN** queried\n- **THEN** return {marker}\n"
        )
    };
    let keys = ["collaboration", "collaboration/turn", "execution/turn"];
    let mut originals = BTreeMap::new();
    for key in keys {
        let directory = current.join(key);
        fs::create_dir_all(&directory).unwrap();
        let body = format!(
            "# {key} Specification\n\n## Purpose\nDescribe the observable status.\n\n## Requirements\n\n{}",
            requirement(key)
        );
        fs::write(directory.join("spec.md"), &body).unwrap();
        originals.insert(key, body);
    }
    let inspect =
        || OpenSpecCatalog::inspect(executor.as_ref(), workspace, &resources, Some(&node)).unwrap();
    assert_eq!(
        inspect()
            .specs
            .iter()
            .map(|s| s.capability_id())
            .collect::<Vec<_>>(),
        keys
    );
    let change = "nested-status";
    let mut record = fixture.change.clone();
    record.open_spec_change_name = Some(change.into());
    sdable_core::openspec::create_openspec_change(
        executor.as_ref(),
        workspace,
        &resources,
        Some(&node),
        change,
        "Update status",
        "Update status",
    )
    .unwrap();
    let root = workspace.join("openspec/changes").join(change);
    let nested = "specs/collaboration/turn/spec.md";
    let bystander = root.join("specs/old/notes.md");
    fs::create_dir_all(bystander.parent().unwrap()).unwrap();
    fs::write(bystander.with_file_name("spec.md"), "obsolete delta").unwrap();
    fs::write(&bystander, "notes").unwrap();
    let mut documents = documents();
    documents.proposal = "## Why\nA caller needs the revised status.\n\n## What Changes\nUpdate the status returned by collaboration/turn.\n".into();
    documents.tasks = "## 1. Implementation\n- [x] 1.1 Update status\n".into();
    documents.specs.push(DefinitionSpecDocument {
        capability: keys[1].into(),
        content: "## MODIFIED Requirements\n".into(),
    });
    let write = |docs: &DefinitionDocuments| {
        write_named_documents(
            executor.as_ref(),
            workspace,
            &resources,
            Some(&node),
            change,
            "Update status",
            "Update status",
            docs,
        )
        .unwrap()
    };
    let validate = || {
        validate_openspec_change_strict(
            executor.as_ref(),
            workspace,
            &resources,
            Some(&node),
            change,
        )
        .unwrap()
    };
    write(&documents);
    assert!(!validate().valid);
    assert!(root.join(nested).is_file());
    for (key, bytes) in &originals {
        assert_eq!(
            fs::read_to_string(current.join(key).join("spec.md")).unwrap(),
            *bytes
        );
    }
    documents.specs[0].content = format!("## MODIFIED Requirements\n\n{}", requirement("updated"));
    write(&documents);
    let observed = source_document_files(workspace, &record).unwrap();
    assert_eq!(observed[nested], digest(&documents.specs[0].content));
    assert_eq!(fs::read_to_string(&bystander).unwrap(), "notes");
    assert!(!root.join("specs/old/spec.md").exists());
    let validation = validate();
    assert!(validation.valid, "{:?}", validation.issues);
    let metadata = fs::read_to_string(root.join(".openspec.yaml")).unwrap();
    let mut approval = super::tests::proposal(Some(observed.clone()), Some(&metadata));
    approval.documents = Some(documents.clone());
    let notes_link = root.join("specs/collaboration/notes.md");
    std::os::unix::fs::symlink(&bystander, &notes_link).unwrap();
    let project = || {
        super::super::super::definition_documents::project_fixed_documents(
            &crate::commands::definition_materials::test_git(),
            workspace,
            &record,
            &approval,
        )
    };
    fs::write(root.join(nested), "external edit").unwrap();
    assert!(project().is_err());
    assert_eq!(
        fs::read_to_string(root.join(nested)).unwrap(),
        "external edit"
    );
    fs::remove_file(root.join(nested)).unwrap();
    project().unwrap();
    assert_eq!(fs::read_link(&notes_link).unwrap(), bystander);
    fs::remove_file(&notes_link).unwrap();
    let archive = || {
        archive_openspec_change(
            executor.as_ref(),
            workspace,
            &resources,
            Some(&node),
            change,
        )
        .unwrap()
    };
    let archived = archive();
    assert!(!root.exists());
    assert_eq!(
        fs::read_to_string(archived.path.join(nested)).unwrap(),
        documents.specs[0].content
    );
    for key in [keys[0], keys[2]] {
        assert_eq!(
            fs::read_to_string(current.join(key).join("spec.md")).unwrap(),
            originals[key]
        );
    }
    let after = inspect();
    let updated = after
        .specs
        .iter()
        .find(|s| s.capability_id() == keys[1])
        .unwrap();
    assert!(
        updated.requirements[0].scenarios[0]
            .content
            .contains("updated")
    );
    let replay = archive();
    assert!(replay.already_archived);
    assert_eq!(replay.path, archived.path);
}
