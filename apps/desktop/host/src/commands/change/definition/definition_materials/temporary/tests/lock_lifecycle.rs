#![cfg(test)]
use super::*;
use crate::commands::definition_materials::test_git;
#[cfg(unix)]
use std::io::{Read, Write};
#[cfg(unix)]
use std::os::fd::AsRawFd;
#[cfg(unix)]
use std::os::unix::{net::UnixStream, process::CommandExt};

#[cfg(unix)]
#[test]
fn concurrent_fork_retains_use_lock_until_exec() {
    let (root, commit) = repository();
    let scope =
        support::registered_scope(&test_git(), root.path(), "session:fork-handoff", &commit);
    let lease = use_lease::UseLease::acquire(&scope, false).unwrap();
    let (mut parent, child) = UnixStream::pair().unwrap();
    let descriptor = child.as_raw_fd();
    let pending = std::thread::spawn(move || {
        let mut command = Command::new("/usr/bin/true");
        unsafe {
            command.pre_exec(move || {
                let byte = 1_u8;
                if libc::write(descriptor, (&byte as *const u8).cast(), 1) != 1 {
                    return Err(std::io::Error::last_os_error());
                }
                let mut release = 0_u8;
                if libc::read(descriptor, (&mut release as *mut u8).cast(), 1) != 1 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
        let mut process = command.spawn().unwrap();
        drop(child);
        assert!(process.wait().unwrap().success());
    });
    parent
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    parent.read_exact(&mut [0]).unwrap();
    lease.release().unwrap();
    let busy = use_lease::UseLease::acquire(&scope, true).err();
    parent.write_all(&[1]).unwrap();
    pending.join().unwrap();
    assert!(
        busy.is_some(),
        "the controlled pre-exec child still holds a reference"
    );
    use_lease::UseLease::acquire(&scope, true)
        .unwrap()
        .release()
        .unwrap();
}

#[cfg(unix)]
#[test]
fn direct_exit_retains_owner_until_inherited_use_lock_is_released() {
    let (root, commit) = repository();
    let owner = "session:descendant-use";
    let (scope, fresh, store) = support::seeded(&test_git(), root.path(), owner, &commit);
    let (project_id, database_path) = support::test_project(root.path());
    let execution = Arc::new(Execution {
        scope,
        store,
        command_failure: Mutex::new(None),
        closing: AtomicBool::new(false),
        cancelled: Arc::new(AtomicBool::new(false)),
        project_id,
        database_path,
    });
    let workspace = test_git()
        .ensure_workspace_at_commit(root.path(), &fresh.workspace_id, &commit, Some("HEAD"))
        .unwrap();
    let release = root.path().join("release-descendant");
    let script = r#"
import os, sys, time
read_fd, write_fd = os.pipe()
pid = os.fork()
if pid == 0:
    os.close(read_fd)
    os.setsid()
    os.write(write_fd, b"R")
    os.close(write_fd)
    deadline = time.monotonic() + 15
    while not os.path.exists(sys.argv[1]) and time.monotonic() < deadline:
        time.sleep(0.01)
    os._exit(0)
os.close(write_fd)
assert os.read(read_fd, 1) == b"R"
os._exit(0)
"#;
    let result = material_output(
        &execution,
        Command::new("/usr/bin/python3")
            .args(["-c", script])
            .arg(&release)
            .current_dir(&workspace.path),
        None,
        Duration::from_millis(250),
    );
    let record_before_release = execution.snapshot().unwrap();
    let busy = use_lease::UseLease::acquire(&execution.scope, true).err();
    let cleanup_while_busy = cleanup::recover(&execution, &test_git());
    let retained = execution.snapshot().unwrap();
    fs::write(&release, "release").unwrap();
    wait_for(|| {
        use_lease::UseLease::acquire(&execution.scope, true)
            .is_ok_and(|lease| lease.release().is_ok())
    });
    let next = material_output(
        &execution,
        Command::new("/bin/echo")
            .arg("continued-original-owner")
            .current_dir(&workspace.path),
        None,
        Duration::from_secs(2),
    )
    .unwrap();
    assert_eq!(next.stdout, b"continued-original-owner\n");
    cleanup::recover(&execution, &test_git()).unwrap();
    drop(execution);
    recover_material(&test_git(), root.path(), owner).unwrap();
    clean(root.path(), owner);
    assert!(
        busy.is_some(),
        "descendant was observed holding the real system lock"
    );
    assert!(
        result.is_err(),
        "direct exit must not report resource settlement"
    );
    assert!(
        record_before_release.process.is_some(),
        "retain the original recovery owner"
    );
    assert!(cleanup_while_busy.is_err());
    assert_eq!(retained.generation, fresh.generation);
    assert!(!retained.cleanup_complete);
    let error = ErrorScope::named("agentToolFailed").capture(result.unwrap_err());
    assert_eq!(error.context["materialOwner"], owner);
    assert_eq!(error.context["materialGeneration"], fresh.generation);
    assert_eq!(error.context["materialPhase"], "verifyUseRelease");
    assert_eq!(error.context["lockHolder"], "unknown");
    assert!(error.context["registeredProcess"].is_object());
}

#[cfg(unix)]
#[test]
fn concurrent_fork_handoff_waits_for_actual_release_within_the_original_budget() {
    let (root, commit) = repository();
    let scope =
        support::registered_scope(&test_git(), root.path(), "session:bounded-handoff", &commit);
    let lease = use_lease::UseLease::acquire(&scope, false).unwrap();
    let (mut parent, child) = UnixStream::pair().unwrap();
    let descriptor = child.as_raw_fd();
    let pending = std::thread::spawn(move || {
        let mut command = Command::new("/usr/bin/true");
        unsafe {
            command.pre_exec(move || {
                let mut byte = 1_u8;
                if libc::write(descriptor, (&byte as *const u8).cast(), 1) != 1
                    || libc::read(descriptor, (&mut byte as *mut u8).cast(), 1) != 1
                {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
        let mut process = command.spawn().unwrap();
        drop(child);
        assert!(process.wait().unwrap().success());
    });
    parent
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    parent.read_exact(&mut [0]).unwrap();
    lease.release().unwrap();
    assert!(
        use_lease::UseLease::acquire_until(
            &scope,
            true,
            Instant::now() + Duration::from_millis(30),
        )
        .is_err()
    );
    let releaser = std::thread::spawn(move || {
        parent.write_all(&[1]).unwrap();
        pending.join().unwrap();
    });
    use_lease::UseLease::acquire_until(&scope, true, Instant::now() + Duration::from_secs(2))
        .unwrap()
        .release()
        .unwrap();
    releaser.join().unwrap();
}

#[cfg(unix)]
#[test]
fn descendant_output_is_read_after_actual_release_without_replaying_the_command() {
    let (root, commit) = repository();
    let owner = "session:descendant-output";
    let (scope, fresh, store) = support::seeded(&test_git(), root.path(), owner, &commit);
    let (project_id, database_path) = support::test_project(root.path());
    let execution = Arc::new(Execution {
        scope,
        store,
        command_failure: Mutex::new(None),
        closing: AtomicBool::new(false),
        cancelled: Arc::new(AtomicBool::new(false)),
        project_id,
        database_path,
    });
    let workspace = test_git()
        .ensure_workspace_at_commit(root.path(), &fresh.workspace_id, &commit, Some("HEAD"))
        .unwrap();
    let release = root.path().join("release-output");
    let release_from_observer = release.clone();
    let source = root.path().to_path_buf();
    let observer = std::thread::spawn(move || {
        wait_for(|| {
            read_record(&source, owner).process.is_some_and(|identity| {
                crate::resource_owner::owned_group_members(&identity)
                    .is_ok_and(|members| members.is_empty())
            })
        });
        fs::write(release_from_observer, "release").unwrap();
    });
    let output = material_output(
        &execution,
        Command::new("/usr/bin/python3")
            .args([
                "-c",
                r#"
import os, sys, time
r, w = os.pipe()
if os.fork() == 0:
    os.close(r)
    os.setsid()
    os.write(w, b"R")
    os.close(w)
    deadline = time.monotonic() + 10
    while not os.path.exists(sys.argv[1]) and time.monotonic() < deadline:
        time.sleep(0.01)
    os.write(1, b"late-descendant-output\n")
    os._exit(0)
os.close(w)
assert os.read(r, 1) == b"R"
os.write(1, b"direct-output\n")
os._exit(0)
"#,
            ])
            .arg(&release)
            .current_dir(&workspace.path),
        None,
        Duration::from_secs(3),
    );
    observer.join().unwrap();
    let output = output.unwrap();
    assert!(output.status.success());
    assert_eq!(output.stdout, b"direct-output\nlate-descendant-output\n");
    assert!(execution.snapshot().unwrap().process.is_none());
    cleanup::recover(&execution, &test_git()).unwrap();
    drop(execution);
    recover_material(&test_git(), root.path(), owner).unwrap();
    clean(root.path(), owner);
}

#[cfg(unix)]
#[test]
fn command_timeout_settles_the_real_child_before_material_cleanup() {
    let (root, commit) = repository();
    let owner = "change:timeout";
    let (scope, fresh, store) = support::seeded(&test_git(), root.path(), owner, &commit);
    let (project_id, database_path) = support::test_project(root.path());
    let execution = Arc::new(Execution {
        scope,
        store,
        command_failure: Mutex::new(None),
        closing: AtomicBool::new(false),
        cancelled: Arc::new(AtomicBool::new(false)),
        project_id,
        database_path,
    });
    let git = test_git().with_executor(process::executor(Arc::clone(&execution)));
    let workspace = git
        .ensure_workspace_at_commit(root.path(), &fresh.workspace_id, &commit, Some("HEAD"))
        .unwrap();
    let error = material_output(
        &execution,
        Command::new("/bin/sleep")
            .arg("30")
            .current_dir(&workspace.path),
        None,
        Duration::from_millis(25),
    )
    .unwrap_err();
    let error = ErrorScope::named("defineChangeFailed").capture(error);
    assert_eq!(
        error.code,
        ErrorScope::named("processExecutionTimedOut")
            .descriptor()
            .code
    );
    assert!(execution.snapshot().unwrap().process.is_none());
    cleanup::recover(&execution, &git).unwrap();
    drop(git);
    drop(execution);
    recover_material(&test_git(), root.path(), owner).unwrap();
    clean(root.path(), owner);
}

#[cfg(unix)]
#[test]
fn direct_child_exit_does_not_leave_its_background_process_group_running() {
    let (root, commit) = repository();
    let identity =
        with_material(
            &test_git(),
            root.path(),
            "change:background",
            &commit,
            "HEAD",
            |_git, workspace, executor| {
                let output = test_output(executor, Command::new("/bin/sh").args([
            "-c", "printf '%s\\n' $$; /bin/ps -p $$ -o lstart=; /bin/sleep 30 & printf done",
        ]).current_dir(workspace), None)?;
                assert!(output.status.success());
                let stdout = String::from_utf8(output.stdout).unwrap();
                let mut lines = stdout.lines();
                Ok(crate::resource_owner::ProcessIdentity {
                    supervisor_pid: lines.next().unwrap().parse().unwrap(),
                    supervisor_started_at: lines.next().unwrap().trim().to_owned(),
                })
            },
        )
        .unwrap();
    assert!(
        crate::resource_owner::owned_group_members(&identity)
            .unwrap()
            .is_empty()
    );
    clean(root.path(), "change:background");
}

#[cfg(unix)]
#[test]
fn observed_definition_command_receives_samples_after_durable_registration() {
    struct Observer {
        execution: Arc<Execution>,
        bytes: Mutex<Vec<u8>>,
    }
    impl sdable_core::command_execution::CommandObserver for Observer {
        fn observe(&self, bytes: &[u8]) -> Result<(), ErrorInput> {
            if self.execution.snapshot()?.process.is_none() {
                return Err(ErrorInput::message("sample arrived before registration"));
            }
            self.bytes.lock().unwrap().extend_from_slice(bytes);
            Ok(())
        }
        fn check(&self) -> Result<(), ErrorInput> {
            Ok(())
        }
    }
    let (root, commit) = repository();
    let owner = "session:observed-definition";
    let (scope, fresh, store) = support::seeded(&test_git(), root.path(), owner, &commit);
    let (project_id, database_path) = support::test_project(root.path());
    let execution = Arc::new(Execution {
        scope,
        store,
        command_failure: Mutex::new(None),
        closing: AtomicBool::new(false),
        cancelled: Arc::new(AtomicBool::new(false)),
        project_id,
        database_path,
    });
    let workspace = test_git()
        .ensure_workspace_at_commit(root.path(), &fresh.workspace_id, &commit, Some("HEAD"))
        .unwrap();
    let observer = Arc::new(Observer {
        execution: execution.clone(),
        bytes: Mutex::new(Vec::new()),
    });
    let mut command = Command::new("/bin/sh");
    command
        .args(["-c", "printf sample"])
        .current_dir(&workspace.path);
    let output = process::executor(execution.clone())
        .output_observed(
            command,
            None,
            Duration::from_secs(5),
            Box::new(()),
            observer.clone(),
        )
        .unwrap();
    assert!(output.status.success());
    assert!(output.stdout.is_empty());
    assert_eq!(&*observer.bytes.lock().unwrap(), b"sample");
    let mut ordinary = Command::new("/bin/sh");
    ordinary
        .args(["-c", "printf ordinary"])
        .current_dir(&workspace.path);
    let output = process::executor(execution.clone())
        .output_cleanup(
            ordinary,
            None,
            Duration::from_secs(5),
            Box::new(()),
            observer.clone(),
        )
        .unwrap();
    assert!(output.status.success());
    assert_eq!(output.stdout, b"ordinary");
    assert_eq!(&*observer.bytes.lock().unwrap(), b"sample");
    cleanup::recover(&execution, &test_git()).unwrap();
    drop(observer);
    drop(execution);
    recover_material(&test_git(), root.path(), owner).unwrap();
    clean(root.path(), owner);
}

#[test]
fn waiting_for_actual_material_use_lock_allows_same_project_authority_commit() {
    use sdable_core::session::DefinitionPlanRepository;
    use sdable_core::{
        authority::{CommandId, CreateChangeInput},
        authority_storage::AuthorityRepository,
    };
    let (root, commit) = repository();
    let owner = "session:project-write-outside-material-use";
    let (scope, fresh, store) = support::seeded(&test_git(), root.path(), owner, &commit);
    let (project, database) = support::test_project(root.path());
    let blocker = use_lease::UseLease::acquire(&scope, false).unwrap();
    let (entered, waiting) = std::sync::mpsc::channel();
    let waiter_project = project.clone();
    let waiter_database = database.clone();
    let generation = fresh.generation.clone();
    let waiter = std::thread::spawn(move || {
        DefinitionPlanRepository::open(&waiter_database, &waiter_project)
            .unwrap()
            .with_active_material_generation(owner, &generation, |_| {
                entered.send(()).unwrap();
                use_lease::UseLease::acquire_until(
                    &scope,
                    true,
                    Instant::now() + Duration::from_secs(5),
                )
            })
    });
    waiting.recv_timeout(Duration::from_secs(5)).unwrap();
    let mut authority = AuthorityRepository::open_project(&database, &project).unwrap();
    let result = authority.create_change(
        &project,
        CommandId::from("during-material-wait".to_owned()),
        CreateChangeInput {
            title: "Written while material waits".into(),
            description: "Same Project".into(),
            ..Default::default()
        },
    );
    blocker.release().unwrap();
    waiter.join().unwrap().unwrap().release().unwrap();
    let change = result.expect("material lock wait must not hold Project write admission");
    assert_eq!(
        authority.change(&project, &change.id).unwrap().title,
        "Written while material waits"
    );
    drop(store);
    recover_material(&test_git(), root.path(), owner).unwrap();
    clean(root.path(), owner);
}
