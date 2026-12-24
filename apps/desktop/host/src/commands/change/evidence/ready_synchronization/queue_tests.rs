#![cfg(test)]
use super::{synchronization_result, tests::git};
use crate::git::{Git, ReceiptOwner};
use sdable_core::error::{ErrorInput, ErrorScope};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc,
};
use std::time::Duration;

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "Finite test threads execute the production scoped Git API and are joined before fixture teardown."
)]
fn ready_workspace_scope_and_cleanup_compete_with_cancel_and_settlement() {
    let root = tempfile::tempdir().unwrap();
    git(root.path(), &["init", "-b", "main"]);
    git(root.path(), &["config", "user.name", "Fixture"]);
    git(
        root.path(),
        &["config", "user.email", "fixture@example.test"],
    );
    git(root.path(), &["commit", "--allow-empty", "-m", "base"]);
    let base = git(root.path(), &["rev-parse", "HEAD"]);
    let owner = Git::new(crate::control_plane::process::command_executor());
    let native = owner.session();
    let ready = native
        .ensure_workspace_at_commit(root.path(), "ready-queue", &base, None)
        .unwrap();
    let cleanup = native
        .ensure_workspace_at_commit(root.path(), "queued-cleanup", &base, None)
        .unwrap();
    let basis = native.synchronization_basis(&ready, &base).unwrap();
    let project: sdable_core::ProjectId = "queue-project".to_owned().into();
    let change: sdable_core::authority::ChangeId = "ready-change".to_owned().into();
    let (notices, received) = mpsc::channel();
    owner
        .observe_write_waits(Arc::new(move |notice| {
            let _ = notices.send(notice);
        }))
        .unwrap();
    let (entered, entry) = mpsc::channel();
    let (release, released) = mpsc::channel();
    let scoped = native
        .with_business_scope(project.clone(), Some(change.clone()))
        .with_operation("readySynchronization");
    let ready_worker = std::thread::spawn(move || {
        scoped.with_workspace_write(
            &basis.workspace,
            ReceiptOwner {
                project_id: project,
                command_id: "ready-request".into(),
            },
            |operation| {
                entered.send(()).unwrap();
                released.recv_timeout(Duration::from_secs(10)).unwrap();
                synchronization_result(operation.synchronize_workspace(&basis))
            },
        )
    });
    entry.recv_timeout(Duration::from_secs(5)).unwrap();
    let cancelled = Arc::new(AtomicBool::new(false));
    let check = cancelled.clone();
    let waiting = native.with_request_check(Arc::new(move || {
        if check.load(Ordering::Acquire) {
            Err(ErrorScope::named("gitOperationCancelled")
                .message("cancel queued cleanup")
                .into())
        } else {
            Ok(())
        }
    }));
    let source = root.path().to_owned();
    let commit = base.clone();
    let cancelled_worker = std::thread::spawn(move || {
        waiting.remove_temporary_workspace(&source, "queued-cleanup", &commit)
    });
    let notice = received.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(notice["gitWriteWait"]["status"], "waiting");
    assert_eq!(notice["gitWriteWait"]["changeId"], change.as_str());
    assert_eq!(notice["gitWriteWait"]["operation"], "readySynchronization");
    assert!(native.observe(&ready.path).is_ok());
    assert!(cleanup.path.exists());
    cancelled.store(true, Ordering::Release);
    let error = ErrorInput::source(cancelled_worker.join().unwrap().unwrap_err());
    let diagnostic = error
        .find_source::<sdable_core::error::ScopedError>()
        .unwrap();
    assert_eq!(diagnostic.context["gitWriteWait"]["reason"], "cancelled");
    assert_eq!(
        diagnostic.context["gitWriteWait"]["changeId"],
        change.as_str()
    );
    assert!(cleanup.path.exists());
    let waiting = native.clone();
    let source = root.path().to_owned();
    let commit = base.clone();
    let cleanup_worker = std::thread::spawn(move || {
        waiting.remove_temporary_workspace(&source, "queued-cleanup", &commit)
    });
    loop {
        let notice = received.recv_timeout(Duration::from_secs(5)).unwrap();
        if notice["gitWriteWait"]["status"] == "waiting" {
            break;
        }
    }
    release.send(()).unwrap();
    let result = ready_worker.join().unwrap().unwrap();
    assert_eq!(result["status"], "continue");
    cleanup_worker.join().unwrap().unwrap();
    assert!(!cleanup.path.exists());
    assert!(native.observe(&ready.path).is_ok());
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "Finite test threads exercise queued production write scopes and are joined before teardown."
)]
fn queued_ready_reobserves_a_changed_branch_before_git_effects() {
    let root = tempfile::tempdir().unwrap();
    git(root.path(), &["init", "-b", "main"]);
    git(root.path(), &["config", "user.name", "Fixture"]);
    git(
        root.path(),
        &["config", "user.email", "fixture@example.test"],
    );
    git(root.path(), &["commit", "--allow-empty", "-m", "base"]);
    let head = git(root.path(), &["rev-parse", "HEAD"]);
    let host = Git::new(crate::control_plane::process::command_executor());
    let native = host.session();
    let workspace = native
        .ensure_workspace_at_commit(root.path(), "stale-ready", &head, None)
        .unwrap();
    let basis = native.synchronization_basis(&workspace, &head).unwrap();
    let (notices, received) = mpsc::channel();
    host.observe_write_waits(Arc::new(move |notice| {
        let _ = notices.send(notice);
    }))
    .unwrap();
    let (entered, entry) = mpsc::channel();
    let (release, released) = mpsc::channel();
    let holder = native.clone();
    let source = root.path().to_owned();
    let holding = std::thread::spawn(move || {
        holder.with_workspace_write(
            &source,
            ReceiptOwner {
                project_id: "holding-project".to_owned().into(),
                command_id: "holding-write".into(),
            },
            |_| {
                entered.send(()).unwrap();
                released.recv_timeout(Duration::from_secs(10)).unwrap();
                Ok(())
            },
        )
    });
    entry.recv_timeout(Duration::from_secs(5)).unwrap();
    let waiting = native.clone();
    let queued = std::thread::spawn(move || {
        waiting.with_workspace_write(
            &basis.workspace,
            ReceiptOwner {
                project_id: "ready-project".to_owned().into(),
                command_id: "queued-ready".into(),
            },
            |operation| synchronization_result(operation.synchronize_workspace(&basis)),
        )
    });
    let notice = received.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(notice["gitWriteWait"]["status"], "waiting");
    git(&workspace.path, &["checkout", "--detach", "HEAD"]);
    release.send(()).unwrap();
    holding.join().unwrap().unwrap();
    let result = queued.join().unwrap().unwrap();
    println!("Ready after queued branch change: {result:?}");
    assert_eq!(result["status"], "continue");
    assert_eq!(result["reason"], "basisChanged");
    assert!(result.get("failure").is_none());
    assert_eq!(git(&workspace.path, &["rev-parse", "HEAD"]), head);
    assert_eq!(
        git(&workspace.path, &["rev-parse", "--abbrev-ref", "HEAD"]),
        "HEAD"
    );
    assert_eq!(git(root.path(), &["rev-parse", "HEAD"]), head);
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "A joined scoped thread waits for the real repository permit while a competing Turn is admitted."
)]
fn queued_ready_rejects_a_new_workspace_turn_before_writing_and_can_retry() {
    use crate::commands::agent_turn_registration_tests::workspace_writers::register_workspace_peer;

    let source = tempfile::tempdir().unwrap();
    git(source.path(), &["init", "-b", "main"]);
    git(source.path(), &["config", "user.name", "Fixture"]);
    git(
        source.path(),
        &["config", "user.email", "fixture@example.test"],
    );
    git(source.path(), &["commit", "--allow-empty", "-m", "base"]);
    let base = git(source.path(), &["rev-parse", "HEAD"]);
    let host = Git::new(crate::control_plane::process::command_executor());
    let native = host.session();
    let workspace = native
        .ensure_workspace_at_commit(source.path(), "ready-writer", &base, None)
        .unwrap();
    std::fs::write(source.path().join("incoming"), "target content").unwrap();
    git(source.path(), &["add", "incoming"]);
    git(source.path(), &["commit", "-m", "advance target"]);
    let target = git(source.path(), &["rev-parse", "HEAD"]);
    let basis = native.synchronization_basis(&workspace, &target).unwrap();
    let (_ready, check, _requester) = ready_worker(&workspace.path);
    check.check().unwrap();

    let aliases = tempfile::tempdir().unwrap();
    let alias = aliases.path().join("same-workspace");
    #[cfg(unix)]
    std::os::unix::fs::symlink(&workspace.path, &alias).unwrap();
    #[cfg(windows)]
    std::os::windows::fs::symlink_dir(&workspace.path, &alias).unwrap();
    let (send, receive) = mpsc::channel();
    host.observe_write_waits(Arc::new(move |notice| {
        let _ = send.send(notice);
    }))
    .unwrap();

    let (mut peer, error) = std::thread::scope(|scope| {
        let (queued, peer) = native
            .with_workspace_write(
                source.path(),
                ReceiptOwner {
                    project_id: check.project.clone(),
                    command_id: "holding-repository".into(),
                },
                |_| {
                    let queued = scope.spawn(|| check.synchronize_workspace(&native, &basis));
                    let notice = receive.recv_timeout(Duration::from_secs(10)).unwrap();
                    assert_eq!(notice["gitWriteWait"]["status"], "waiting");
                    let peer = register_workspace_peer(
                        &check.sessions,
                        &check.registry,
                        &host,
                        &check.project,
                        "competing-turn",
                        &alias,
                    );
                    Ok((queued, peer))
                },
            )
            .unwrap();
        (peer, queued.join().unwrap().unwrap_err())
    });

    assert!(
        error
            .operation_rejection()
            .unwrap()
            .message
            .contains("competing-turn")
    );
    assert_eq!(git(&workspace.path, &["rev-parse", "HEAD"]), base);
    assert!(!workspace.path.join("incoming").exists());
    peer.mark_unknown("peer has yielded the workspace".into())
        .unwrap();
    drop(peer);
    let _other = register_workspace_peer(
        &check.sessions,
        &check.registry,
        &host,
        &check.project,
        "other-workspace-turn",
        source.path(),
    );
    check.check().unwrap();
    check.synchronize_workspace(&native, &basis).unwrap();
    assert_eq!(git(&workspace.path, &["rev-parse", "HEAD"]), target);
    assert_eq!(
        std::fs::read(workspace.path.join("incoming")).unwrap(),
        b"target content"
    );
}

