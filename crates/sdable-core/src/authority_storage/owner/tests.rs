#![cfg(test)]
use super::*;
use std::{sync::Barrier, time::Duration};

fn project_database(root: &Path, id: &str) -> (ProjectId, PathBuf) {
    let project = ProjectId::from(id.to_owned());
    let path = root.join(format!("{}.sqlite3", id.replace(':', "-")));
    drop(AuthorityRepository::create_project(&path, &project).expect("fixture Project database"));
    (project, path)
}

#[test]
fn bounded_reads_continue_until_capacity_then_report_busy() {
    let directory = tempfile::tempdir().unwrap();
    let (project, path) = project_database(directory.path(), "project:bounded");
    let (entered, entered_rx) = std::sync::mpsc::channel();
    let barrier = Arc::new(Barrier::new(READ_CONNECTIONS + 1));
    let mut workers = Vec::new();
    for _ in 0..READ_CONNECTIONS {
        let path = path.clone();
        let project = project.clone();
        let entered = entered.clone();
        let barrier = Arc::clone(&barrier);
        workers.push(std::thread::spawn(move || {
            read_owned(&path, &project, Duration::from_secs(10), |_| {
                entered.send(()).unwrap();
                barrier.wait();
                Ok(())
            })
            .unwrap();
        }));
        entered_rx.recv_timeout(Duration::from_secs(5)).unwrap();
    }
    let busy = read_owned(&path, &project, Duration::from_millis(20), |_| Ok(()));
    assert!(
        busy.unwrap_err()
            .find_source::<OwnerReadError>()
            .is_some_and(|error| *error == OwnerReadError::Busy)
    );
    barrier.wait();
    for worker in workers {
        worker.join().unwrap();
    }
    read_owned(&path, &project, Duration::from_secs(2), |_| Ok(())).unwrap();
}

#[test]
fn one_saturated_project_does_not_block_another_project_owner() {
    let directory = tempfile::tempdir().unwrap();
    let (first, first_path) = project_database(directory.path(), "project:first");
    let (second, second_path) = project_database(directory.path(), "project:second");
    let (entered, entered_rx) = std::sync::mpsc::channel();
    let barrier = Arc::new(Barrier::new(READ_CONNECTIONS + 1));
    let mut workers = Vec::new();
    for _ in 0..READ_CONNECTIONS {
        let path = first_path.clone();
        let project = first.clone();
        let entered = entered.clone();
        let barrier = Arc::clone(&barrier);
        workers.push(std::thread::spawn(move || {
            read_owned(&path, &project, Duration::from_secs(10), |_| {
                entered.send(()).unwrap();
                barrier.wait();
                Ok(())
            })
            .unwrap();
        }));
        entered_rx.recv_timeout(Duration::from_secs(5)).unwrap();
    }
    read_owned(&second_path, &second, Duration::from_secs(2), |_| Ok(())).unwrap();
    assert!(read_owned(&first_path, &first, Duration::from_millis(10), |_| Ok(())).is_err());
    barrier.wait();
    for worker in workers {
        worker.join().unwrap();
    }
}

#[test]
fn closed_owner_rejects_new_reads_until_the_project_is_reactivated() {
    let directory = tempfile::tempdir().unwrap();
    let (project, path) = project_database(directory.path(), "project:closed");
    crate::project_storage::activate_project_storage(&path).unwrap();
    crate::project_storage::close_project_storage(&path).unwrap();
    for _ in 0..10 {
        assert!(
            read_owned(&path, &project, Duration::from_millis(10), |_| Ok(())).is_err(),
            "a closed Project data owner rejects every newly arriving read"
        );
    }
    crate::project_storage::activate_project_storage(&path).unwrap();
    read_owned(&path, &project, Duration::from_secs(2), |_| Ok(())).unwrap();
    crate::project_storage::close_project_storage(&path).unwrap();
}

