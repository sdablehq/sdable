#![cfg(test)]
use super::*;
use sdable_core::session::DefinitionPlanRepository;

#[test]
fn startup_recovers_each_registered_owner_without_scanning_unknown_runtime() {
    let (root, commit) = repository();
    let (project, database) = support::test_project(root.path());
    let git = test_git();
    let source = root.path().canonicalize().unwrap();
    let basis = sdable_core::session::DefinitionMaterialBasis {
        source: source.clone(),
        common: git.git_common_directory(&source).unwrap(),
        commit,
    };
    let mut repo = DefinitionPlanRepository::open(&database, &project).unwrap();
    for (owner, generation, request) in [
        ("session:startup-a", "a".repeat(48), "request:a"),
        ("session:startup-b", "b".repeat(48), "request:b"),
    ] {
        repo.register_material_generation(owner, &generation, request, &basis)
            .unwrap();
    }
    drop(repo);
    let unknown = source.join(".sdable/runtime/definition/unregistered");
    fs::create_dir_all(&unknown).unwrap();
    fs::write(unknown.join("retain"), "unknown").unwrap();
    super::super::recover_project_materials(&git, &source, &project, &database).unwrap();
    let repo = DefinitionPlanRepository::open(&database, &project).unwrap();
    assert!(
        repo.material_generation("session:startup-a")
            .unwrap()
            .is_none()
    );
    assert!(
        repo.material_generation("session:startup-b")
            .unwrap()
            .is_none()
    );
    assert_eq!(fs::read(unknown.join("retain")).unwrap(), b"unknown");
}

#[test]
fn failed_publication_attempts_cleanup_and_retains_unverifiable_generation() {
    let (root, commit) = repository();
    let (project, database) = support::test_project(root.path());
    let context = MaterialContext {
        on_started: None,
        project_id: &project,
        change_id: None,
        database_path: &database,
        owner: "session:publication-failure",
        request_id: "request:publication-failure",
    };
    let runtime = root.path().join(".sdable/runtime");
    fs::create_dir_all(&runtime).unwrap();
    let obstruction = runtime.join("definition");
    fs::write(&obstruction, "retain").unwrap();
    let outcome = super::super::with_material_outcome(
        &test_git(),
        root.path(),
        &context,
        &commit,
        "HEAD",
        |_, _, _| -> Result<(), ErrorInput> { panic!("work must not run") },
    );
    assert!(outcome.operation.is_err());
    assert!(outcome.cleanup.is_err());
    let stored = DefinitionPlanRepository::open(&database, &project)
        .unwrap()
        .material_generation(context.owner)
        .unwrap()
        .unwrap();
    assert_eq!(stored.request_id, context.request_id);
    assert!(!stored.record_published);
    assert_eq!(fs::read(&obstruction).unwrap(), b"retain");
    fs::remove_file(obstruction).unwrap();
    super::super::recover_material(&test_git(), root.path(), &context).unwrap();
    assert!(
        DefinitionPlanRepository::open(&database, &project)
            .unwrap()
            .material_generation(context.owner)
            .unwrap()
            .is_none()
    );
}

#[test]
fn real_project_generation_runs_and_settles_without_runtime_residue() {
    let (root, commit) = repository();
    let (project, database) = support::test_project(root.path());
    let context = MaterialContext {
        on_started: None,
        project_id: &project,
        change_id: None,
        database_path: &database,
        owner: "session:runtime",
        request_id: "request:first",
    };
    let mut observed_root = None;
    let result = super::super::with_material(
        &test_git(),
        root.path(),
        &context,
        &commit,
        "HEAD",
        |_, workspace, executor| {
            let generation_root = workspace.parent().unwrap().to_path_buf();
            let stored = DefinitionPlanRepository::open(&database, &project)
                .unwrap()
                .material_generation(context.owner)
                .unwrap()
                .unwrap();
            assert_eq!(
                generation_root.file_name().unwrap(),
                stored.generation.as_str()
            );
            assert_eq!(stored.request_id, context.request_id);
            let output = test_output(
                executor,
                Command::new("/bin/sh")
                    .args(["-c", "printf runtime-ok"])
                    .current_dir(workspace),
                None,
            )?;
            assert_eq!(output.stdout, b"runtime-ok");
            observed_root = Some(generation_root);
            Ok("completed")
        },
    )
    .unwrap();
    assert_eq!(result, "completed");
    assert!(!observed_root.unwrap().exists());
    assert!(
        DefinitionPlanRepository::open(&database, &project)
            .unwrap()
            .material_generation(context.owner)
            .unwrap()
            .is_none()
    );
}

