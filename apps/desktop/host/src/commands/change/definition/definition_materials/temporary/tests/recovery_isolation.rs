#![cfg(test)]
use super::*;
use sdable_core::session::DefinitionPlanRepository;

#[test]
fn startup_owner_use_does_not_block_unrelated_material_recovery() {
    for cleanup_proven in [false, true] {
        occupied_generation_recovery(cleanup_proven);
    }
}

fn occupied_generation_recovery(cleanup_proven: bool) {
    let (root, commit) = repository();
    let (project, database) = support::test_project(root.path());
    let git = test_git();
    let (a_scope, a_record, a_store) =
        support::seeded(&git, root.path(), "plan:recovery-a", &commit);
    let use_lease = use_lease::UseLease::acquire(&a_scope, false).unwrap();
    drop(a_store);
    if cleanup_proven {
        let mut repo = DefinitionPlanRepository::open(&database, &project).unwrap();
        let cleanup_request = format!("definition-material-cleanup:{}", a_record.generation);
        repo.close_material_generation(&a_record.owner, &a_record.generation, &cleanup_request)
            .unwrap();
        let basis = sdable_core::git_material::WorkspaceCleanupBasis {
            workspace_id: a_record.workspace_id.clone(),
            common_directory: a_record.common.clone(),
            commit: a_record.commit.clone(),
        };
        repo.mark_material_cleanup_proven::<_, ErrorInput>(
            &a_record.owner,
            &a_record.generation,
            &cleanup_request,
            |_| {
                git.verify_workspace_removed_with_basis(&a_scope.source, &basis)
                    .map_err(ErrorInput::source)
            },
        )
        .unwrap();
    }
    let (_, _, b_store) = support::seeded(&git, root.path(), "plan:recovery-b", &commit);
    drop(b_store);

    let result = super::super::recover_project_materials(&git, root.path(), &project, &database);
    assert!(
        result.is_ok(),
        "known A occupancy must not fail Project recovery: {result:?}"
    );
    let retained = result.unwrap();
    assert_eq!(retained.len(), 1);
    let original = retained[0]
        .find_source::<sdable_core::error::ScopedError>()
        .unwrap();
    let projected = ErrorScope::named("projectPreparation").capture(retained[0].clone());
    assert_eq!(projected.error_id(), original.error_id());
    assert_eq!(projected.context["materialOwner"], "plan:recovery-a");
    assert_eq!(projected.context["materialRequest"], "test-request");
    assert_eq!(projected.context["materialGeneration"], a_record.generation);
    assert_eq!(projected.context["materialPhase"], "recoveryAcquire");
    println!(
        "retained_original_diagnostic={}",
        projected.diagnostic_data()
    );
    let repo = DefinitionPlanRepository::open(&database, &project).unwrap();
    let a_generation = repo
        .material_generation("plan:recovery-a")
        .unwrap()
        .unwrap();
    assert_eq!(a_generation.generation, a_record.generation);
    assert_eq!(a_generation.request_id, "test-request");
    assert_eq!(
        a_generation.phase,
        if cleanup_proven {
            sdable_core::session::DefinitionMaterialPhase::CleanupProven
        } else {
            sdable_core::session::DefinitionMaterialPhase::Closing
        }
    );
    assert!(
        repo.material_generation("plan:recovery-b")
            .unwrap()
            .is_none()
    );
    drop(repo);

    assert!(recover_material(&git, root.path(), "plan:recovery-a").is_err());
    with_material(
        &git,
        root.path(),
        "plan:recovery-b",
        &commit,
        "HEAD",
        |_, _, _| Ok(()),
    )
    .unwrap();
    assert!(
        with_material(
            &git,
            root.path(),
            "plan:recovery-a",
            &commit,
            "HEAD",
            |_, _, _| -> Result<(), ErrorInput> {
                panic!("unsettled A must not create duplicate work")
            }
        )
        .is_err()
    );
    assert_eq!(
        super::super::recover_project_materials(&git, root.path(), &project, &database)
            .unwrap()
            .len(),
        1
    );
    use_lease.release().unwrap();
    assert!(
        super::super::recover_project_materials(&git, root.path(), &project, &database)
            .unwrap()
            .is_empty()
    );
    assert!(
        DefinitionPlanRepository::open(&database, &project)
            .unwrap()
            .outstanding_material_generations()
            .unwrap()
            .is_empty()
    );
}

