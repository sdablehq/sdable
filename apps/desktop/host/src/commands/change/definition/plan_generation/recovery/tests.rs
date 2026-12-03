#![cfg(test)]
use super::*;
use sdable_core::project_storage::ProjectDatabase;
use std::{fs, process::Command};

#[test]
fn project_recovers_outstanding_material_generation() {
    let directory = tempfile::tempdir().unwrap();
    let git = crate::commands::definition_materials::test_git();
    git.initialize_for_registration(directory.path(), true)
        .unwrap();
    fs::write(directory.path().join("seed"), "original").unwrap();
    let run = |args: &[&str]| {
        let output = Command::new("git")
            .arg("-C")
            .arg(directory.path())
            .args(args)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap().trim().to_owned()
    };
    run(&["add", "seed"]);
    run(&[
        "-c",
        "user.name=Plan Recovery",
        "-c",
        "user.email=recovery@example.test",
        "commit",
        "-qm",
        "source",
    ]);
    let commit = run(&["rev-parse", "HEAD"]);
    let project = ProjectId::from("current-material".to_owned());
    let database = directory.path().join("project.sqlite");
    ProjectDatabase::create(&database, &project).unwrap();
    let repo = DefinitionPlanRepository::open(&database, &project).unwrap();
    let owner = "current-material-owner";
    let context = super::super::super::definition_materials::temporary::MaterialContext {
        on_started: None,
        project_id: &project,
        change_id: None,
        database_path: &database,
        owner,
        request_id: "current-material",
    };
    let mut generation_root = None;
    let result = super::super::super::definition_materials::temporary::with_material_outcome(
        &git,
        directory.path(),
        &context,
        &commit,
        "HEAD",
        |_, workspace, _| {
            let root = workspace.parent().unwrap().to_owned();
            fs::write(root.join("io/unknown"), "retain").unwrap();
            generation_root = Some(root);
            Ok(())
        },
    );
    assert!(result.operation.is_ok(), "{:?}", result.operation);
    assert!(result.cleanup.is_err());
    let original = repo.material_generation(owner).unwrap().unwrap();
    fs::remove_file(generation_root.as_ref().unwrap().join("io/unknown")).unwrap();
    assert!(material_generation(&git, &database, &project, owner).unwrap());
    assert!(repo.material_generation(owner).unwrap().is_none());
    assert!(!generation_root.unwrap().exists());
    assert!(material_generation(&git, &database, &project, owner).unwrap());
    assert_eq!(original.owner, owner);
}
