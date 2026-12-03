#![cfg(test)]
use super::*;
use sdable_core::{
    acceptance::{AcceptProgress, AcceptStepState},
    authority::{AttemptId, AuthorityStore, CommandId},
    change_runtime::{CapabilityDecision, ChangeRuntime},
};

#[test]
fn recovered_finalization_admits_only_completed_effects_with_healthy_runtime() {
    let project = ProjectId::from("p".to_string());
    let mut store = AuthorityStore::default();
    let change = store
        .create_change_with_description(
            &project,
            CommandId::from("create".to_string()),
            "Finalize".into(),
            "Recover final persistence".into(),
            vec![],
            vec![],
            vec![],
            Some("main".into()),
        )
        .unwrap();
    let attempt = AttemptId::from("a".to_string());
    let running = store
        .begin_running_with_basis(
            &project,
            &change.id,
            CommandId::from("run".to_string()),
            change.revision,
            attempt.clone(),
            change.workspace.id.clone().unwrap(),
            "main".into(),
            "basis".into(),
            "catalog".into(),
            vec![],
        )
        .unwrap();
    let (ready, presented) = crate::commands::review_ready_fixture::form_ready(
        &mut store,
        &project,
        &change.id,
        CommandId::from("ready".to_string()),
        running.revision,
        attempt,
        "candidate".into(),
    );
    let mut progress = AcceptProgress::new(
        project.clone(),
        ready.id.clone(),
        ready.revision,
        "accept".into(),
    );
    progress.presented_basis = Some(presented);
    for step in &mut progress.steps {
        step.state = AcceptStepState::Completed;
    }
    progress.failed = true;
    store.set_accept_progress(progress.clone()).unwrap();
    let runtime = |store: &AuthorityStore| {
        ChangeRuntime::build(
            ready.clone(),
            store,
            &Default::default(),
            &Default::default(),
            &Default::default(),
            &Default::default(),
            &Default::default(),
        )
    };
    let recovered = runtime(&store);
    assert_eq!(
        recovered.capabilities.recover_accept,
        CapabilityDecision::Allowed
    );
    assert_eq!(
        recovered.capabilities.complete_accept,
        CapabilityDecision::Allowed
    );
    assert!(require_finalization_admission(&recovered).is_ok());
    progress.steps[0].state = AcceptStepState::Failed;
    store.set_accept_progress(progress).unwrap();
    assert!(require_finalization_admission(&runtime(&store)).is_err());
}
