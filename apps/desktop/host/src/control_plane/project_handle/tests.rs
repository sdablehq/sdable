#![cfg(test)]
use super::*;
#[test]
fn continuation_is_bound_to_activation_and_revoked_with_owner() {
    let project = ProjectId::from("continuation".to_owned());
    let lifecycle = ProjectLifecycle::active_for_test();
    let old = ProjectHandle::with_lifecycle(&project, 1, lifecycle.clone());
    let permit = old.lock().unwrap().continuation().unwrap();
    lifecycle.set("Quiescing");
    assert!(old.lock().is_err());
    assert_eq!(*old.lock_continuation(&permit).unwrap(), 1);
    assert!(
        old.lock_continuation(&permit)
            .unwrap()
            .continuation()
            .is_err()
    );
    lifecycle.set("Closing");
    assert_eq!(*old.lock_continuation(&permit).unwrap(), 1);
    let next = ProjectHandle::with_lifecycle(&project, 2, ProjectLifecycle::active_for_test());
    assert!(next.lock_continuation(&permit).is_err());
    lifecycle.set("Inactive");
    assert!(old.lock_continuation(&permit).is_err());
    lifecycle.set("Closing");
    permit.revoke();
    assert!(old.lock_continuation(&permit).is_err());
    old.close();
    assert!(old.lock_continuation(&permit).is_err());
}
#[test]
fn candidate_handles_share_activation_and_recovery_requires_exact_owner() {
    let project = ProjectId::from("candidate".to_owned());
    let lifecycle = ProjectLifecycle::preparing();
    let other = ProjectLifecycle::preparing();
    let authority = ProjectHandle::with_lifecycle(&project, 1, Arc::clone(&lifecycle));
    let runtime = ProjectHandle::with_lifecycle(&project, 2, Arc::clone(&lifecycle));
    let first = authority.lock().err().unwrap();
    assert!(
        first
            .find_source::<ProjectActivationUnavailable>()
            .is_some()
    );
    let first = ErrorScope::named("projectPreparation").capture(first);
    let second = ErrorScope::named("projectPreparation").capture(authority.lock().err().unwrap());
    assert_eq!(first.error_id(), second.error_id());
    assert!(runtime.lock_recovery(&lifecycle).is_err());
    lifecycle.set("Activating");
    assert!(authority.lock().is_err());
    assert!(runtime.lock_recovery(&other).is_err());
    assert_eq!(*runtime.lock_recovery(&lifecycle).unwrap(), 2);
    lifecycle.set("Active");
    assert_eq!(*authority.lock().unwrap(), 1);
    assert_eq!(*runtime.lock().unwrap(), 2);
    assert_eq!(*runtime.lock_recovery(&lifecycle).unwrap(), 2);
    assert!(runtime.lock_recovery(&other).is_err());
    lifecycle.set("Quiescing");
    assert_eq!(lifecycle.phase(), "Quiescing");
    assert!(authority.lock().is_err());
    assert!(authority.lock_recovery(&other).is_err());
    assert!(
        authority
            .lock_recovery(&lifecycle)
            .unwrap()
            .continuation()
            .is_err()
    );
    lifecycle.set("Closing");
    assert_eq!(lifecycle.phase(), "Closing");
    assert!(runtime.lock().is_err());
    assert_eq!(*runtime.lock_recovery(&lifecycle).unwrap(), 2);
    lifecycle.set("Inactive");
    assert!(authority.lock().is_err());
    assert!(authority.lock_recovery(&lifecycle).is_err());
    assert!(runtime.lock().is_err());
}
#[test]
fn another_project_runs_while_one_is_held_and_old_handles_close() {
    let first = ProjectHandle::new(&sdable_core::ProjectId::from("p".to_owned()), 0usize);
    let old = first.clone();
    let second = ProjectHandle::new(&sdable_core::ProjectId::from("p".to_owned()), 0usize);
    let held = first.lock().unwrap();
    let (sender, receiver) = std::sync::mpsc::channel();
    let worker = std::thread::spawn(move || {
        *second.lock().unwrap() = 1;
        sender.send(()).unwrap();
    });
    receiver
        .recv_timeout(std::time::Duration::from_secs(2))
        .unwrap();
    worker.join().unwrap();
    drop(held);
    first.close();
    assert!(old.lock().is_err());
    assert!(first.lock().is_err());
}
#[test]
fn panic_closes_only_its_project_instead_of_publishing_partial_memory() {
    let first = ProjectHandle::new(&sdable_core::ProjectId::from("p".to_owned()), 0usize);
    let second = ProjectHandle::new(&sdable_core::ProjectId::from("p".to_owned()), 0usize);
    assert!(
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut held = first.lock().unwrap();
            *held = 9;
            panic!("interrupted write");
        }))
        .is_err()
    );
    assert!(first.lock().is_err());
    assert_eq!(*second.lock().unwrap(), 0);
}

