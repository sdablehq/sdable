#![cfg(test)]
use super::*;
use crate::commands::{
    agent_connection::validate_agent_session_warm_runtime,
    execution_and_acceptance::execution_preflight_allows_destination_drift,
};
use sdable_core::{
    action::ActionStore,
    authority::{AttemptId, AuthorityStore, ChangeId, CommandId, ExecutionState, Stage},
    candidate::CandidateStore,
    candidate_gate::CandidateGateStore,
    change_runtime::ChangeRuntime,
    evidence::EvidenceStore,
    session::{SessionStatus, SessionStore},
};

fn project(value: &str) -> ProjectId {
    ProjectId::from(value.to_string())
}

fn runtime(authority: &AuthorityStore, change: ChangeRecord) -> ChangeRuntime {
    ChangeRuntime::build(
        change,
        authority,
        &SessionStore::default(),
        &ActionStore::default(),
        &EvidenceStore::default(),
        &CandidateStore::default(),
        &CandidateGateStore::default(),
    )
}

fn active_change_with_attempt(
    project_id: &ProjectId,
    suffix: &str,
) -> (
    AuthorityStore,
    ChangeRecord,
    sdable_core::authority::AttemptRecord,
) {
    let mut authority = AuthorityStore::default();
    let draft = authority
        .create_change_with_description(
            project_id,
            CommandId::from(format!("create:{suffix}")),
            format!("Change {suffix}"),
            "Exercise the bound lifecycle".into(),
            vec![],
            vec![],
            vec![],
            Some("main".into()),
        )
        .expect("create Change");
    let attempt_id = AttemptId::from(format!("attempt:{suffix}"));
    let running = authority
        .begin_running_with_basis(
            project_id,
            &draft.id,
            CommandId::from(format!("run:{suffix}")),
            draft.revision,
            attempt_id.clone(),
            draft.workspace.id.clone().expect("workspace identity"),
            "main".into(),
            "base".into(),
            "catalog".into(),
            vec![],
        )
        .expect("run Change");
    let attempt = authority.attempt(&attempt_id).unwrap();
    assert_eq!(running.execution_state, ExecutionState::Active);
    (authority, running, attempt)
}

#[test]
fn change_stop_fence_is_scoped_and_tracks_only_change_starts() {
    let project = project("project:scoped-stop");
    let first = sdable_core::authority::ChangeId::from("change:first".to_string());
    let second = sdable_core::authority::ChangeId::from("change:second".to_string());
    let mut registry = ExecutionRegistry::default();
    registry.begin_scoped_start(&project, Some(&first)).unwrap();
    registry.begin_change_stop(&project, &first).unwrap();
    assert!(registry.has_change_starts(&project, &first));
    assert!(registry.begin_scoped_start(&project, Some(&first)).is_err());
    registry
        .begin_scoped_start(&project, Some(&second))
        .unwrap();
    registry.begin_start(&project).unwrap();
    assert!(registry.begin_stop(&project).is_err());
    registry.finish_scoped_start(&project, Some(&first));
    assert!(!registry.has_change_starts(&project, &first));
    assert!(registry.has_change_starts(&project, &second));
    assert!(registry.has_starts(&project));
    registry.finish_change_stop(&project, &first);
    registry.begin_scoped_start(&project, Some(&first)).unwrap();
    registry.begin_stop(&project).unwrap();
    assert!(registry.begin_change_stop(&project, &second).is_err());
}

#[test]
fn change_admission_conflict_retains_exact_project_and_change_identity() {
    let project = project("project:structured-conflict");
    let change = sdable_core::authority::ChangeId::from("change:structured-conflict".to_string());
    let mut registry = ExecutionRegistry::default();
    registry.begin_change_stop(&project, &change).unwrap();

    for rejected in [
        registry.begin_change_stop(&project, &change).unwrap_err(),
        registry
            .begin_scoped_start(&project, Some(&change))
            .unwrap_err(),
    ] {
        let scoped = rejected
            .find_source::<sdable_core::error::ScopedError>()
            .expect("Change admission conflict has stable error identity");
        assert_eq!(scoped.code.get(), 40502);
        assert_eq!(scoped.context["projectId"], project.as_str());
        assert_eq!(scoped.context["changeId"], change.as_str());
        assert_eq!(scoped.context["admissionScope"], "change");
    }
}

