#![cfg(test)]
use super::*;
use crate::control_plane::project_handle::ProjectLifecycle;
use sdable_core::authority::{AttemptId, ChangeListQuery, CommandId, CreateChangeInput};
use sdable_core::work_round::WorkflowControl;
use std::{
    sync::{Arc, mpsc},
    time::Duration,
};

#[test]
fn activation_pauses_running_changes_through_the_exact_recovery_owner() {
    let directory = tempfile::tempdir().unwrap();
    let project = ProjectId::from("activation-pause".to_owned());
    let path = directory.path().join("project.sqlite3");
    let mut repository = AuthorityRepository::create_project(&path, &project).unwrap();
    let draft = repository
        .create_change(
            &project,
            CommandId::from("create".to_owned()),
            CreateChangeInput {
                title: "Running".into(),
                description: "Restart must keep this workflow paused".into(),
                destination_ref: Some("main".into()),
                ..Default::default()
            },
        )
        .unwrap();
    let running = repository
        .begin_running_with_basis(
            &project,
            &draft.id,
            CommandId::from("run".to_owned()),
            draft.revision,
            AttemptId::from("attempt".to_owned()),
            draft.workspace.id.unwrap(),
            "main".into(),
            "head".into(),
            "catalog".into(),
            vec![],
        )
        .unwrap();
    repository
        .save_workflow_control(&project, &WorkflowControl::playing(running.id.clone(), 1))
        .unwrap();

    let registry = ProjectAuthorityRegistry::default();
    let lifecycle = ProjectLifecycle::preparing();
    lifecycle.set("Activating");
    registry
        .insert_with_lifecycle(project.clone(), repository, lifecycle.clone())
        .unwrap();
    assert!(
        registry
            .read_owned(&project, |_| Ok::<_, ErrorInput>(()))
            .is_err()
    );

    crate::commands::work_round::pause_project_on_activation(&registry, &project, &lifecycle)
        .unwrap();
    let control = registry
        .read_owned_recovery(&project, &lifecycle, |repository| {
            repository.read_workflow_control(&project, &running.id)
        })
        .unwrap()
        .expect("Running Change retains its workflow control");
    assert!(!control.playing);
    assert_eq!(control.reason.as_deref(), Some("hostRestart"));

    let stale = ProjectLifecycle::preparing();
    stale.set("Activating");
    assert!(
        crate::commands::work_round::pause_project_on_activation(&registry, &project, &stale)
            .is_err()
    );

    lifecycle.set("Active");
    assert!(
        registry
            .read_owned(&project, |_| Ok::<_, ErrorInput>(()))
            .is_ok()
    );
}

