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
    let (send, outcome) = std::sync::mpsc::channel();
    before_next_authority_open_identity_check_for_test(&path, move || {
        let moved = crate::project_storage::replacement_fixture::displace_open(
            &hook_path,
            &hook_path.with_extension("replaced"),
        );
        if moved {
            crate::project_storage::ProjectDatabase::create(&hook_path, &hook_project).unwrap();
        }
        send.send(moved).unwrap();
    })
    .unwrap();

    let result = AuthorityRepository::open_project(&path, &project);
    assert_eq!(result.is_err(), outcome.try_recv().unwrap());
}
