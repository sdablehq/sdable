#![cfg(test)]
use super::*;
fn snapshot(project: &ProjectId) -> (SessionStore, SessionId) {
    let mut store = SessionStore::default();
    let session = store
        .open_global_session(
            project,
            SessionSpace::Changes,
            "codex".into(),
            "same-command".into(),
        )
        .unwrap();
    (store, session.id)
}

#[test]
fn export_round_trips_multiple_families_when_child_ids_sort_before_parents() {
    let dir = tempfile::tempdir().unwrap();
    let project = ProjectId::from("delegated-export".to_string());
    let mut store = SessionStore::default();
    let mut expected = Vec::new();
    for family in 0..2 {
        let parent = store
            .open_global_session(
                &project,
                SessionSpace::Changes,
                "codex".into(),
                format!("family:{family}"),
            )
            .unwrap();
        let source = TurnId::from(format!("parent-turn:{family}"));
        store
            .begin_turn(
                source.clone(),
                &parent.id,
                "parent-model".into(),
                None,
                None,
                None,
                format!("parent-input:{family}"),
                format!("parent-event:{family}"),
                1,
            )
            .unwrap();
        store.mark_turn_running(&source).unwrap();
        let child = (0..64)
            .find_map(|candidate| {
                let mut trial = store.clone();
                let child = trial
                    .admit_delegated_session(
                        &parent.id,
                        &source,
                        &format!("child:{family}:{candidate}"),
                        "Inspect",
                        "codex",
                        "child-model",
                        None,
                        None,
                    )
                    .ok()?
                    .session;
                if child.id < parent.id {
                    store = trial;
                    Some(child)
                } else {
                    None
                }
            })
            .expect("a child identity should sort before this parent");
        store
            .bind_delegated_workspace(&child.id, dir.path().to_string_lossy().into_owned())
            .unwrap();
        expected.push((parent.id, child.id));
    }
    let path = dir.path().join("families.sqlite");
    SessionStore::create_project_database(&path, &project, &store).unwrap();
    let restored = SessionStore::read_project_snapshot(&path, &project).unwrap();
    for (parent, child) in expected {
        assert_eq!(
            restored.child_for_parent(&parent, &child).unwrap().id,
            child
        );
    }
    assert_eq!(restored.sessions_for_project(&project).len(), 4);
}
#[test]
fn project_databases_reject_mismatch_missing_and_foreign_receipts() {
    let dir = tempfile::tempdir().unwrap();
    let a = ProjectId::from("a".to_string());
    let b = ProjectId::from("b".to_string());
    let (mut first, id) = snapshot(&a);
    let (second, _) = snapshot(&b);
    let one = dir.path().join("a.sqlite");
    let two = dir.path().join("b.sqlite");
    SessionStore::create_project_database(&one, &a, &first).unwrap();
    SessionStore::create_project_database(&two, &b, &second).unwrap();
    assert!(SessionStore::load_project(&one, &b).is_err());
    assert!(first.persist_project_delta(&two, &a, &first).is_err());
    assert!(second.persist_project_delta(&one, &a, &first).is_err());
    let missing = dir.path().join("missing.sqlite");
    assert!(SessionStore::load_project(&missing, &a).is_err());
    assert!(first.persist_project_delta(&missing, &a, &first).is_err());
    assert!(!missing.exists());
    first.command_outcomes.insert(
        "foreign-receipt".into(),
        second.command_outcomes.values().next().unwrap().clone(),
    );
    assert!(
        first
            .persist_project_delta(&one, &a, &SessionStore::default())
            .is_err()
    );
    assert!(
        SessionStore::load_project(&one, &a)
            .unwrap()
            .session(&id)
            .is_some()
    );
    assert!(SessionStore::create_project_database(&one, &a, &SessionStore::default()).is_err());
}
#[test]
fn runtime_refuses_wrong_project_and_future_schema_without_repair() {
    let dir = tempfile::tempdir().unwrap();
    let project = ProjectId::from("a".to_string());
    let (store, _) = snapshot(&project);
    let path = dir.path().join("sessions.sqlite");
    SessionStore::create_project_database(&path, &project, &store).unwrap();
    let conn = Connection::open(&path).unwrap();
    let foreign = ProjectId::from("b".to_owned());
    assert!(SessionStore::load_project(&path, &foreign).is_err());
    let future_version = crate::project_storage::PROJECT_LAYOUT_VERSION + 1;
    conn.pragma_update(None, "user_version", future_version)
        .unwrap();
    assert!(SessionStore::load_project(&path, &project).is_err());
    assert_eq!(
        conn.query_row("PRAGMA user_version", [], |row| row.get::<_, i64>(0))
            .unwrap(),
        future_version
    );
}

#[test]
fn closed_project_owner_rejects_session_reads_and_writes_without_reopening() {
    let dir = tempfile::tempdir().unwrap();
    let project = ProjectId::from("closed-owner".to_string());
    let (store, _) = snapshot(&project);
    let path = dir.path().join("sessions.sqlite");
    SessionStore::create_project_database(&path, &project, &store).unwrap();
    let current = SessionStore::load_project(&path, &project).unwrap();
    crate::project_storage::close_project_storage(&path).unwrap();

    assert!(SessionStore::load_project(&path, &project).is_err());
    let error: crate::error::ErrorInput = current
        .persist_project_delta(&path, &project, &store)
        .unwrap_err()
        .into();
    assert!(
        error
            .find_source::<crate::project_storage::WriteAdmissionError>()
            .is_some_and(|error| matches!(
                error,
                crate::project_storage::WriteAdmissionError::Closed
            ))
    );
}

#[cfg(unix)]
#[test]
fn runtime_refuses_symlink_database_and_sidecar() {
    let dir = tempfile::tempdir().unwrap();
    let project = ProjectId::from("a".to_string());
    let path = dir.path().join("real.sqlite");
    let alias = dir.path().join("alias.sqlite");
    SessionStore::create_project_database(&path, &project, &SessionStore::default()).unwrap();
    std::os::unix::fs::symlink(&path, &alias).unwrap();
    assert!(SessionStore::load_project(&alias, &project).is_err());
    let side = dir.path().join("real.sqlite-wal");
    if side.exists() {
        fs::remove_file(&side).unwrap();
    }
    std::os::unix::fs::symlink(&path, &side).unwrap();
    assert!(SessionStore::load_project(&path, &project).is_err());
}