#[test]
fn cleanup_failure_preserves_original_generation_until_retry() {
    let (root, commit) = repository();
    let (project, database) = support::test_project(root.path());
    let context = MaterialContext {
        on_started: None,
        project_id: &project,
        change_id: None,
        database_path: &database,
        owner: "session:failure",
        request_id: "request:failure",
    };
    let mut root_path = None;
    let outcome = super::super::with_material_outcome(
        &test_git(),
        root.path(),
        &context,
        &commit,
        "HEAD",
        |_, workspace, _| {
            let generation_root = workspace.parent().unwrap().to_path_buf();
            fs::write(generation_root.join("io/unknown"), "retain").unwrap();
            root_path = Some(generation_root);
            Ok("business-result")
        },
    );
    assert_eq!(outcome.operation.unwrap(), "business-result");
    assert!(outcome.cleanup.is_err());
    let original = DefinitionPlanRepository::open(&database, &project)
        .unwrap()
        .material_generation(context.owner)
        .unwrap()
        .unwrap();
    assert!(root_path.as_ref().unwrap().join("io/unknown").exists());
    fs::remove_file(root_path.as_ref().unwrap().join("io/unknown")).unwrap();
    super::super::recover_material(&test_git(), root.path(), &context).unwrap();
    assert!(!root_path.unwrap().exists());
    assert!(
        DefinitionPlanRepository::open(&database, &project)
            .unwrap()
            .material_generation(context.owner)
            .unwrap()
            .is_none()
    );
    assert!(!original.generation.is_empty());
}

#[test]
fn retained_executor_cannot_reenter_and_prevents_early_cleanup() {
    let (root, commit) = repository();
    let (project, database) = support::test_project(root.path());
    let owner = "session:retained-executor";
    let context = MaterialContext {
        on_started: None,
        project_id: &project,
        change_id: None,
        database_path: &database,
        owner,
        request_id: "request:retained",
    };
    let mut retained = None;
    let mut workspace = None;
    let outcome = super::super::with_material_outcome(
        &test_git(),
        root.path(),
        &context,
        &commit,
        "HEAD",
        |git, path, _| {
            retained = Some(git.clone());
            workspace = Some(path.to_path_buf());
            Ok(())
        },
    );
    assert!(outcome.operation.is_ok());
    assert!(outcome.cleanup.is_err());
    assert!(workspace.as_ref().unwrap().is_dir());
    assert!(
        retained
            .as_ref()
            .unwrap()
            .resolve_ref(root.path(), "HEAD")
            .is_err()
    );
    drop(retained.take());
    super::super::recover_material(&test_git(), root.path(), &context).unwrap();
    assert!(!workspace.unwrap().exists());
}

#[test]
fn registered_unpublished_generation_recovers_without_replaying_work() {
    let (root, commit) = repository();
    let (project, database) = support::test_project(root.path());
    let owner = "session:unpublished";
    let generation = "e".repeat(48);
    let context = MaterialContext {
        on_started: None,
        project_id: &project,
        change_id: None,
        database_path: &database,
        owner,
        request_id: "request:original",
    };
    let source = root.path().canonicalize().unwrap();
    let basis = sdable_core::session::DefinitionMaterialBasis {
        source: source.clone(),
        common: test_git().git_common_directory(&source).unwrap(),
        commit,
    };
    DefinitionPlanRepository::open(&database, &project)
        .unwrap()
        .register_material_generation(owner, &generation, context.request_id, &basis)
        .unwrap();
    super::super::recover_material(&test_git(), root.path(), &context).unwrap();
    assert!(
        DefinitionPlanRepository::open(&database, &project)
            .unwrap()
            .material_generation(owner)
            .unwrap()
            .is_none()
    );
    assert!(
        !source
            .join(".sdable/runtime/definition")
            .join(generation)
            .exists()
    );
}

#[test]
fn unpublished_writer_remains_owned_until_its_actual_lock_is_released() {
    let (root, commit) = repository();
    let owner = "session:unpublished-writer";
    let scope = support::registered_scope(&test_git(), root.path(), owner, &commit);
    let writer = sdable_core::managed_storage::WriterLease::try_acquire(&scope.record).unwrap();
    let (project, database) = support::test_project(root.path());
    let context = MaterialContext {
        on_started: None,
        project_id: &project,
        change_id: None,
        database_path: &database,
        owner,
        request_id: "request:later",
    };
    assert!(super::super::recover_material(&test_git(), root.path(), &context).is_err());
    assert!(scope.record.with_file_name("owner.json.lock").exists());
    let original = DefinitionPlanRepository::open(&database, &project)
        .unwrap()
        .material_generation(owner)
        .unwrap()
        .unwrap();
    assert!(!original.record_published);
    drop(writer);
    super::super::recover_material(&test_git(), root.path(), &context).unwrap();
    assert!(
        DefinitionPlanRepository::open(&database, &project)
            .unwrap()
            .material_generation(owner)
            .unwrap()
            .is_none()
    );
    assert!(!scope.record.parent().unwrap().exists());
}