#[test]
fn owner_read_serves_a_session_project_database() {
    let directory = tempfile::tempdir().unwrap();
    let project = ProjectId::from("project:session-owner".to_owned());
    let path = directory.path().join("sessions.sqlite3");
    let mut store = crate::session::SessionStore::default();
    let session = store
        .open_change_session(
            &project,
            crate::authority::ChangeId::from("change:session-owner".to_owned()),
            vec![],
            crate::authority::Stage::Draft,
            None,
            "codex".into(),
            "session-owner-open".into(),
        )
        .unwrap();
    crate::session::SessionStore::create_project_database(&path, &project, &store).unwrap();
    let read = crate::session::SessionStore::read_project_scope_owned(
        &path,
        &project,
        &crate::session::SessionReadScope::Project,
    )
    .unwrap();
    assert!(read.session(&session.id).is_some());
}

#[test]
fn close_waits_for_an_in_flight_connection_open() {
    let directory = tempfile::tempdir().unwrap();
    let (project, path) = project_database(directory.path(), "project:opening");
    crate::project_storage::activate_project_storage(&path).unwrap();
    let (entered_tx, entered_rx) = std::sync::mpsc::channel();
    let (release_tx, release_rx) = std::sync::mpsc::channel();
    after_next_open_for_test(&path, move || {
        entered_tx.send(()).unwrap();
        release_rx.recv_timeout(Duration::from_secs(5)).unwrap();
    })
    .unwrap();
    let read_path = path.clone();
    let read_project = project.clone();
    let reader = std::thread::spawn(move || {
        read_owned(&read_path, &read_project, Duration::from_secs(10), |_| {
            Ok(())
        })
    });
    entered_rx.recv_timeout(Duration::from_secs(5)).unwrap();
    let (closed_tx, closed_rx) = std::sync::mpsc::channel();
    let close_path = path.clone();
    let closer = std::thread::spawn(move || {
        closed_tx
            .send(crate::project_storage::close_project_storage(&close_path))
            .unwrap();
    });
    assert!(closed_rx.recv_timeout(Duration::from_millis(150)).is_err());
    release_tx.send(()).unwrap();
    let read = reader.join().unwrap().unwrap_err();
    assert!(
        read.find_source::<OwnerReadError>()
            .is_some_and(|error| *error == OwnerReadError::Closed),
        "a connection opened after the close boundary must be rejected"
    );
    closed_rx
        .recv_timeout(Duration::from_secs(5))
        .unwrap()
        .unwrap();
    closer.join().unwrap();
}

#[test]
fn close_wakes_every_saturated_reader_and_waiter() {
    let directory = tempfile::tempdir().unwrap();
    let (project, path) = project_database(directory.path(), "project:closing-waiters");
    crate::project_storage::activate_project_storage(&path).unwrap();
    let release = Arc::new(Barrier::new(READ_CONNECTIONS + 1));
    let (entered_tx, entered_rx) = std::sync::mpsc::channel();
    let mut readers = Vec::new();
    for _ in 0..READ_CONNECTIONS {
        let read_path = path.clone();
        let read_project = project.clone();
        let release = Arc::clone(&release);
        let entered = entered_tx.clone();
        readers.push(std::thread::spawn(move || {
            read_owned(&read_path, &read_project, Duration::from_secs(10), |_| {
                entered.send(()).unwrap();
                release.wait();
                Ok(())
            })
        }));
    }
    for _ in 0..READ_CONNECTIONS {
        entered_rx.recv_timeout(Duration::from_secs(5)).unwrap();
    }
    let waiter_path = path.clone();
    let waiter_project = project.clone();
    let (finished_tx, finished_rx) = std::sync::mpsc::channel();
    let waiter = std::thread::spawn(move || {
        let result = read_owned(
            &waiter_path,
            &waiter_project,
            Duration::from_secs(5),
            |_| Ok(()),
        );
        finished_tx.send(result).unwrap();
    });
    assert!(
        finished_rx
            .recv_timeout(Duration::from_millis(100))
            .is_err(),
        "the ninth reader must wait for bounded capacity"
    );
    let close_path = path.clone();
    let closer =
        std::thread::spawn(move || crate::project_storage::close_project_storage(&close_path));
    let waiter_result = finished_rx.recv_timeout(Duration::from_secs(5));
    release.wait();
    let waiter_result = waiter_result.expect("close broadcasts to the waiting reader");
    assert!(
        waiter_result
            .unwrap_err()
            .find_source::<OwnerReadError>()
            .is_some_and(|error| *error == OwnerReadError::Closed)
    );
    for reader in readers {
        reader.join().unwrap().unwrap();
    }
    closer
        .join()
        .unwrap()
        .expect("Project storage close completes");
    waiter.join().unwrap();
}

