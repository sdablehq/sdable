#![cfg(test)]
use super::*;

fn scope(root: &Path, project: &str, attempt: &str) -> ResourceScope {
    let workspace = root.join("workspace");
    fs::create_dir_all(&workspace).unwrap();
    let run_directory = root
        .join("attempts")
        .join(native_filesystem::run_component(&format!(
            "{attempt}::service"
        )));
    ResourceScope {
        record_path: run_directory.join("resource-owner.json"),
        run_directory,
        workspace,
        project_id: project.into(),
        attempt_id: attempt.into(),
        service_id: "service".into(),
        runtime_revision: 1,
        orchestration_directory: None,
        run_generation: Some("first".into()),
    }
}

#[test]
fn helper_read_failure_preserves_main_and_independent_helper() {
    let root = tempfile::tempdir().unwrap();
    let scope = scope(root.path(), "project", "attempt");
    prepare(scope.clone()).unwrap();
    let process = ProcessIdentity {
        supervisor_pid: 999_991,
        supervisor_started_at: "birth".into(),
    };
    let mut helper = scope.clone();
    helper.record_path = protocol::helper_path(&scope, &process);
    fs::create_dir_all(helper.record_path.parent().unwrap()).unwrap();
    drop(
        ManagedJson::create_typed(
            &helper.record_path,
            helper.identity().unwrap(),
            ResourceRecord {
                generation: helper.generation(),
                scope: helper.clone(),
                phase: ResourcePhase::Spawned,
                process: Some(process.clone()),
            },
            valid,
        )
        .unwrap(),
    );
    fs::write(
        scope
            .run_directory
            .join("resource-owners/999992-00000000000000000000000000000000.json"),
        b"invalid",
    )
    .unwrap();
    let before = observations_for_attempt(
        root.path(),
        &ProjectId::from("project".to_owned()),
        &AttemptId::from("attempt".to_owned()),
    )
    .unwrap();
    assert_eq!(before.resources.len(), 2);
    assert!(
        before
            .resources
            .iter()
            .any(|owner| owner.process.as_ref() == Some(&process))
    );
    assert_eq!(before.failures.len(), 1);
    let failure = before.failures[0]
        .find_source::<sdable_core::error::ScopedError>()
        .unwrap();
    assert!(failure.error_id().is_some());
    assert_eq!(
        failure.code,
        sdable_core::error::ErrorScope::named("previewResourceManagementFailed")
            .descriptor()
            .code
    );
    assert!(
        protocol::helper_records(&scope.run_directory).is_err(),
        "cleanup still requires complete helper validation"
    );
    assert!(
        before.same_owners(
            &observations_for_attempt(
                root.path(),
                &ProjectId::from("project".to_owned()),
                &AttemptId::from("attempt".to_owned())
            )
            .unwrap()
        )
    );
}

#[test]
fn durable_scope_isolates_attempts_and_rejects_foreign_project() {
    let root = tempfile::tempdir().unwrap();
    prepare(scope(root.path(), "project", "a")).unwrap();
    prepare(scope(root.path(), "project", "b")).unwrap();
    let own = observations_for_attempt(
        root.path(),
        &ProjectId::from("project".to_owned()),
        &AttemptId::from("a".to_owned()),
    )
    .unwrap();
    assert_eq!(own.resources.len(), 1);
    assert_eq!(own.resources[0].scope.attempt_id, "a");
    let foreign = observations_for_attempt(
        root.path(),
        &ProjectId::from("other".to_owned()),
        &AttemptId::from("a".to_owned()),
    )
    .unwrap();
    assert!(foreign.resources.is_empty());
    assert_eq!(foreign.failures.len(), 1);
}