#[test]
fn verified_occupancy_does_not_hide_database_write_failure() {
    let (root, commit) = repository();
    let (project, database) = support::test_project(root.path());
    let git = test_git();
    let (scope, original, store) =
        support::seeded(&git, root.path(), "plan:database-failure", &commit);
    let use_lease = use_lease::UseLease::acquire(&scope, false).unwrap();
    drop(store);
    let db = rusqlite::Connection::open(&database).unwrap();
    db.execute_batch("CREATE TRIGGER refuse_close BEFORE UPDATE ON definition_material_generations BEGIN SELECT RAISE(ABORT,'injected database close failure'); END;").unwrap();
    let error = super::super::recover_project_materials(&git, root.path(), &project, &database)
        .unwrap_err();
    let diagnostic = ErrorScope::named("projectPreparation").capture(error);
    assert!(
        diagnostic
            .diagnostic_data()
            .to_string()
            .contains("injected database close failure")
    );
    assert_eq!(
        DefinitionPlanRepository::open(&database, &project)
            .unwrap()
            .material_generation(&original.owner)
            .unwrap()
            .unwrap()
            .generation,
        original.generation
    );
    db.execute_batch("DROP TRIGGER refuse_close;").unwrap();
    drop(db);
    use_lease.release().unwrap();
    assert!(
        super::super::recover_project_materials(&git, root.path(), &project, &database)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn occupied_material_with_mismatched_basis_is_a_project_failure() {
    let (root, commit) = repository();
    let (project, database) = support::test_project(root.path());
    let git = test_git();
    let (scope, _, store) = support::seeded(&git, root.path(), "plan:wrong-basis", &commit);
    let use_lease = use_lease::UseLease::acquire(&scope, false).unwrap();
    let snapshot = store.verified_snapshot().unwrap();
    store
        .update(&snapshot.revision, |record| {
            record.commit = "unverifiable-commit".to_owned();
            Ok(())
        })
        .unwrap();
    drop(store);
    let before = fs::read(&scope.record).unwrap();
    assert!(
        super::super::recover_project_materials(&git, root.path(), &project, &database).is_err()
    );
    assert_eq!(fs::read(&scope.record).unwrap(), before);
    use_lease.release().unwrap();
}

#[test]
fn startup_owner_isolation_keeps_unverifiable_records_and_database_failures_fatal() {
    let (root, commit) = repository();
    let (project, database) = support::test_project(root.path());
    let git = test_git();
    let (occupied, _, store) = support::seeded(&git, root.path(), "plan:a-occupied", &commit);
    let use_lease = use_lease::UseLease::acquire(&occupied, false).unwrap();
    drop(store);
    let (scope, _, store) = support::seeded(&git, root.path(), "plan:invalid", &commit);
    drop(store);
    fs::write(&scope.record, b"invalid runtime record").unwrap();
    let error = super::super::recover_project_materials(&git, root.path(), &project, &database)
        .unwrap_err();
    let diagnostic = ErrorScope::named("projectPreparation").capture(error);
    assert!(
        diagnostic.diagnostic_data()["handlingErrors"]
            .to_string()
            .contains("plan:a-occupied"),
        "later fatal failures must retain earlier occupancy diagnostics"
    );
    assert_eq!(fs::read(&scope.record).unwrap(), b"invalid runtime record");
    let wrong_project = sdable_core::ProjectId::from("other-project".to_owned());
    assert!(
        super::super::recover_project_materials(&git, root.path(), &wrong_project, &database)
            .is_err()
    );
    use_lease.release().unwrap();
}