#[test]
fn activation_rejects_a_close_that_is_still_retiring_reads() {
    let directory = tempfile::tempdir().unwrap();
    let (project, path) = project_database(directory.path(), "project:close-activation");
    let lease = read_lease(&path, &project, Duration::from_secs(2)).unwrap();
    let close_path = path.clone();
    let closing = std::thread::spawn(move || {
        crate::project_storage::close_project_storage(&close_path).unwrap();
    });
    let (state, wait) = lease
        .owner
        .changed
        .wait_timeout_while(
            lease.owner.reads.lock().unwrap(),
            Duration::from_secs(2),
            |_| !lease.owner.closed.load(Ordering::Acquire),
        )
        .unwrap();
    drop(state);
    assert!(!wait.timed_out());
    assert!(matches!(
        crate::project_storage::activate_project_storage(&path),
        Err(crate::project_storage::ProjectStorageError::Conflict(_))
    ));
    drop(lease);
    closing.join().unwrap();
    crate::project_storage::activate_project_storage(&path).unwrap();
}

#[test]
fn close_published_before_read_state_lock_is_rechecked_deterministically() {
    let directory = tempfile::tempdir().unwrap();
    let (project, path) = project_database(directory.path(), "project:close-window");
    crate::project_storage::activate_project_storage(&path).unwrap();
    let (entered_tx, entered_rx) = std::sync::mpsc::channel();
    let (release_tx, release_rx) = std::sync::mpsc::channel();
    before_next_acquire_lock_for_test(&path, move || {
        entered_tx.send(()).unwrap();
        release_rx.recv_timeout(Duration::from_secs(5)).unwrap();
    })
    .unwrap();
    let read_path = path.clone();
    let read_project = project.clone();
    let reader = std::thread::spawn(move || {
        read_owned(
            &read_path,
            &read_project,
            Duration::from_secs(5),
            |_| Ok(()),
        )
    });
    entered_rx.recv_timeout(Duration::from_secs(5)).unwrap();
    crate::project_storage::close_project_storage(&path).unwrap();
    release_tx.send(()).unwrap();
    assert!(
        reader
            .join()
            .unwrap()
            .unwrap_err()
            .find_source::<OwnerReadError>()
            .is_some_and(|error| *error == OwnerReadError::Closed)
    );
}

#[test]
fn replacement_during_connection_open_cannot_lease_the_old_database() {
    let directory = tempfile::tempdir().unwrap();
    let (project, path) = project_database(directory.path(), "project:open-identity");
    let hook_path = path.clone();
    let (send, outcome) = std::sync::mpsc::channel();
    after_next_open_for_test(&path, move || {
        let moved = crate::project_storage::replacement_fixture::displace_open(
            &hook_path,
            &hook_path.with_extension("backup"),
        );
        if moved {
            std::fs::write(&hook_path, b"replacement").unwrap();
        }
        send.send(moved).unwrap();
    })
    .unwrap();
    let result = read_owned(&path, &project, Duration::from_secs(2), |_| Ok(()));
    if !outcome.try_recv().unwrap() {
        result.unwrap();
        crate::project_storage::close_project_storage(&path).unwrap();
        return;
    }
    let error = result.unwrap_err();
    assert!(
        error
            .find_source::<crate::project_storage::ProjectStorageError>()
            .is_some()
    );
}