#[test]
fn cleaning_change_stays_scoped_after_stop_guard_release() {
    let project = project("project:cleaning-change");
    let cleaning = sdable_core::authority::ChangeId::from("change:cleaning".to_string());
    let other = sdable_core::authority::ChangeId::from("change:other".to_string());
    let mut registry = ExecutionRegistry::default();
    registry
        .cleaning_changes
        .insert((project.clone(), cleaning.clone()));

    let rejected = registry
        .begin_scoped_start(&project, Some(&cleaning))
        .unwrap_err();
    let scoped = rejected
        .find_source::<sdable_core::error::ScopedError>()
        .expect("cleaning conflict retains stable error identity");
    assert_eq!(scoped.context["projectId"], project.as_str());
    assert_eq!(scoped.context["changeId"], cleaning.as_str());
    assert_eq!(scoped.context["admissionScope"], "change");
    registry.begin_scoped_start(&project, Some(&other)).unwrap();
}

#[test]
fn revision_fence_rejects_cleanup_until_projection_finishes() {
    let project_id = project("project:revision-cleanup");
    let change = sdable_core::authority::ChangeId::from("change:revision".to_string());
    let mut registry = ExecutionRegistry::default();
    registry
        .revising_changes
        .insert((project_id.clone(), change.clone()));
    assert!(registry.begin_stop(&project_id).is_err());
    assert!(registry.begin_change_stop(&project_id, &change).is_err());
    assert!(!registry.stopping_projects.contains(&project_id));
    assert!(!registry.is_change_stopping(&project_id, &change));
    registry.revising_changes.clear();
    registry.begin_stop(&project_id).unwrap();
}

#[test]
fn stop_fence_rejects_new_execution_starts_until_released() {
    let project_id = project("project:stop-fence");
    let unrelated_change =
        sdable_core::authority::ChangeId::from("change:unrelated-start".to_string());
    let mut registry = ExecutionRegistry::default();
    registry
        .begin_start(&project_id)
        .expect("admit first start");
    registry
        .begin_stop(&project_id)
        .expect("install stop fence");

    assert!(registry.has_starts(&project_id));
    assert_eq!(
        registry
            .begin_start(&project_id)
            .unwrap_err()
            .as_error()
            .to_string(),
        "project execution is stopping"
    );
    assert!(
        registry
            .begin_scoped_start(&project_id, Some(&unrelated_change))
            .is_err()
    );

    registry.finish_start(&project_id);
    assert!(!registry.has_starts(&project_id));
    registry.finish_stop(&project_id);
    registry.begin_start(&project_id).expect("admit after stop");
    registry
        .begin_scoped_start(&project_id, Some(&unrelated_change))
        .expect("admit unrelated Change after Project stop");
}

#[test]
fn running_preflight_allows_destination_drift_only_for_a_bound_attempt() {
    let project_id = project("project:resume-destination-drift");
    let (mut authority, running, _) =
        active_change_with_attempt(&project_id, "resume-destination-drift");
    // Initial approval checks the destination. Subsequent execution uses the bound
    // worktree, including while the attempt is active and after Stop.
    let mut draft = running.clone();
    draft.stage = sdable_core::authority::Stage::Draft;
    assert!(!execution_preflight_allows_destination_drift(&runtime(
        &authority, draft,
    )));
    assert!(execution_preflight_allows_destination_drift(&runtime(
        &authority,
        running.clone(),
    )));

    let stopped = authority
        .stop_change(
            &project_id,
            &running.id,
            CommandId::from("stop:resume-destination-drift".to_string()),
            running.revision,
        )
        .expect("stop Change");
    assert!(execution_preflight_allows_destination_drift(&runtime(
        &authority,
        stopped.clone(),
    )));

    let mut missing_attempt = stopped;
    missing_attempt.attempt_id = None;
    assert!(!execution_preflight_allows_destination_drift(&runtime(
        &authority,
        missing_attempt,
    )));
}

