#![cfg(test)]
use super::*;

#[test]
fn replacement_during_authority_open_is_rejected() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("project.sqlite3");
    let project = crate::ProjectId::from("authority-open-race".to_owned());
    crate::project_storage::ProjectDatabase::create(&path, &project).unwrap();

    let hook_path = path.clone();
    let hook_project = project.clone();
    before_next_authority_open_identity_check_for_test(&path, move || {
        std::fs::rename(&hook_path, hook_path.with_extension("replaced")).unwrap();
        crate::project_storage::ProjectDatabase::create(&hook_path, &hook_project).unwrap();
    })
    .unwrap();

    assert!(AuthorityRepository::open_project(&path, &project).is_err());
}
