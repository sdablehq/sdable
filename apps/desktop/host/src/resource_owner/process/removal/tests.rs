#![cfg(test)]
use super::*;

fn fixture(root: &Path) -> ResourceScope {
    let directory = root
        .join("attempts")
        .join(native_filesystem::run_component("attempt::service"));
    ResourceScope {
        record_path: directory.join("resource-owner.json"),
        run_directory: directory,
        workspace: root.join("workspace"),
        project_id: "project".into(),
        attempt_id: "attempt".into(),
        service_id: "service".into(),
        runtime_revision: 1,
        orchestration_directory: Some(root.join("tilt/generation")),
        run_generation: None,
    }
}
#[test]
#[cfg(unix)]
fn redirected_run_parent_cannot_publish_or_remove_an_owner() {
    let root = tempfile::tempdir().unwrap();
    let foreign = tempfile::tempdir().unwrap();
    let scope = fixture(root.path());
    std::os::unix::fs::symlink(foreign.path(), root.path().join("attempts")).unwrap();
    assert!(prepare(scope.clone()).is_err());
    assert!(cleanup_unpublished_scope(&scope).is_err());
    assert!(
        !foreign
            .path()
            .join(native_filesystem::run_component("attempt::service"))
            .exists()
    );
}

#[test]
fn missing_directory_is_absent_but_existing_unknown_owner_is_rejected() {
    let root = tempfile::tempdir().unwrap();
    let scope = fixture(root.path());
    assert!(settled_run_target(&scope).unwrap().is_none());
    fs::create_dir_all(&scope.run_directory).unwrap();
    fs::write(scope.run_directory.join("settled.json"), "{}").unwrap();
    assert!(settled_run_target(&scope).is_err());
    assert!(
        scopes_for_attempt(
            root.path(),
            &sdable_core::ProjectId::from("project".to_string()),
            &sdable_core::authority::AttemptId::from("attempt".to_string())
        )
        .is_err()
    );
}
#[test]
fn main_and_helper_must_settle_and_generation_must_match() {
    let root = tempfile::tempdir().unwrap();
    let scope = fixture(root.path());
    let ticket = prepare(scope.clone()).unwrap();
    assert!(settled_run_target(&scope).is_err());
    validate_active(&scope).unwrap();
    let mut stale = scope.clone();
    stale.orchestration_directory = Some(root.path().join("tilt/other"));
    assert!(validate_active(&stale).is_err());
    stop(&ticket, CloseMode::Explicit).unwrap();
    assert!(validate_active(&scope).is_err());
    let mut helper_scope = scope.clone();
    helper_scope.record_path = protocol::helper_path(
        &scope,
        &ProcessIdentity {
            supervisor_pid: 42,
            supervisor_started_at: "fixture".into(),
        },
    );
    let helper = ManagedJson::create_typed(
        &helper_scope.record_path,
        helper_scope.identity().unwrap(),
        ResourceRecord {
            scope: helper_scope.clone(),
            generation: ticket.generation.clone(),
            phase: ResourcePhase::Prepared,
            process: None,
        },
        valid,
    )
    .unwrap();
    assert!(settled_run_target(&scope).is_err());
    let before = helper.verified_snapshot().unwrap();
    helper
        .update(&before.revision, |record| {
            record.phase = ResourcePhase::Stopped;
            Ok(())
        })
        .unwrap();
    let target = settled_run_target(&scope).unwrap().unwrap();
    assert_eq!(target.scope(), &scope);
    let mut stale = scope.clone();
    stale.runtime_revision += 1;
    assert!(settled_run_target(&stale).is_err());
    let scopes = scopes_for_attempt(
        root.path(),
        &sdable_core::ProjectId::from("project".to_string()),
        &sdable_core::authority::AttemptId::from("attempt".to_string()),
    )
    .unwrap();
    assert_eq!(scopes, vec![scope]);
}

#[test]
fn unpublished_creation_tail_cleans_exact_staging_without_settlement() {
    let root = tempfile::tempdir().unwrap();
    let scope = fixture(root.path());
    fs::create_dir_all(&scope.run_directory).unwrap();
    fs::write(
        scope
            .run_directory
            .join(format!("resource-owner.json.{}.tmp", "a".repeat(48))),
        b"half written",
    )
    .unwrap();
    cleanup_unpublished_scope(&scope).unwrap();
    assert!(!scope.run_directory.exists());
    cleanup_unpublished_scope(&scope).unwrap();
    assert!(settled_run_target(&scope).unwrap().is_none());
}

#[test]
fn unpublished_tail_refuses_busy_published_and_unknown_material_before_deleting() {
    use sdable_core::managed_storage::WriterLease;
    let root = tempfile::tempdir().unwrap();
    let scope = fixture(root.path());
    let lease = WriterLease::try_acquire(&scope.record_path).unwrap();
    let staging = scope
        .run_directory
        .join(format!("resource-owner.json.{}.tmp", "b".repeat(48)));
    fs::write(&staging, b"partial").unwrap();
    assert!(cleanup_unpublished_scope(&scope).is_err());
    assert!(staging.exists());
    drop(lease);
    fs::write(
        scope.run_directory.join("service.json"),
        b"published material",
    )
    .unwrap();
    assert!(cleanup_unpublished_scope(&scope).is_err());
    assert!(staging.exists());
    fs::remove_file(scope.run_directory.join("service.json")).unwrap();
    fs::write(
        scope.run_directory.join("resource-owner.json.bad.tmp"),
        b"unknown",
    )
    .unwrap();
    assert!(cleanup_unpublished_scope(&scope).is_err());
    assert!(staging.exists());
    fs::remove_file(scope.run_directory.join("resource-owner.json.bad.tmp")).unwrap();
    let ticket = prepare(scope.clone()).unwrap();
    assert!(cleanup_unpublished_scope(&scope).is_err());
    assert!(staging.exists());
    stop(&ticket, CloseMode::Explicit).unwrap();
    assert!(cleanup_unpublished_scope(&scope).is_err());
    assert!(scope.record_path.exists());
}