#[test]
fn await_run_change_session_can_warm_without_resuming_change() {
    let project_id = project("project:warm-authority");
    let (mut authority, running, _) = active_change_with_attempt(&project_id, "warm-authority");
    let mut sessions = SessionStore::default();
    let session = sessions
        .open_change_session(
            &project_id,
            running.id.clone(),
            Vec::new(),
            Stage::Running,
            running.attempt_id.clone(),
            "claude".to_string(),
            "open:warm-authority".to_string(),
        )
        .expect("open Session");
    let before = serde_json::to_vec(&sessions).expect("serialize SessionStore");

    validate_agent_session_warm_runtime(&runtime(&authority, running.clone()), &session)
        .expect("active Change Session can warm");
    let stopped = authority
        .stop_change(
            &project_id,
            &running.id,
            CommandId::from("stop:warm-authority".to_string()),
            running.revision,
        )
        .expect("stop Change");
    assert_eq!(stopped.execution_state, ExecutionState::Idle);
    validate_agent_session_warm_runtime(&runtime(&authority, stopped), &session)
        .expect("stopped Change does not block conversation preparation");
    assert_eq!(
        serde_json::to_vec(&sessions).expect("serialize unchanged SessionStore"),
        before
    );
}

#[test]
fn ready_stage_keeps_existing_session_queue_and_turn_admission() {
    use sdable_core::session::{AgentTurnStatus, QueuePauseReason, QueuedMessageInput, TurnId};

    let project_id = project("project:ready-discussion");
    let (mut authority, running, attempt) =
        active_change_with_attempt(&project_id, "ready-discussion");
    let mut sessions = SessionStore::default();
    let session = sessions
        .open_change_session(
            &project_id,
            running.id.clone(),
            Vec::new(),
            Stage::Running,
            running.attempt_id.clone(),
            "codex".to_string(),
            "open:ready-discussion".to_string(),
        )
        .expect("open Running discussion");
    let first = TurnId::from("turn:before-ready".to_string());
    sessions
        .begin_turn(
            first.clone(),
            &session.id,
            "model".to_string(),
            None,
            None,
            None,
            "before-ready".to_string(),
            "assistant:before-ready".to_string(),
            1,
        )
        .expect("first Turn");
    sessions
        .finish_turn(&first, AgentTurnStatus::Completed, None, None, 2)
        .expect("finish first Turn");

    let (ready, _) = crate::commands::review_ready_fixture::form_ready(
        &mut authority,
        &project_id,
        &running.id,
        CommandId::from("ready:discussion".to_string()),
        running.revision,
        attempt.id,
        "candidate:discussion".to_string(),
    );
    assert_eq!(ready.stage, Stage::Ready);
    validate_agent_session_warm_runtime(&runtime(&authority, ready), &session)
        .expect("stage change alone leaves this discussion warmable");
    assert_eq!(
        sessions.session(&session.id).unwrap().created_stage,
        Some(Stage::Running)
    );

    let queued = TurnId::from("turn:after-ready".to_string());
    sessions
        .enqueue_message(
            &session.id,
            queued.clone(),
            QueuedMessageInput {
                image_offsets: Vec::new(),
                intent_snapshot: None,
                model: "model".to_string(),
                reasoning_effort: None,
                service_tier: None,
                content: "explain the result".to_string(),
                images: Vec::new(),
                output_locale: "zh-CN".to_string(),
                permission_mode: "requestApproval".to_string(),
            },
        )
        .expect("queue ordinary message on old Session");
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("ready-discussion.sqlite3");
    SessionStore::create_project_database(&path, &project_id, &sessions)
        .expect("persist Project Session queue");
    let mut restored = SessionStore::load_project(&path, &project_id).expect("reload Session");
    assert_eq!(
        restored.session(&session.id).unwrap().created_stage,
        Some(Stage::Running)
    );
    let recovered_queue = restored
        .message_queue(&session.id)
        .expect("queue after restart");
    assert!(recovered_queue.paused);
    assert_eq!(
        recovered_queue.pause_reason,
        Some(QueuePauseReason::Recovered)
    );
    assert!(
        restored
            .claim_queued_message(&session.id)
            .unwrap()
            .is_none()
    );
    restored
        .resume_message_queue(&session.id)
        .expect("Human explicitly resumes the recovered queue");
    assert_eq!(
        restored
            .claim_queued_message(&session.id)
            .expect("claim after resume")
            .expect("queued message")
            .turn_id,
        queued
    );
    let next = restored
        .begin_turn(
            queued.clone(),
            &session.id,
            "model".to_string(),
            None,
            None,
            None,
            "after-ready".to_string(),
            "assistant:after-ready".to_string(),
            3,
        )
        .expect("admit another Turn in same Session");
    assert_eq!(next.session_id, session.id);
    restored
        .finish_turn(&queued, AgentTurnStatus::Completed, None, None, 4)
        .expect("settle next Turn");

    let revision = restored.session(&session.id).unwrap().revision;
    restored
        .archive_session(&session.id, "archive:discussion".to_string(), revision)
        .expect("archive discussion");
    assert!(
        restored
            .enqueue_message(
                &session.id,
                TurnId::from("turn:after-archive".to_string()),
                QueuedMessageInput {
                    image_offsets: Vec::new(),
                    intent_snapshot: None,
                    model: "model".to_string(),
                    reasoning_effort: None,
                    service_tier: None,
                    content: "another message".to_string(),
                    images: Vec::new(),
                    output_locale: "zh-CN".to_string(),
                    permission_mode: "requestApproval".to_string(),
                },
            )
            .is_err()
    );
    assert!(
        restored
            .begin_turn(
                TurnId::from("turn:after-archive".to_string()),
                &session.id,
                "model".to_string(),
                None,
                None,
                None,
                "after-archive".to_string(),
                "assistant:after-archive".to_string(),
                5,
            )
            .is_err()
    );
}

