#![cfg(test)]
use super::*;

#[test]
fn material_cancellation_targets_one_owner_and_preserves_the_other() {
    let (root, commit) = repository();
    let (project_id, database_path) = support::test_project(root.path());
    let mut active = Vec::new();
    for owner in ["plan:cancel-a", "plan:keep-b"] {
        let (scope, fresh, store) = support::seeded(&test_git(), root.path(), owner, &commit);
        let execution = Arc::new(Execution {
            scope,
            store,
            command_failure: Mutex::new(None),
            closing: AtomicBool::new(false),
            cancelled: Arc::new(AtomicBool::new(false)),
            project_id: project_id.clone(),
            database_path: database_path.clone(),
        });
        let registration =
            super::super::cancellation::register(&execution, owner, &fresh.generation).unwrap();
        active.push((owner, fresh, execution, registration));
    }
    let (_, first, a, _) = &active[0];
    let (_, _, b, _) = &active[1];
    assert!(
        !super::super::cancellation::signal(&database_path, "plan:cancel-a", "stale-generation")
            .unwrap()
    );
    assert!(
        super::super::cancellation::signal(&database_path, "plan:cancel-a", &first.generation)
            .unwrap()
    );
    assert!(a.cancelled.load(Ordering::SeqCst));
    assert!(!b.cancelled.load(Ordering::SeqCst));
    let mut command = Command::new("sh");
    command.args(["-c", "sleep 5"]);
    let cancelled = material_output(a, &mut command, None, Duration::from_secs(2));
    assert!(cancelled.is_err() || !cancelled.unwrap().status.success());
    let mut other = Command::new("sh");
    other.args(["-c", "printf independent"]);
    let output = material_output(b, &mut other, None, Duration::from_secs(2)).unwrap();
    assert!(output.status.success());
    assert_eq!(output.stdout, b"independent");
}

#[test]
fn material_registration_publishes_after_its_persistent_owner_is_active() {
    let (root, commit) = repository();
    let (project, database) = support::test_project(root.path());
    let observed = AtomicBool::new(false);
    let publication = || {
        let repo =
            sdable_core::session::DefinitionPlanRepository::open(&database, &project).unwrap();
        let owner = repo
            .material_generation("session:publication")
            .unwrap()
            .unwrap();
        assert_eq!(
            owner.phase,
            sdable_core::session::DefinitionMaterialPhase::Active
        );
        observed.store(true, Ordering::SeqCst);
    };
    let context = MaterialContext {
        on_started: Some(&publication),
        project_id: &project,
        change_id: None,
        database_path: &database,
        owner: "session:publication",
        request_id: "request:publication",
    };
    super::super::with_material(
        &test_git(),
        root.path(),
        &context,
        &commit,
        "HEAD",
        |_, _, _| {
            assert!(observed.load(Ordering::SeqCst));
            Ok(())
        },
    )
    .unwrap();
    clean(root.path(), "session:publication");
}
