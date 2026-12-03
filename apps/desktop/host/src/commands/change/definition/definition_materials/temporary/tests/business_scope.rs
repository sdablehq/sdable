#![cfg(test)]
use super::*;
use sdable_core::command_execution::CommandExecutor;
use std::{process::Output, sync::mpsc};

struct DeadlineExecutor {
    native: Arc<dyn CommandExecutor>,
    until: Instant,
}
impl CommandExecutor for DeadlineExecutor {
    fn output(
        &self,
        command: Command,
        input: Option<Vec<u8>>,
        timeout: Duration,
        lease: Box<dyn Send>,
    ) -> Result<Output, ErrorInput> {
        self.native.output(command, input, timeout, lease)
    }
    fn deadline(&self) -> Option<Instant> {
        Some(self.until)
    }
}

#[test]
fn temporary_material_preserves_known_change_in_actual_wait_and_timeout() {
    for (owner, known_change) in [
        ("change:save", Some("change:save")),
        ("change:revision", Some("change:revision")),
        ("session:proposal", None),
        ("change:unresolved-owner", None),
    ] {
        let (root, commit) = repository();
        let (project, database) = support::test_project(root.path());
        let change = known_change.map(|id| sdable_core::authority::ChangeId::from(id.to_owned()));
        let native = crate::control_plane::process::command_executor();
        let host_git = crate::git::Git::new(native.clone());
        let (notices_tx, notices_rx) = mpsc::channel();
        host_git
            .observe_write_waits(Arc::new(move |notice| {
                notices_tx.send(notice).unwrap();
            }))
            .unwrap();
        let (held_tx, held_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();
        std::thread::scope(|threads| {
            let holder_git = &host_git;
            let holder_project = &project;
            let holder_root = &root;
            let holding = threads.spawn(move || {
                let context = MaterialContext {
                    on_started: None,
                    project_id: holder_project,
                    change_id: change.as_ref(),
                    database_path: &database,
                    owner,
                    request_id: "definition-material-holder",
                };
                super::super::with_material(
                    &holder_git.session(),
                    holder_root.path(),
                    &context,
                    &commit,
                    "HEAD",
                    |git, workspace, _| {
                        git.with_workspace_write(
                            workspace,
                            crate::git::ReceiptOwner {
                                project_id: holder_project.clone(),
                                command_id: "definition-material-holder".into(),
                            },
                            |_| {
                                held_tx.send(()).unwrap();
                                release_rx.recv_timeout(Duration::from_secs(10)).unwrap();
                                Ok(())
                            },
                        )
                    },
                )
            });
            if held_rx.recv_timeout(Duration::from_secs(10)).is_err() {
                panic!(
                    "material holder failed before write scope: {:?}",
                    holding.join().unwrap()
                );
            }
            let invoked = AtomicBool::new(false);
            let contender = host_git.session().with_executor(Arc::new(DeadlineExecutor {
                native: native.clone(),
                until: Instant::now() + Duration::from_millis(150),
            }));
            let result = contender.with_workspace_write(
                root.path(),
                crate::git::ReceiptOwner {
                    project_id: project.clone(),
                    command_id: "competing-write".into(),
                },
                |_| {
                    invoked.store(true, Ordering::SeqCst);
                    Ok(())
                },
            );
            release_tx.send(()).unwrap();
            holding.join().unwrap().unwrap();
            assert!(!invoked.load(Ordering::SeqCst));
            let error = ErrorScope::named("gitOperationFailed").capture(result.unwrap_err());
            let wait = &error.context["gitWriteWait"];
            assert_eq!(wait["reason"], "deadline");
            assert_eq!(wait["changeId"], serde_json::json!(known_change));
            assert_eq!(wait["operation"], "workspaceWrite");
            assert_eq!(wait["projectId"], serde_json::json!(project));
            assert_eq!(wait["owner"]["commandId"], "definition-material-holder");
            let notices: Vec<_> = notices_rx.try_iter().collect();
            let waiting = notices
                .iter()
                .find(|notice| notice["gitWriteWait"]["status"] == "waiting")
                .expect("Host emitted real wait observation");
            assert_eq!(
                waiting["gitWriteWait"]["changeId"],
                serde_json::json!(known_change)
            );
            assert_eq!(waiting["gitWriteWait"]["operation"], "workspaceWrite");
            assert_eq!(waiting["gitWriteWait"]["queuePosition"], 1);
            println!("owner={owner} wait={waiting} timeout={}", error.context);
        });
    }
}

#[test]
fn startup_cleanup_wait_uses_registered_project_and_original_request() {
    let (root, commit) = repository();
    let (project, database) = support::test_project(root.path());
    let host = crate::git::Git::new(crate::control_plane::process::command_executor());
    let owner = "change:historical-owner-is-not-a-binding";
    let (_, _, store) = support::seeded(&host.session(), root.path(), owner, &commit);
    drop(store);
    let cancelled = Arc::new(AtomicBool::new(false));
    let observed = cancelled.clone();
    let write_database = database.clone();
    let (write_tx, write_rx) = mpsc::channel();
    let (notice_tx, notice_rx) = mpsc::channel();
    host.observe_write_waits(Arc::new(move |notice| {
        if notice["gitWriteWait"]["status"] == "waiting" {
            let independent_write = (|| -> rusqlite::Result<usize> {
                let connection = rusqlite::Connection::open(&write_database)?;
                connection.busy_timeout(Duration::from_millis(100))?;
                connection.execute(
                    "UPDATE definition_material_generations SET request_id=request_id WHERE owner=?1",
                    [owner],
                )
            })();
            write_tx.send(independent_write).unwrap();
            notice_tx.send(notice).unwrap();
            observed.store(true, Ordering::SeqCst);
        }
    }))
    .unwrap();
    let check = cancelled.clone();
    let recovering = host.session().with_request_check(Arc::new(move || {
        if check.load(Ordering::SeqCst) {
            Err("stop queued recovery".into())
        } else {
            Ok(())
        }
    }));
    let (held_tx, held_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    std::thread::scope(|threads| {
        let holder = host.session();
        let source = root.path();
        let holder_project = project.clone();
        let worker = threads.spawn(move || {
            holder.with_workspace_write(
                source,
                crate::git::ReceiptOwner {
                    project_id: holder_project,
                    command_id: "other-writer".into(),
                },
                |_| {
                    held_tx.send(()).unwrap();
                    release_rx.recv_timeout(Duration::from_secs(15)).unwrap();
                    Ok(())
                },
            )
        });
        held_rx.recv_timeout(Duration::from_secs(10)).unwrap();
        let result =
            super::super::recover_project_materials(&recovering, root.path(), &project, &database);
        println!("startup recovery before release: {result:?}");
        release_tx.send(()).unwrap();
        worker.join().unwrap().unwrap();
        assert!(result.is_err());
    });
    let notice = notice_rx.recv_timeout(Duration::from_secs(1)).unwrap();
    assert_eq!(
        write_rx
            .recv_timeout(Duration::from_secs(1))
            .unwrap()
            .unwrap(),
        1
    );
    let requester = &notice["gitWriteWait"]["requester"];
    assert_eq!(
        requester["context"]["projectId"],
        serde_json::json!(project)
    );
    assert!(requester["context"]["changeId"].is_null());
    assert_eq!(requester["owner"]["commandId"], "test-request");
    assert_eq!(
        requester["context"]["operation"],
        "remove_workspace_with_basis"
    );
    assert!(
        sdable_core::session::DefinitionPlanRepository::open(&database, &project)
            .unwrap()
            .material_generation(owner)
            .unwrap()
            .is_some()
    );
    let mut repository =
        sdable_core::session::DefinitionPlanRepository::open(&database, &project).unwrap();
    let registered = repository.material_generation(owner).unwrap().unwrap();
    assert!(
        repository
            .register_material_generation(
                owner,
                &registered.generation,
                &registered.request_id,
                &registered.basis,
            )
            .is_err()
    );
    super::super::recover_project_materials(&host.session(), root.path(), &project, &database)
        .unwrap();
    assert!(
        sdable_core::session::DefinitionPlanRepository::open(&database, &project)
            .unwrap()
            .material_generation(owner)
            .unwrap()
            .is_none()
    );
    println!("recovery_wait={notice}");
}