#[test]
fn done_stage_does_not_mask_a_bound_provider_workspace_mismatch() {
    use crate::commands::agent_provider_route::provider_route;
    use sdable_core::authority::WorkspaceState;

    let project_id = project("project:done-discussion");
    let (mut authority, running, attempt) =
        active_change_with_attempt(&project_id, "done-discussion");
    let mut sessions = SessionStore::default();
    let session = sessions
        .open_change_session(
            &project_id,
            running.id.clone(),
            Vec::new(),
            Stage::Running,
            running.attempt_id.clone(),
            "codex".to_string(),
            "open:done-discussion".to_string(),
        )
        .expect("open bound discussion");
    sessions
        .record_provider_session(
            &session.id,
            "provider:done-discussion".to_string(),
            "/project/managed-worktree".to_string(),
        )
        .expect("bind the original Provider Workspace");
    let (ready, presented) = crate::commands::review_ready_fixture::form_ready(
        &mut authority,
        &project_id,
        &running.id,
        CommandId::from("ready:done-discussion".to_string()),
        running.revision,
        attempt.id,
        "candidate:done-discussion".to_string(),
    );
    let mut progress = sdable_core::acceptance::AcceptProgress::new(
        project_id.clone(),
        running.id.clone(),
        ready.revision,
        "accept:done-discussion".into(),
    );
    progress.presented_basis = Some(presented);
    for step in &mut progress.steps {
        step.state = sdable_core::acceptance::AcceptStepState::Completed;
    }
    authority.set_accept_progress(progress).unwrap();
    let lease = authority.acquire_writer_lease(&project_id, "host").unwrap();
    authority
        .prepare_accept_finalization(&project_id, &running.id, &lease)
        .unwrap();
    authority
        .complete_accept_finalization(&project_id, &running.id, &lease)
        .unwrap();
    let done = authority
        .changes()
        .find(|change| change.id == running.id)
        .unwrap()
        .clone();
    assert_eq!(done.workspace.state, WorkspaceState::Removed);
    let done_runtime = runtime(&authority, done);
    validate_agent_session_warm_runtime(&done_runtime, &session)
        .expect("Stage alone cannot reject this Session");
    let mut wrong_owner = session.clone();
    wrong_owner.project_id = project("project:another-owner");
    assert!(validate_agent_session_warm_runtime(&done_runtime, &wrong_owner).is_err());

    let error = provider_route(&sessions, &session.id)
        .expect("bound route")
        .dispatch_session_id(std::path::Path::new("/project/source"))
        .expect_err("removed Workspace cannot reuse the old Provider Session");
    assert_eq!(
        error.as_error().to_string(),
        "Provider Session Workspace no longer matches this Session"
    );
}