#[test]
fn per_owner_enumeration_keeps_healthy_scope_after_an_independent_bad_owner() {
    let root = tempfile::tempdir().unwrap();
    let good = fixture(root.path());
    let ticket = prepare(good.clone()).unwrap();
    stop(&ticket, CloseMode::Explicit).unwrap();
    let bad = root
        .path()
        .join("attempts")
        .join(native_filesystem::run_component("attempt::bad"));
    fs::create_dir_all(&bad).unwrap();
    fs::write(bad.join("resource-owner.json"), b"{partial").unwrap();
    let project = sdable_core::ProjectId::from("project".to_string());
    let attempt = sdable_core::authority::AttemptId::from("attempt".to_string());
    let outcomes = scopes_for_attempt_outcomes(root.path(), &project, &attempt).unwrap();
    assert_eq!(outcomes.len(), 2);
    assert!(outcomes[0].is_err());
    assert_eq!(outcomes[1].as_ref().unwrap(), &good);
    assert!(scopes_for_attempt(root.path(), &project, &attempt).is_err());
    assert_eq!(
        fs::read(bad.join("resource-owner.json")).unwrap(),
        b"{partial"
    );
}

#[test]
fn unpublished_identity_without_generation_cleans_empty_and_exact_staging_only() {
    let root = tempfile::tempdir().unwrap();
    let mut scope = fixture(root.path());
    scope.orchestration_directory = None;
    scope.run_generation = None;
    cleanup_unpublished_scope(&scope).unwrap();
    fs::create_dir_all(&scope.run_directory).unwrap();
    cleanup_unpublished_scope(&scope).unwrap();
    assert!(!scope.run_directory.exists());
    fs::create_dir_all(&scope.run_directory).unwrap();
    fs::write(
        scope
            .run_directory
            .join(format!("resource-owner.json.{}.tmp", "a".repeat(48))),
        b"partial unpublished owner",
    )
    .unwrap();
    cleanup_unpublished_scope(&scope).unwrap();
    assert!(!scope.run_directory.exists());
    assert!(prepare(scope.clone()).is_err());
    assert!(!scope.record_path.exists());
}

#[test]
fn generationless_unpublished_cleanup_does_not_reinterpret_published_or_unknown_material() {
    let root = tempfile::tempdir().unwrap();
    let published = fixture(root.path());
    let mut unpublished = published.clone();
    unpublished.orchestration_directory = None;
    fs::create_dir_all(&unpublished.run_directory).unwrap();
    fs::write(
        unpublished.run_directory.join("service.json"),
        b"not uncommitted owner staging",
    )
    .unwrap();
    assert!(cleanup_unpublished_scope(&unpublished).is_err());
    assert_eq!(
        fs::read(unpublished.run_directory.join("service.json")).unwrap(),
        b"not uncommitted owner staging"
    );
    fs::remove_file(unpublished.run_directory.join("service.json")).unwrap();
    let ticket = prepare(published).unwrap();
    let original = fs::read(&unpublished.record_path).unwrap();
    assert!(cleanup_unpublished_scope(&unpublished).is_err());
    assert_eq!(fs::read(&unpublished.record_path).unwrap(), original);
    stop(&ticket, CloseMode::Explicit).unwrap();
    assert!(cleanup_unpublished_scope(&unpublished).is_err());
    assert!(unpublished.record_path.exists());
}

#[test]
fn pending_isolation_retains_the_stopped_ticket_and_blocks_removal() {
    let root = tempfile::tempdir().unwrap();
    let scope = fixture(root.path());
    let ticket = prepare(scope.clone()).unwrap();
    let marker = scope.run_directory.join("isolation-owner.json");
    fs::write(&marker, "even unreadable state must be retained").unwrap();
    assert!(stop(&ticket, CloseMode::Explicit).unwrap());
    let mut next = scope.clone();
    next.runtime_revision += 1;
    next.orchestration_directory = Some(root.path().join("tilt/other"));
    assert!(!observe_run_settled(&scope.run_directory).unwrap());
    assert!(!run_settled(&scope.run_directory).unwrap());
    assert!(settled_run_target(&scope).is_err());
    assert!(prepare(next.clone()).is_err());
    assert_eq!(observe(&ticket).unwrap().phase, ResourcePhase::Stopped);
    fs::remove_file(marker).unwrap();
    assert!(observe_run_settled(&scope.run_directory).unwrap());
    assert!(run_settled(&scope.run_directory).unwrap());
    assert!(settled_run_target(&scope).unwrap().is_some());
    assert!(prepare(next).is_ok());
}
