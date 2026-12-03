#![cfg(test)]
use super::*;
use std::fs;

#[test]
fn project_intake_inspection_reports_empty_folder_effects_without_writing() {
    let folder = tempfile::tempdir().expect("temp folder");
    let plan = crate::inspect_project_intake_source(&ProjectRegistry::default(), folder.path())
        .expect("inspect empty folder");

    assert_eq!(plan.directory_state, ProjectIntakeDirectoryState::Empty);
    assert_eq!(plan.sdable, ProjectIntakeEffectState::WillCreate);
    assert_eq!(plan.git, ProjectIntakeEffectState::WillCreate);
    assert_eq!(plan.open_spec, ProjectIntakeEffectState::WillCreate);
    assert!(!folder.path().join(".sdable").exists());
    assert!(!folder.path().join(".git").exists());
    assert!(!folder.path().join("openspec").exists());
}

#[test]
fn project_intake_inspection_reports_existing_project_foundations() {
    let folder = tempfile::tempdir().expect("temp folder");
    let mut setup_registry = ProjectRegistry::default();
    setup_registry
        .register(
            crate::project::fixture::prepare_project_fixture(
                folder.path(),
                &folder.path().join("management"),
                true,
                true,
            )
            .unwrap(),
        )
        .expect("prepare managed project");
    fs::create_dir(folder.path().join("openspec")).expect("openspec root");

    let plan = crate::inspect_project_intake_source(&ProjectRegistry::default(), folder.path())
        .expect("inspect existing foundations");
    assert_eq!(plan.directory_state, ProjectIntakeDirectoryState::Existing);
    assert_eq!(plan.sdable, ProjectIntakeEffectState::Existing);
    assert_eq!(plan.git, ProjectIntakeEffectState::Existing);
    assert_eq!(plan.open_spec, ProjectIntakeEffectState::Existing);
}
