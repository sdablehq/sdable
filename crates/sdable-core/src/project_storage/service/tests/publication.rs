#![cfg(test)]
use super::*;

#[test]
fn replaced_database_is_rejected_before_cached_writer_reuse() {
    use crate::{
        ProjectId,
        authority::{CommandId, CreateChangeInput},
        authority_storage::AuthorityRepository,
    };
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("project.sqlite3");
    let project = ProjectId::from("project:writer-identity".to_owned());
    crate::project_storage::ProjectDatabase::create(&path, &project).unwrap();
    let mut repo = AuthorityRepository::open_project(&path, &project).unwrap();
    repo.create_change(
        &project,
        CommandId::from("first".to_owned()),
        CreateChangeInput {
            title: "First".into(),
            description: "First".into(),
            ..Default::default()
        },
    )
    .unwrap();
    crate::project_storage::replacement_fixture::replace_authority(&mut repo, &path, &project);
    let error = repo
        .create_change(
            &project,
            CommandId::from("second".to_owned()),
            CreateChangeInput {
                title: "Second".into(),
                description: "Second".into(),
                ..Default::default()
            },
        )
        .unwrap_err();
    let crate::authority::AuthorityError::Caused { cause, .. } = error else {
        panic!("replacement must preserve the typed Project storage source");
    };
    assert!(
        cause
            .find_source::<ProjectStorageError>()
            .is_some_and(|error| matches!(
                error,
                ProjectStorageError::Conflict(message) if message.contains("identity changed")
            ))
    );
    close_project_storage(&path).unwrap();
}

#[test]
fn database_replacement_before_commit_rolls_back_the_original_connection() {
    let (_directory, path, mut db) = database();
    let backup = path.with_extension("backup");
    let mut tx = begin_write(&mut db, BeginWritePolicy::ORDINARY).unwrap();
    tx.execute("INSERT INTO facts VALUES(1)", []).unwrap();
    if crate::project_storage::replacement_fixture::displace_open(&path, &backup) {
        std::fs::write(&path, b"replacement").unwrap();
    } else {
        // Keep the real transaction open and exercise the commit fence even
        // when SQLite prevents the external rename.
        std::fs::write(&backup, b"other database").unwrap();
        let WriteTransaction::Shared(shared) = &mut tx else {
            panic!("expected shared writer")
        };
        shared.lease.database_identity =
            crate::project_storage::database_identity(&backup).unwrap();
    }
    let error = ErrorInput::from(tx.commit().unwrap_err());
    assert!(
        error
            .find_source::<ProjectStorageError>()
            .is_some_and(|error| matches!(
                error,
                ProjectStorageError::Conflict(message)
                    if message.contains("identity changed before COMMIT")
            ))
    );
    assert_eq!(
        db.query_row("SELECT count(*) FROM facts", [], |row| row.get::<_, i64>(0))
            .unwrap(),
        0
    );
    close_project_storage(&path).unwrap();
}