#[test]
fn host_readers_bypass_cross_domain_queued_writers_and_preserve_retirement() {
    let directory = tempfile::tempdir().unwrap();
    let project = ProjectId::from("queued-authority".to_owned());
    let other = ProjectId::from("other-authority".to_owned());
    let path = directory.path().join("project.sqlite3");
    let other_path = directory.path().join("other.sqlite3");
    let mut repository = AuthorityRepository::create_project(&path, &project).unwrap();
    repository
        .create_change(
            &project,
            CommandId::from("seed".to_owned()),
            CreateChangeInput {
                title: "Committed".into(),
                description: "Before queued write".into(),
                destination_ref: Some("main".into()),
                ..Default::default()
            },
        )
        .unwrap();
    let registry = Arc::new(ProjectAuthorityRegistry::default());
    let lifecycle = ProjectLifecycle::active_for_test();
    registry
        .insert_with_lifecycle(project.clone(), repository, lifecycle.clone())
        .unwrap();
    registry
        .insert(
            other.clone(),
            AuthorityRepository::create_project(&other_path, &other).unwrap(),
        )
        .unwrap();
    let sessions = Arc::new(crate::agent_runtime::SessionController::new());
    sessions
        .register_with_lifecycle(&project, path.clone(), lifecycle.clone())
        .unwrap();
    sessions.register(&other, other_path).unwrap();
    let configurations = Arc::new(crate::control_plane::project_files::ProjectFiles::<
        sdable_core::runtime::RuntimeStore,
    >::default());
    configurations
        .register_with_lifecycle(&project, path.clone(), lifecycle.clone())
        .unwrap();
    let stale_reader = registry.reader(&project).unwrap();
    let permit = registry
        .write_owned_admitted(&project, |_| Ok::<(), ErrorInput>(()))
        .unwrap()
        .1;
    let mut blocker = AuthorityRepository::open_project(&path, &project).unwrap();
    let transaction = blocker.begin_project(&project, &[], &[]).unwrap();
    let worker_registry = registry.clone();
    let worker_project = project.clone();
    let (started, held) = mpsc::channel();
    let writer = std::thread::spawn(move || {
        worker_registry.write_owned(&worker_project, |owner| {
            started.send(()).unwrap();
            owner
                .create_change(
                    &worker_project,
                    CommandId::from("queued".to_owned()),
                    CreateChangeInput {
                        title: "Queued".into(),
                        description: "After queue drains".into(),
                        destination_ref: Some("main".into()),
                        ..Default::default()
                    },
                )
                .map_err(ErrorInput::from)
        })
    });
    held.recv_timeout(Duration::from_secs(2)).unwrap();
    let worker_sessions = sessions.clone();
    let session_project = project.clone();
    let (started, held) = mpsc::channel();
    let session_writer = std::thread::spawn(move || {
        let mut owner = worker_sessions.lock(&session_project).unwrap();
        let mut next = owner.clone();
        next.open_global_session(
            &session_project,
            sdable_core::session::SessionSpace::Changes,
            "codex".into(),
            "queued-session".into(),
        )
        .unwrap();
        started.send(()).unwrap();
        owner.persist(next)
    });
    held.recv_timeout(Duration::from_secs(2)).unwrap();
    let worker_configurations = configurations.clone();
    let configuration_project = project.clone();
    let (started, held) = mpsc::channel();
    let configuration_writer = std::thread::spawn(move || {
        worker_configurations.update(&configuration_project, |runtime| {
            runtime
                .set_workspace_command(configuration_project.clone(), "queued-command".into())
                .unwrap();
            started.send(()).unwrap();
            Ok(())
        })
    });
    held.recv_timeout(Duration::from_secs(2)).unwrap();
    let reader_sessions = sessions.clone();
    let reader_configurations = configurations.clone();
    let reader_registry = registry.clone();
    let reader_project = project.clone();
    let (sent, received) = mpsc::channel();
    let reader = std::thread::spawn(move || {
        let result = (|| -> Result<_, ErrorInput> {
            let committed_sessions = reader_sessions.read(&reader_project)?;
            assert!(
                committed_sessions
                    .sessions_for_project(&reader_project)
                    .is_empty()
            );
            assert_eq!(
                reader_configurations
                    .snapshot(&reader_project)?
                    .workspace_command(&reader_project),
                ""
            );
            reader_registry.read_owned(&reader_project, |owner| {
                owner
                    .query_change_cards(
                        &reader_project,
                        &ChangeListQuery::default(),
                        "host-reader",
                        true,
                    )
                    .map_err(ErrorInput::from)
            })
        })();
        sent.send(result).unwrap();
    });
    let observed = received.recv_timeout(Duration::from_secs(1));
    let other_result = registry.write_owned(&other, |repository| {
        repository
            .create_change(
                &other,
                CommandId::from("independent".to_owned()),
                CreateChangeInput {
                    title: "Other".into(),
                    description: "Independent".into(),
                    destination_ref: Some("main".into()),
                    ..Default::default()
                },
            )
            .map_err(ErrorInput::from)
    });
    drop(transaction);
    writer.join().unwrap().unwrap();
    session_writer.join().unwrap().unwrap();
    configuration_writer.join().unwrap().unwrap();
    reader.join().unwrap();
    let page = observed.unwrap().unwrap();
    assert_eq!(page.items.len(), 1);
    assert_eq!(page.items[0].change.title, "Committed");
    other_result.unwrap();
    assert!(
        registry
            .read_owned(&project, |repository| {
                repository
                    .change(&project, &ChangeId::from("missing".to_owned()))
                    .map_err(ErrorInput::from)
            })
            .is_err()
    );
    assert!(
        registry
            .write_owned(&project, |repository| {
                repository
                    .begin_project(&project, &[], &[])
                    .map(|_| ())
                    .map_err(ErrorInput::from)
            })
            .is_ok()
    );
    lifecycle.set("Quiescing");
    assert!(
        registry
            .read_owned(&project, |_| Ok::<(), ErrorInput>(()))
            .is_err()
    );
    assert!(
        registry
            .read_owned_recovery(&project, &ProjectLifecycle::preparing(), |_| {
                Ok::<(), ErrorInput>(())
            })
            .is_err()
    );
    assert!(
        registry
            .read_owned_recovery(&project, &lifecycle, |_| Ok::<(), ErrorInput>(()))
            .is_ok()
    );
    assert!(
        registry
            .read_owned_continuation(&project, &permit, |_| Ok::<(), ErrorInput>(()))
            .is_ok()
    );
    let session_scope = sdable_core::session::SessionReadScope::Project;
    assert!(sessions.read(&project).is_err());
    assert!(
        sessions
            .read_recovery(&project, &session_scope, &ProjectLifecycle::preparing())
            .is_err()
    );
    assert!(
        sessions
            .read_recovery(&project, &session_scope, &lifecycle)
            .is_ok()
    );
    assert!(
        sessions
            .read_continuation_scope(&project, &session_scope, &permit)
            .is_ok()
    );
    sessions.remove(&project).unwrap();
    configurations.remove(&project).unwrap();
    registry.remove(&project).unwrap();
    assert!(
        sessions
            .read_recovery(
                &project,
                &sdable_core::session::SessionReadScope::Project,
                &lifecycle
            )
            .is_err()
    );
    assert!(
        sessions
            .read_continuation_scope(
                &project,
                &sdable_core::session::SessionReadScope::Project,
                &permit
            )
            .is_err()
    );
    assert!(sessions.read(&other).is_ok());
    assert!(stale_reader.lock_recovery(&lifecycle).is_err());
    assert!(stale_reader.lock_continuation(&permit).is_err());
    assert!(
        registry
            .read_owned(&other, |_| Ok::<(), ErrorInput>(()))
            .is_ok()
    );
}