#[test]
fn closed_failure_keeps_identity_through_command_transport_and_reopen_is_independent() {
    use sdable_core::error::ErrorScope;
    let project = sdable_core::ProjectId::from("closed-project".to_owned());
    let handle = ProjectHandle::new(&project, 1usize);
    handle.close();
    let first = handle.lock().err().unwrap();
    assert!(first.find_source::<ClosedProjectStorage>().is_some());
    let command =
        crate::response::CommandError::capture(ErrorScope::named("list_agent_events"), first);
    let repeat = crate::response::CommandError::capture(
        ErrorScope::named("errorHandlingFailed"),
        handle.lock().err().unwrap().context("Next Session"),
    );
    assert_eq!(
        command.failure().code,
        ErrorScope::named("projectStorageClosed").descriptor().code
    );
    assert_eq!(command.failure().error_id(), repeat.failure().error_id());
    assert_eq!(command.failure().context["projectId"], "closed-project");
    assert_eq!(command.failure().context["retirementReason"], "closed");
    assert_eq!(
        serde_json::to_value(&command).unwrap()["data"]["errorId"],
        serde_json::to_value(&repeat).unwrap()["data"]["errorId"]
    );
    let reopened = ProjectHandle::new(&project, 2usize);
    assert_eq!(*reopened.lock().unwrap(), 2);
    reopened.close();
    let next = ErrorScope::named("errorHandlingFailed").capture(reopened.lock().err().unwrap());
    assert_ne!(command.failure().error_id(), next.error_id());
}

#[test]
fn unwind_retirement_preserves_one_occurrence_without_inventing_the_panic_cause() {
    use sdable_core::error::ErrorScope;
    let handle = ProjectHandle::new(&sdable_core::ProjectId::from("p".to_owned()), 1usize);
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _guard = handle.lock().unwrap();
        panic!("original panic remains owned by the unwind boundary");
    }));
    let first = ErrorScope::named("list_agent_events").capture(handle.lock().err().unwrap());
    handle.close();
    let next = ErrorScope::named("errorHandlingFailed").capture(handle.lock().err().unwrap());
    assert_eq!(first.error_id(), next.error_id());
    assert_eq!(next.context["retirementReason"], "panic");
}

#[test]
fn long_guard_records_project_and_role_through_existing_diagnostics() {
    const CHILD: &str = "SDABLE_GUARD_DIAGNOSTIC_CHILD";
    if std::env::var_os(CHILD).is_none() {
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "control_plane::project_handle::tests::long_guard_records_project_and_role_through_existing_diagnostics", "--nocapture"])
            .env(CHILD, "1").output().unwrap();
        assert!(
            output.status.success(),
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        return;
    }
    let root = tempfile::tempdir().unwrap();
    crate::runtime_log::host_diagnostics::install(root.path().to_owned(), "guard-test").unwrap();
    let project = ProjectId::from("guard-timing".to_owned());
    let handle = ProjectHandle::new(&project, "private contents");
    let mut guard = handle.lock().unwrap();
    guard.acquired_at = std::time::Instant::now() - std::time::Duration::from_secs(2);
    drop(guard);
    let data = crate::runtime_log::host_diagnostics::read(None);
    assert!(data.content.contains("projectStorageGuard"));
    assert!(data.content.contains("guard-timing"));
    assert!(data.content.contains("role"));
    assert!(!data.content.contains("private contents"));
    assert_eq!(*handle.lock().unwrap(), "private contents");
}