#[test]
fn project_turn_cancellation_handles_stream_alias_without_archiving_or_rebinding_sessions() {
    let project_id = project("project:stop-sessions");
    let other_project_id = project("project:other");
    let change_id = ChangeId::from("change:stop-sessions".to_string());
    let mut sessions = SessionStore::default();
    let session = sessions
        .open_change_session(
            &project_id,
            change_id.clone(),
            Vec::new(),
            Stage::Running,
            None,
            "codex".to_string(),
            "open-stop-session".to_string(),
        )
        .expect("open session");
    sessions
        .record_connection(
            &session.id,
            "connect-stop-session".to_string(),
            session.revision,
            SessionStatus::Connected,
            None,
        )
        .expect("connect session");
    let previous = super::super::definition_recovery::test_support::human_turn(
        &mut sessions,
        &session.id,
        "previous-input",
        sdable_core::session::SessionAnchorKind::UserMessage,
    );
    sessions
        .finish_turn(
            &previous.id,
            sdable_core::session::AgentTurnStatus::Completed,
            None,
            None,
            20,
        )
        .unwrap();
    let before = serde_json::to_vec(&sessions).expect("serialize sessions before stop");

    let (cancel, cancelled) = mpsc::channel();
    let (other_cancel, other_cancelled) = mpsc::channel();
    let mut other_store = SessionStore::default();
    let other_session = other_store
        .open_global_session(
            &other_project_id,
            sdable_core::session::SessionSpace::Changes,
            "codex".to_string(),
            "open-other-stop-session".to_string(),
        )
        .expect("open other session");
    let controller_root = tempfile::tempdir().unwrap();
    let store_path = controller_root.path().join("sessions.sqlite3");
    SessionStore::create_project_database(&store_path, &project_id, &sessions).unwrap();
    let other_path = controller_root.path().join("other-sessions.sqlite3");
    SessionStore::create_project_database(&other_path, &other_project_id, &other_store).unwrap();
    let controller = Arc::new(agent_runtime::SessionController::new());
    controller.register(&project_id, store_path).unwrap();
    controller.register(&other_project_id, other_path).unwrap();
    let _guard = controller
        .register_turn(
            "temporary-stream-alias".to_string(),
            project_id.clone(),
            session.id.clone(),
            "gpt-session".to_string(),
            None,
            None,
            None,
            sdable_core::session::TurnId::from("turn:one".to_string()),
            "fingerprint-one".to_string(),
            "assistant-one".to_string(),
            cancel,
        )
        .expect("register project turn");
    let _other_guard = controller
        .register_turn(
            "other-project-stream".to_string(),
            other_project_id,
            other_session.id,
            "gpt-other".to_string(),
            None,
            None,
            None,
            sdable_core::session::TurnId::from("turn:other".to_string()),
            "fingerprint-other".to_string(),
            "assistant-other".to_string(),
            other_cancel,
        )
        .expect("register other turn");

    assert!(controller.has_active_turn(session.id.as_str()));
    assert_eq!(
        controller
            .signal_project_turns(&project_id)
            .expect("signal project turns"),
        vec![session.id.as_str().to_string()]
    );
    assert_eq!(cancelled.try_recv(), Ok(()));
    assert!(matches!(
        other_cancelled.try_recv(),
        Err(mpsc::TryRecvError::Empty)
    ));
    assert_eq!(
        serde_json::to_vec(&sessions).expect("serialize sessions after stop"),
        before
    );
    let preserved = sessions.session(&session.id).expect("session preserved");
    assert_eq!(preserved.status, SessionStatus::Connected);
    assert_eq!(preserved.change_id(), Some(&change_id));
    assert_eq!(sessions.anchors_for_session(&session.id).len(), 1);
}