#[test]
fn reader_guards_are_owner_leases_and_return_to_the_bounded_pool() {
    let directory = tempfile::tempdir().unwrap();
    let project = ProjectId::from("reader-lease".to_owned());
    let path = directory.path().join("project.sqlite3");
    let mut repository = AuthorityRepository::create_project(&path, &project).unwrap();
    repository
        .create_change(
            &project,
            CommandId::from("seed".to_owned()),
            CreateChangeInput {
                title: "Leased".into(),
                description: "Leased".into(),
                destination_ref: Some("main".into()),
                ..Default::default()
            },
        )
        .unwrap();
    let registry = ProjectAuthorityRegistry::default();
    registry
        .insert_with_lifecycle(
            project.clone(),
            repository,
            ProjectLifecycle::active_for_test(),
        )
        .unwrap();
    for _ in 0..8 {
        registry
            .read_owned(&project, |repository| {
                repository.with_read_snapshot(|_| Ok(()))
            })
            .unwrap();
    }
    registry
        .reader(&project)
        .unwrap()
        .check_available()
        .unwrap();
    registry.read_owned(&project, |_| Ok(())).unwrap();
}

#[test]
fn owner_write_boundary_holds_the_debug_guard_only_inside_the_command() {
    let directory = tempfile::tempdir().unwrap();
    let project = ProjectId::from("owner-debug-guard".to_owned());
    let path = directory.path().join("project.sqlite3");
    let repository = AuthorityRepository::create_project(&path, &project).unwrap();
    let registry = ProjectAuthorityRegistry::default();
    registry
        .insert_with_lifecycle(
            project.clone(),
            repository,
            ProjectLifecycle::active_for_test(),
        )
        .unwrap();
    assert!(!authority_guard_held_on_current_thread());
    registry
        .write_owned(&project, |_| {
            assert!(authority_guard_held_on_current_thread());
            assert!(std::panic::catch_unwind(assert_publish_has_no_authority_guard).is_err());
            Ok(())
        })
        .unwrap();
    assert!(!authority_guard_held_on_current_thread());
    assert_publish_has_no_authority_guard();
}