#[test]
fn stage_cursor_crosses_reader_leases_and_expires_after_an_owned_commit() {
    use crate::authority::{ChangeListQuery, CommandId, CreateChangeInput, Stage};
    let directory = tempfile::tempdir().unwrap();
    let (project, path) = project_database(directory.path(), "project:board-cursor");
    let mut writer = AuthorityRepository::open_project(&path, &project).unwrap();
    let add = |repository: &mut AuthorityRepository, key: &str| {
        repository
            .create_change(
                &project,
                CommandId::from(key.to_owned()),
                CreateChangeInput {
                    title: key.to_owned(),
                    ..Default::default()
                },
            )
            .unwrap()
    };
    let draft = add(&mut writer, "A");
    for key in ["B", "C"] {
        add(&mut writer, key);
    }
    let query = ChangeListQuery {
        stage: Some(Stage::Draft),
        limit: 1,
        ..Default::default()
    };
    let read = |repository: &AuthorityRepository, query: &ChangeListQuery| {
        repository.query_board_window(
            &project,
            query,
            "process",
            &crate::session::SessionStore::default(),
        )
    };
    let next = read_owned(&path, &project, READ_DEADLINE, |first| {
        let initial = read(first, &query)?;
        let next = ChangeListQuery {
            cursor: initial.next_cursor,
            ..query.clone()
        };
        let continued = read_owned(&path, &project, READ_DEADLINE, |second| read(second, &next))?;
        assert_ne!(continued.items[0].change.id, initial.items[0].change.id);
        Ok(next)
    })
    .unwrap();
    let request = CommandId::from("rolled-back".to_owned());
    let mut transaction = writer
        .begin_change(&project, &draft.id, &[request.clone()], &[])
        .unwrap();
    transaction
        .update_change_draft(
            &project,
            &draft.id,
            request,
            draft.revision,
            "Rolled back".into(),
            "Rolled back".into(),
            vec![],
            vec![],
            vec![],
            None,
        )
        .unwrap();
    drop(transaction);
    read_owned(&path, &project, READ_DEADLINE, |repository| {
        read(repository, &next)
    })
    .unwrap();
    add(&mut writer, "D");
    let result = read_owned(&path, &project, READ_DEADLINE, |repository| {
        read(repository, &next)
    });
    assert!(result.is_err());
}