fn ready_worker(
    workspace: &std::path::Path,
) -> (
    tempfile::TempDir,
    super::RequestCheck,
    crate::agent_runtime::SessionTurnGuard,
) {
    use crate::commands::ready_request::test_support::running_project;
    use sdable_core::session::{AgentTrigger, SessionReadScope};
    use sdable_core::work_round::WorkReport;

    let (directory, path, controller, running) = running_project();
    let project = &running.project_id;
    let sessions = Arc::new(crate::agent_runtime::SessionController::new());
    sessions.register(project, path.clone()).unwrap();
    let command = "ready-worker";
    let worker = sessions
        .with_scope_owned(
            project,
            &SessionReadScope::Admission {
                command: command.into(),
                requester: None,
            },
            |previous| {
                let mut next = previous.clone();
                let worker = next
                    .open_change_session(
                        project,
                        running.id.clone(),
                        vec![],
                        running.stage,
                        running.attempt_id.clone(),
                        "codex".into(),
                        command.into(),
                    )
                    .map_err(ErrorInput::source)?;
                let worker = next
                    .bind_intent(&worker.id, AgentTrigger::Run)
                    .map_err(ErrorInput::message)?;
                controller.authority.write_owned(project, |repository| {
                    repository
                        .admit_work_round_worker(project, previous, &next, &worker.id, false, 1)
                })?;
                previous.adopt_committed(next)?;
                Ok(worker)
            },
        )
        .unwrap();
    let receipt = controller
        .register_implementation_objective(&running, &worker, "run", None, 2)
        .unwrap();
    let turn: sdable_core::session::TurnId = "ready-turn".to_owned().into();
    let (cancel, _) = mpsc::channel();
    let guard = sessions
        .register_turn(
            "ready-stream".into(),
            project.clone(),
            worker.id.clone(),
            "model".into(),
            None,
            None,
            None,
            turn.clone(),
            "input".into(),
            "event".into(),
            cancel,
        )
        .unwrap();
    let workspace = workspace.canonicalize().unwrap();
    guard.bind_workspace(&workspace).unwrap();
    let request = controller
        .authority
        .read_owned(project, |repository| {
            let mut rounds = repository.rounds_for_change(project, &running.id)?;
            repository
                .actions_for_change(project, &running.id)?
                .submit_work_round_submission(
                    &mut rounds,
                    &receipt.id,
                    "ready",
                    &worker.id,
                    &turn,
                    "test: Ready worker",
                    &WorkReport {
                        author_summary: "Ready worker".into(),
                        verification: "verified".into(),
                        unresolved_gaps: "none".into(),
                    },
                    3,
                )
                .map(|(request, _)| request)
                .map_err(ErrorInput::message)
        })
        .unwrap();
    let check = super::RequestCheck {
        gate: controller.authority.reader(project).unwrap(),
        path,
        project: project.clone(),
        change: running.id,
        request,
        sessions,
        registry: Default::default(),
        workspace,
        cancellation: None,
        expected_revision: running.revision,
        expected_attempt: running.attempt_id,
        expected_definition_revision: running
            .frozen_definition
            .as_ref()
            .map(|definition| definition.revision),
        expected_definition_fingerprint: running
            .frozen_definition
            .map(|definition| definition.semantic_fingerprint),
    };
    (directory, check, guard)
}
