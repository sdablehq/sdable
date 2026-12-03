#![cfg(test)]
use super::*;
use sdable_core::command_execution::{CommandExecutor, CommandObserver};
use std::{
    process::{Command, Output},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::Duration,
};

struct PausedCleanup {
    native: Arc<dyn CommandExecutor>,
    entered: mpsc::Sender<()>,
    release: Mutex<mpsc::Receiver<()>>,
    paused: AtomicBool,
}
impl PausedCleanup {
    fn pause_deletion(&self, command: &Command) {
        let args: Vec<_> = command.get_args().collect();
        if args.iter().any(|arg| *arg == "update-ref")
            && args.iter().any(|arg| *arg == "-d")
            && !self.paused.swap(true, Ordering::AcqRel)
        {
            self.entered.send(()).unwrap();
            self.release
                .lock()
                .unwrap()
                .recv_timeout(Duration::from_secs(20))
                .unwrap();
        }
    }
}
impl CommandExecutor for PausedCleanup {
    fn output(
        &self,
        command: Command,
        input: Option<Vec<u8>>,
        timeout: Duration,
        lease: Box<dyn Send>,
    ) -> Result<Output, ErrorInput> {
        self.pause_deletion(&command);
        self.native.output(command, input, timeout, lease)
    }
    fn output_cleanup(
        &self,
        command: Command,
        input: Option<Vec<u8>>,
        timeout: Duration,
        lease: Box<dyn Send>,
        observer: Arc<dyn CommandObserver>,
    ) -> Result<Output, ErrorInput> {
        self.pause_deletion(&command);
        self.native
            .output_cleanup(command, input, timeout, lease, observer)
    }
    fn output_observed(
        &self,
        command: Command,
        input: Option<Vec<u8>>,
        timeout: Duration,
        lease: Box<dyn Send>,
        observer: Arc<dyn CommandObserver>,
    ) -> Result<Output, ErrorInput> {
        self.native
            .output_observed(command, input, timeout, lease, observer)
    }
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "Finite test threads run actual discard cleanup and are joined before teardown."
)]
fn discard_owner_projects_its_typed_business_scope_during_actual_cleanup() {
    let root = tempfile::tempdir().unwrap();
    for args in [
        vec!["init", "-b", "main"],
        vec![
            "-c",
            "user.name=Fixture",
            "-c",
            "user.email=fixture@example.test",
            "commit",
            "--allow-empty",
            "-m",
            "base",
        ],
    ] {
        let output = Command::new("git")
            .arg("-C")
            .arg(root.path())
            .args(args)
            .output()
            .unwrap();
        assert!(output.status.success());
    }
    let host = crate::git::Git::new(crate::control_plane::process::command_executor());
    let native = host.session();
    let commit = native.resolve_ref(root.path(), "HEAD").unwrap();
    let workspace = native
        .ensure_workspace_at_commit(root.path(), "discard-identity", &commit, None)
        .unwrap();
    let project = ProjectId::from("discard-project".to_owned());
    let change = sdable_core::authority::ChangeId::from("discard-change".to_owned());
    let key = scope(&project, &change);
    let mut owner = AcceptPreparationOwner::default();
    owner.cleanup.insert(
        key.clone(),
        PreparationCleanup {
            id: "discard-identity".into(),
            common: workspace.common_dir.clone(),
            commit: Some(commit),
        },
    );
    let owner = Arc::new(Mutex::new(owner));
    let (notices, received) = mpsc::channel();
    host.observe_write_waits(Arc::new(move |notice| {
        let _ = notices.send(notice);
    }))
    .unwrap();
    let (entered, entry) = mpsc::channel();
    let (release, released) = mpsc::channel();
    let cleanup = native.with_executor(Arc::new(PausedCleanup {
        native: crate::control_plane::process::command_executor(),
        entered,
        release: Mutex::new(released),
        paused: AtomicBool::new(false),
    }));
    let source = root.path().to_owned();
    let cleanup_key = key.clone();
    let cleanup_owner = owner.clone();
    let cleaning = std::thread::spawn(move || {
        discard_preparation(
            &cleanup_owner,
            &cleanup,
            &source,
            &cleanup_key,
            "discard-identity",
            || Ok(None),
        )
        .unwrap();
    });
    entry.recv_timeout(Duration::from_secs(10)).unwrap();
    let cancel = Arc::new(AtomicBool::new(false));
    let checked = cancel.clone();
    let waiting = native.with_request_check(Arc::new(move || {
        if checked.load(Ordering::Acquire) {
            Err(
                sdable_core::error::ErrorScope::named("gitOperationCancelled")
                    .message("cancel contender")
                    .into(),
            )
        } else {
            Ok(())
        }
    }));
    let source = root.path().to_owned();
    let invoked = Arc::new(AtomicBool::new(false));
    let called = invoked.clone();
    let contender = std::thread::spawn(move || {
        waiting.with_workspace_write(
            &source,
            crate::git::ReceiptOwner {
                project_id: "contender-project".to_owned().into(),
                command_id: "contender".into(),
            },
            |_| {
                called.store(true, Ordering::Release);
                Ok(())
            },
        )
    });
    let notice = received.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(notice["gitWriteWait"]["projectId"], project.as_str());
    assert_eq!(notice["gitWriteWait"]["changeId"], change.as_str());
    assert_eq!(
        notice["gitWriteWait"]["operation"],
        "remove_workspace_with_basis"
    );
    assert!(native.observe(root.path()).is_ok());
    cancel.store(true, Ordering::Release);
    let error = contender.join().unwrap().unwrap_err();
    let busy = error
        .find_source::<sdable_core::error::ScopedError>()
        .unwrap();
    assert_eq!(busy.context["gitWriteWait"]["projectId"], project.as_str());
    assert_eq!(busy.context["gitWriteWait"]["changeId"], change.as_str());
    assert_eq!(
        busy.context["gitWriteWait"]["operation"],
        "remove_workspace_with_basis"
    );
    assert!(!invoked.load(Ordering::Acquire));
    println!("discard waiting={notice} busy={}", busy.context);
    release.send(()).unwrap();
    cleaning.join().unwrap();
    assert!(!lock_owner(&owner).unwrap().cleanup.contains_key(&key));
    assert!(!workspace.path.exists());
    assert!(
        native
            .resolve_ref(
                root.path(),
                &crate::git::workspace_branch("discard-identity").unwrap()
            )
            .is_err()
    );
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "Bounded threads exercise the production global owner mutex and real Git admission queue."
)]
fn queued_cleanup_releases_global_mutex_keeps_key_exclusive_and_retries_original_basis() {
    for replacement in [false, true] {
        let root = tempfile::tempdir().unwrap();
        for args in [
            vec!["init", "-b", "main"],
            vec![
                "-c",
                "user.name=Fixture",
                "-c",
                "user.email=fixture@example.test",
                "commit",
                "--allow-empty",
                "-m",
                "base",
            ],
        ] {
            let output = Command::new("git")
                .arg("-C")
                .arg(root.path())
                .args(args)
                .output()
                .unwrap();
            assert!(output.status.success());
        }
        let host = crate::git::Git::new(crate::control_plane::process::command_executor());
        let git = host.session();
        let commit = git.resolve_ref(root.path(), "HEAD").unwrap();
        let id = "queued-accept-cleanup";
        let workspace = git
            .ensure_workspace_at_commit(root.path(), id, &commit, None)
            .unwrap();
        let key = scope(
            &"project-a".to_owned().into(),
            &"change-a".to_owned().into(),
        );
        let other = scope(
            &"project-b".to_owned().into(),
            &"change-b".to_owned().into(),
        );
        let slot = Arc::new(Mutex::new(AcceptPreparationOwner::default()));
        lock_owner(&slot).unwrap().cleanup.insert(
            key.clone(),
            PreparationCleanup {
                id: id.into(),
                common: workspace.common_dir.clone(),
                commit: Some(commit.clone()),
            },
        );
        let (notices, received) = mpsc::channel();
        host.observe_write_waits(Arc::new(move |notice| {
            let _ = notices.send(notice);
        }))
        .unwrap();
        let (entered, entry) = mpsc::channel();
        let (release, released) = mpsc::channel();
        let source = root.path().to_owned();
        let holder_git = git.clone();
        let holder = std::thread::spawn(move || {
            holder_git.with_workspace_write(
                &source,
                crate::git::ReceiptOwner {
                    project_id: "holder-project".to_owned().into(),
                    command_id: "held-write".into(),
                },
                |_| {
                    entered.send(()).unwrap();
                    released.recv_timeout(Duration::from_secs(20)).unwrap();
                    Ok(())
                },
            )
        });
        entry.recv_timeout(Duration::from_secs(5)).unwrap();
        let cancel = Arc::new(AtomicBool::new(false));
        let checked = cancel.clone();
        let waiting = git.with_request_check(Arc::new(move || {
            if checked.load(Ordering::Acquire) {
                Err(
                    sdable_core::error::ErrorScope::named("gitOperationCancelled")
                        .message("cancel preparation cleanup wait")
                        .into(),
                )
            } else {
                Ok(())
            }
        }));
        let waiting_slot = slot.clone();
        let waiting_key = key.clone();
        let source = root.path().to_owned();
        let worker = std::thread::spawn(move || {
            if replacement {
                tests::retire_previous(&waiting_slot, &waiting, &source, &waiting_key, None)
            } else {
                discard_preparation(&waiting_slot, &waiting, &source, &waiting_key, id, || {
                    Ok(None)
                })
            }
        });
        let notice = received.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(notice["gitWriteWait"]["owner"]["commandId"], "held-write");
        {
            let mut owner = slot
                .try_lock()
                .expect("queued Git must release the global owner mutex");
            owner.begin(&other).expect("B can begin while A queues");
            assert!(owner.begin(&key).is_err(), "A remains exclusive");
        }
        assert!(discard_preparation(&slot, &git, root.path(), &key, id, || Ok(None)).is_err());
        assert!(tests::retire_previous(&slot, &git, root.path(), &key, None).is_err());
        assert!(workspace.path.exists());
        cancel.store(true, Ordering::Release);
        let error = worker.join().unwrap().unwrap_err();
        let busy = error
            .find_source::<sdable_core::error::ScopedError>()
            .unwrap();
        assert_eq!(
            busy.context["gitWriteWait"]["owner"]["commandId"],
            "held-write"
        );
        {
            let owner = lock_owner(&slot).unwrap();
            assert!(!owner.busy.contains(&key));
            assert!(owner.busy.contains(&other));
            let retained = &owner.cleanup[&key];
            assert_eq!(retained.id, id);
            assert_eq!(retained.common, workspace.common_dir);
            assert_eq!(retained.commit.as_deref(), Some(commit.as_str()));
        }
        assert!(
            workspace.path.exists(),
            "cancelled queue must not remove files"
        );
        assert_eq!(
            git.resolve_ref(root.path(), &crate::git::workspace_branch(id).unwrap())
                .unwrap(),
            commit
        );
        release.send(()).unwrap();
        holder.join().unwrap().unwrap();
        if replacement {
            tests::retire_previous(&slot, &git, root.path(), &key, None).unwrap();
        } else {
            discard_preparation(&slot, &git, root.path(), &key, id, || Ok(None)).unwrap();
        }
        assert!(!workspace.path.exists());
        assert!(!lock_owner(&slot).unwrap().cleanup.contains_key(&key));
        assert!(
            git.resolve_ref(root.path(), &crate::git::workspace_branch(id).unwrap())
                .is_err()
        );
        finish_preparation(&slot, &other, Ok(())).unwrap();
        println!(
            "replacement={replacement}: A queued, B admitted, duplicate A rejected, cancellation preserved basis, retry settled original allocation; wait={notice}"
        );
    }
}