#[test]
fn warm_project_leases_execute_only_requested_board_sql() {
    use crate::authority::{ChangeListQuery, CommandId, CreateChangeInput, Stage};
    use rusqlite::trace::{TraceEvent, TraceEventCodes};
    use std::cell::RefCell;

    thread_local! {
        static SQL: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    }

    let directory = tempfile::tempdir().unwrap();
    let (project, path) = project_database(directory.path(), "project:warm-board");
    let mut writer = AuthorityRepository::open_project(&path, &project).unwrap();
    for index in 0..21 {
        writer
            .create_change(
                &project,
                CommandId::from(format!("seed:{index}")),
                CreateChangeInput {
                    title: format!("Change {index}"),
                    ..Default::default()
                },
            )
            .unwrap();
    }
    writer
        .db
        .execute(
            "UPDATE changes SET stage='Done',stage_entered_at_ms=1000+rowid",
            [],
        )
        .unwrap();
    drop(writer);

    read_owned(&path, &project, READ_DEADLINE, |repo| {
        repo.db.trace_v2(
            TraceEventCodes::SQLITE_TRACE_PROFILE,
            Some(|event| {
                if let TraceEvent::Profile(statement, _) = event {
                    SQL.with_borrow_mut(|sql| sql.push(statement.sql().into_owned()));
                }
            }),
        );
        Ok(())
    })
    .unwrap();
    let take_sql = || SQL.with(|sql| sql.take());
    let query = ChangeListQuery {
        stage: Some(Stage::Done),
        limit: 20,
        ..Default::default()
    };

    read_owned(&path, &project, READ_DEADLINE, |_| Ok(())).unwrap();
    let lease = take_sql();
    let page = read_owned(&path, &project, READ_DEADLINE, |repo| {
        repo.with_read_snapshot(|repo| repo.query_change_cards(&project, &query, "hot", false))
    })
    .unwrap();
    let first = take_sql();
    let continuation = ChangeListQuery {
        cursor: page.next_cursor.clone(),
        ..query
    };
    let next = read_owned(&path, &project, READ_DEADLINE, |repo| {
        repo.with_read_snapshot(|repo| {
            repo.query_change_cards(&project, &continuation, "hot", false)
        })
    })
    .unwrap();
    let second = take_sql();

    assert_eq!((page.items.len(), next.items.len()), (20, 1));
    eprintln!(
        "Hot read SQL: lease={} first={} continuation={} lease_sql={lease:?}",
        lease.len(),
        first.len(),
        second.len()
    );
    assert!(lease.is_empty(), "Warm lease added SQL: {lease:?}");
    assert_eq!((first.len(), second.len()), (4, 6));
    assert!(
        first
            .iter()
            .chain(&second)
            .all(|sql| !sql.contains("user_version") && !sql.contains("project_storage_owner"))
    );
    crate::project_storage::close_project_storage(&path).unwrap();
}

#[test]
fn replacement_during_warm_checkout_rejects_old_lease_and_revalidates_after_activation() {
    let directory = tempfile::tempdir().unwrap();
    let (project, path) = project_database(directory.path(), "project:warm-replacement");
    let (foreign, foreign_path) = project_database(directory.path(), "project:foreign");
    read_owned(&path, &project, READ_DEADLINE, |_| Ok(())).unwrap();

    let hook_path = path.clone();
    let (send, outcome) = std::sync::mpsc::channel();
    let replacement = foreign_path.clone();
    before_next_acquire_lock_for_test(&path, move || {
        let moved = crate::project_storage::replacement_fixture::displace_open(
            &hook_path,
            &hook_path.with_extension("old"),
        );
        if moved {
            std::fs::rename(replacement, hook_path).unwrap();
        }
        send.send(moved).unwrap();
    })
    .unwrap();

    let mut called = false;
    let result = read_owned(&path, &project, READ_DEADLINE, |_| {
        called = true;
        Ok(())
    });
    let moved = outcome.try_recv().unwrap();
    assert_eq!(called, !moved);
    if moved {
        assert!(matches!(
            result
                .unwrap_err()
                .find_source::<crate::project_storage::ProjectStorageError>(),
            Some(crate::project_storage::ProjectStorageError::Conflict(_))
        ));
    } else {
        result.unwrap();
    }
    crate::project_storage::close_project_storage(&path).unwrap();
    if !moved {
        crate::project_storage::close_project_storage(&foreign_path).unwrap();
        std::fs::rename(&path, path.with_extension("old")).unwrap();
        std::fs::rename(&foreign_path, &path).unwrap();
    }
    crate::project_storage::activate_project_storage(&path).unwrap();
    let error = read_owned::<()>(&path, &project, READ_DEADLINE, |_| {
        panic!("a new connection must check the replacement database's owner");
    })
    .unwrap_err();
    assert!(matches!(
        error.find_source::<crate::project_storage::ProjectStorageError>(),
        Some(crate::project_storage::ProjectStorageError::OwnerMismatch { .. })
    ));
    read_owned(&path, &foreign, READ_DEADLINE, |_| Ok(())).unwrap();
    crate::project_storage::close_project_storage(&path).unwrap();
}
