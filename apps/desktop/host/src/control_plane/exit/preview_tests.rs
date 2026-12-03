#![cfg(test)]
use super::*;
use sdable_core::{
    ProjectId,
    authority::{AttemptId, ChangeId},
    runtime::*,
};

fn binding(project: &str, attempt: &str, state: ServiceRuntimeState) -> AttemptServiceBinding {
    let service = ProjectServiceDefinition::new(
        ServiceId::parse("web").unwrap(),
        ProjectServiceConfiguration {
            format_version: 1,
            name: "web".into(),
            bundle: ServiceBundleReference {
                id: "web".into(),
                version: "2".into(),
                digest: "a".repeat(64),
            },
            configuration: serde_json::json!({}),
            depends_on_service_ids: vec![],
            presentation: None,
            timeout_seconds: 5,
        },
    );
    let basis = AttemptRuntimeBasis {
        project_id: ProjectId::from(project.to_string()),
        change_id: ChangeId::from(format!("change:{attempt}")),
        attempt_id: AttemptId::from(attempt.to_string()),
        runtime_revision: 1,
        selection_revision: 1,
        selected_service_ids: vec![service.id.clone()],
        effective_services: vec![service.clone()],
        node_runtime_basis: Some("node".into()),
        digest: "basis".into(),
        created_at_ms: 1,
    };
    let mut binding = AttemptServiceBinding::new(&basis, &service, "workspace".into());
    binding.state = state;
    binding
}

#[test]
fn preview_without_sessions_requires_consent_before_cleanup() {
    let root = tempfile::tempdir().unwrap();
    let mut store = RuntimeStore::default();
    store.put_binding(binding("project", "running", ServiceRuntimeState::Ready));
    let before = serde_json::to_value(&store).unwrap();
    let request = AppExitRequest {
        request_id: String::new(),
        revision: 0,
        steps: Vec::new(),
        agent_turn_count: 0,
        process_count: 0,
        preview_count: pending_preview_bindings(&store, root.path()).len(),
        project_count: 1,
        blockers: Vec::new(),
        phase: AppExitPhase::StoppingWork,
        close_stage: crate::control_plane::exit::AppCloseStage::Running,
        close_intent: crate::control_plane::exit::AppCloseIntent::Exit,
        failures: Vec::new(),
        notices: Vec::new(),
        diagnostics: Vec::new(),
        scope_identity: String::new(),
    };
    let coordinator = ExitCoordinator::default();
    assert_eq!(
        coordinator
            .update_review(
                &coordinator
                    .begin_exit_review()
                    .unwrap()
                    .0
                    .unwrap()
                    .request_id,
                request.clone()
            )
            .unwrap(),
        Some(ExitDecision::Pending)
    );
    assert!(coordinator.admit(|| Ok(())).is_err());
    assert!(!coordinator.cancel("stale"));
    let request_id = coordinator.request().unwrap().unwrap().request_id;
    assert!(coordinator.cancel(&request_id));
    assert_eq!(before, serde_json::to_value(&store).unwrap());
    assert_eq!(pending_preview_bindings(&store, root.path()).len(), 1);
    assert!(coordinator.admit(|| Ok(())).is_ok());
    assert_eq!(
        coordinator
            .update_review(
                &coordinator
                    .begin_exit_review()
                    .unwrap()
                    .0
                    .unwrap()
                    .request_id,
                request.clone()
            )
            .unwrap(),
        Some(ExitDecision::Pending)
    );
    assert!(
        coordinator
            .confirm_interrupt(&coordinator.request_id().unwrap().unwrap())
            .unwrap()
    );
    coordinator
        .fail_with_report(&["cleanup failed".into()], &[], &[])
        .unwrap();
    assert!(coordinator.admit(|| Ok(())).is_err());
    let retry_id = coordinator.request().unwrap().unwrap().request_id;
    coordinator.retry(&retry_id).unwrap();
    assert!(coordinator.allow_once(&retry_id));
    assert_eq!(coordinator.review_exit().unwrap().1, ExitDecision::Allow);
}

#[test]
fn preview_inventory_includes_removed_projects_and_retains_failures_until_settled() {
    let root = tempfile::tempdir().unwrap();
    let mut store = RuntimeStore::default();
    let active = binding("removed-project", "active", ServiceRuntimeState::Ready);
    let mut failed = binding("other-project", "failed", ServiceRuntimeState::Failed);
    failed.failure_kind = Some(ServiceFailureKind::CleanupFailed);
    let stopped = binding("other-project", "stopped", ServiceRuntimeState::Stopped);
    for item in [&active, &failed, &stopped] {
        store.put_binding(item.clone());
    }
    let pending = pending_preview_bindings(&store, root.path());
    assert_eq!(pending.len(), 2);
    assert!(
        pending
            .iter()
            .any(|item| item.project_id == active.project_id)
    );
    assert!(
        pending
            .iter()
            .any(|item| item.failure_kind == Some(ServiceFailureKind::CleanupFailed))
    );
    for mut item in pending {
        item.state = ServiceRuntimeState::Stopped;
        store.put_binding(item);
    }
    assert!(pending_preview_bindings(&store, root.path()).is_empty());
}

#[test]
fn stopped_projection_with_tilt_owner_still_blocks_exit() {
    use sha2::{Digest, Sha256};
    let root = tempfile::tempdir().unwrap();
    let mut store = RuntimeStore::default();
    let stopped = binding("removed-project", "owned", ServiceRuntimeState::Stopped);
    let scope = format!(
        "{:x}",
        Sha256::digest(format!(
            "{}::{}",
            stopped.project_id.as_str(),
            stopped.attempt_id.as_str()
        ))
    );
    let directory = root.path().join("tilt").join(scope);
    std::fs::create_dir_all(&directory).unwrap();
    std::fs::write(directory.join("owner.json"), b"unresolved owner").unwrap();
    store.put_binding(stopped);
    assert_eq!(pending_preview_bindings(&store, root.path()).len(), 1);
    std::fs::remove_file(directory.join("owner.json")).unwrap();
    assert!(pending_preview_bindings(&store, root.path()).is_empty());
}

#[cfg(debug_assertions)]
#[test]
fn unavailable_turn_diagnostics_preserve_conservative_count() {
    let (count, turns, error) = trace_turn_sample(Err("active turn lock poisoned".into()));
    assert_eq!(count, usize::MAX);
    assert!(turns.is_none());
    assert_eq!(error.as_deref(), Some("active turn lock poisoned"));
}
