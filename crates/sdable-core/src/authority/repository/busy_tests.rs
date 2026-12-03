#![cfg(test)]
use super::*;
use std::{thread, time::Duration};

#[test]
fn authority_begin_project_recovers_contention_before_running_reducer() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("project.sqlite3");
    let project = ProjectId::from("busy-authority".to_owned());
    crate::project_storage::ProjectDatabase::create(&path, &project).unwrap();
    let mut repository = AuthorityRepository::open_project(&path, &project).unwrap();
    let blocker = crate::project_storage::ProjectDatabase::open(&path, &project).unwrap();
    blocker.execute_batch("BEGIN IMMEDIATE").unwrap();
    let release = thread::spawn(move || {
        thread::sleep(Duration::from_millis(2200));
        blocker.execute_batch("ROLLBACK").unwrap();
    });
    repository
        .begin_project(&project, &[], &[])
        .unwrap()
        .commit()
        .unwrap();
    release.join().unwrap();
    assert!(repository.db.is_autocommit());
}