#[test]
fn published_file_with_uncommitted_database_publication_is_recovered() {
    let (root, commit) = repository();
    let (project, database) = support::test_project(root.path());
    let owner = "session:publication-interrupted";
    let git = test_git();
    let scope = support::registered_scope(&git, root.path(), owner, &commit);
    let fresh = scope.fresh(owner, &commit, "HEAD").unwrap();
    let context = MaterialContext {
        on_started: None,
        project_id: &project,
        change_id: None,
        database_path: &database,
        owner,
        request_id: "request:retry",
    };
    let mut repo = DefinitionPlanRepository::open(&database, &project).unwrap();
    let published: Result<(), ErrorInput> =
        repo.publish_material_generation(owner, &fresh.generation, |_| {
            let store = scope.open(fresh.clone())?;
            drop(store);
            Err(failure("injected publication transaction interruption"))
        });
    assert!(published.is_err());
    let stored = repo.material_generation(owner).unwrap().unwrap();
    assert_eq!(
        stored.phase,
        sdable_core::session::DefinitionMaterialPhase::Registered
    );
    assert!(!stored.record_published);
    assert!(scope.record.exists());
    drop(repo);
    super::super::recover_material(&git, root.path(), &context).unwrap();
    assert!(!scope.record.exists());
    assert!(
        DefinitionPlanRepository::open(&database, &project)
            .unwrap()
            .material_generation(owner)
            .unwrap()
            .is_none()
    );
}

#[test]
fn published_record_missing_without_cleanup_proof_is_retained() {
    let (root, commit) = repository();
    let owner = "session:missing-published";
    let (scope, fresh, store) = support::seeded(&test_git(), root.path(), owner, &commit);
    drop(store);
    fs::remove_file(&scope.record).unwrap();
    let (project, database) = support::test_project(root.path());
    let context = MaterialContext {
        on_started: None,
        project_id: &project,
        change_id: None,
        database_path: &database,
        owner,
        request_id: "request:retry",
    };
    assert!(super::super::recover_material(&test_git(), root.path(), &context).is_err());
    let stored = DefinitionPlanRepository::open(&database, &project)
        .unwrap()
        .material_generation(owner)
        .unwrap()
        .unwrap();
    assert_eq!(stored.generation, fresh.generation);
    assert!(stored.record_published);
    assert!(scope.record.with_file_name("owner.json.lock").exists());
}

#[test]
fn cleanup_proven_missing_files_finish_the_original_request() {
    let (root, commit) = repository();
    let owner = "session:cleanup-interrupted";
    let git = test_git();
    let (scope, record, store) = support::seeded(&git, root.path(), owner, &commit);
    use_lease::UseLease::acquire(&scope, false)
        .unwrap()
        .release()
        .unwrap();
    let (project, database) = support::test_project(root.path());
    let context = MaterialContext {
        on_started: None,
        project_id: &project,
        change_id: None,
        database_path: &database,
        owner,
        request_id: "request:retry",
    };
    let cleanup_request = format!("definition-material-cleanup:{}", record.generation);
    let mut repo = DefinitionPlanRepository::open(&database, &project).unwrap();
    repo.close_material_generation(owner, &record.generation, &cleanup_request)
        .unwrap();
    let proof: Result<_, ErrorInput> =
        repo.mark_material_cleanup_proven(owner, &record.generation, &cleanup_request, |_| {
            let basis = sdable_core::git_material::WorkspaceCleanupBasis {
                workspace_id: record.workspace_id.clone(),
                common_directory: record.common.clone(),
                commit: record.commit.clone(),
            };
            git.verify_workspace_removed_with_basis(&scope.source, &basis)
                .map_err(ErrorInput::source)?;
            use_lease::UseLease::acquire(&scope, true)
        });
    let proof = proof.unwrap();
    let generation_root = scope.record.parent().unwrap().to_path_buf();
    fs::remove_file(&scope.record).unwrap();
    fs::remove_file(scope.record.with_extension("use.lock")).unwrap();
    fs::remove_file(scope.record.with_file_name("owner.json.lock")).unwrap();
    fs::remove_dir(&generation_root).unwrap();
    proof.release().unwrap();
    drop(store);
    drop(repo);
    super::super::recover_material(&git, root.path(), &context).unwrap();
    assert!(
        DefinitionPlanRepository::open(&database, &project)
            .unwrap()
            .material_generation(owner)
            .unwrap()
            .is_none()
    );
    assert!(!generation_root.exists());
}
