#![cfg(test)]
use super::*;
use sdable_core::{
    authority::{ChangeId, CommandId, CreateChangeInput, Stage},
    authority_storage::AuthorityRepository,
    orchestration::{Delegation, Group, OperationState, POLICY},
    session::{InteractionKind, InteractionResult, QueueMessageState, SessionId},
};

struct Fixture {
    _directory: tempfile::TempDir,
    path: std::path::PathBuf,
    project: ProjectId,
    change: ChangeId,
    source: SessionId,
    repo: AuthorityRepository,
    sessions: agent_runtime::SessionController,
}

impl Fixture {
    fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("project.sqlite");
        let project = ProjectId::from("interaction-publication".to_owned());
        let mut repo = AuthorityRepository::create_project(&path, &project).unwrap();
        repo.orchestration()
            .configure_orchestration(&project, 0, 1, 1)
            .unwrap();
        repo.orchestration()
            .play_orchestration(
                &project,
                1,
                Delegation {
                    id: "play".into(),
                    policy: POLICY.into(),
                    granted_at_ms: 1,
                },
            )
            .unwrap();
        let change = repo
            .create_change(
                &project,
                CommandId::from("create".to_owned()),
                CreateChangeInput {
                    title: "original".into(),
                    description: "saved".into(),
                    ..Default::default()
                },
            )
            .unwrap();
        let change = crate::commands::definition_recovery::test_support::qualify(
            &mut repo, &project, &change,
        );
        repo.set_change_prepared(&project, &change.id, 0, true, "mark")
            .unwrap();
        repo.orchestration()
            .admit_next_prepared(&project, "start", |_| Ok(json!({})))
            .unwrap()
            .unwrap();
        repo.orchestration()
            .settle_orchestration_operation(&project, "start", OperationState::Succeeded, None)
            .unwrap();
        repo.orchestration()
            .update_orchestration_subscription(&project, "start", Some("human".into()), None, false)
            .unwrap();
        let later = repo
            .create_change(
                &project,
                CommandId::from("later".to_owned()),
                CreateChangeInput {
                    title: "later".into(),
                    description: "saved".into(),
                    ..Default::default()
                },
            )
            .unwrap();
        let later = crate::commands::definition_recovery::test_support::qualify(
            &mut repo, &project, &later,
        );
        repo.set_change_prepared(&project, &later.id, 0, true, "later-mark")
            .unwrap();
        repo.orchestration()
            .admit_next_prepared(&project, "later-start", |_| Ok(json!({})))
            .unwrap()
            .unwrap();
        repo.orchestration()
            .settle_orchestration_operation(
                &project,
                "later-start",
                OperationState::Succeeded,
                None,
            )
            .unwrap();
        let mut store = SessionStore::default();
        let source = store
            .open_change_session(
                &project,
                change.id.clone(),
                vec![],
                Stage::Draft,
                None,
                "codex".into(),
                "source".into(),
            )
            .unwrap()
            .id;
        store
            .submit_interaction(
                "question",
                &source,
                None,
                InteractionKind::Questions,
                json!({}),
                true,
            )
            .unwrap();
        store
            .process_interaction(
                "question",
                0,
                InteractionResult::Answered {
                    response: json!({"answer":"retained answer"}),
                },
            )
            .unwrap();
        store
            .persist_project_delta(&path, &project, &SessionStore::default())
            .unwrap();
        let sessions = agent_runtime::SessionController::new();
        sessions.register(&project, path.clone()).unwrap();
        Self {
            _directory: directory,
            path,
            project,
            change: change.id,
            source,
            repo,
            sessions,
        }
    }

    fn publish(
        &self,
        input: Option<QueuedMessageInput>,
        fail: bool,
    ) -> Result<InteractionContinuation, ErrorInput> {
        let mut sessions = self.sessions.lock(&self.project)?;
        let previous = sessions.clone();
        publish(&previous, "question", input, |next| {
            if fail {
                let db = rusqlite::Connection::open(&self.path)?;
                db.execute_batch("BEGIN IMMEDIATE")?;
                let result = sessions.persist(next);
                db.execute_batch("ROLLBACK")?;
                result
            } else {
                sessions.persist(next)
            }
        })
    }

    fn release(&self, turn: &TurnId) {
        let mut store = self.sessions.lock(&self.project).unwrap();
        let mut next = store.clone();
        let claimed = next.claim_queued_message(&self.source).unwrap().unwrap();
        assert_eq!(&claimed.turn_id, turn);
        next.release_queued_message(&self.source, turn, "known unadmitted failure".into());
        store.persist(next).unwrap();
    }
}

fn input() -> QueuedMessageInput {
    QueuedMessageInput {
        image_offsets: Vec::new(),
        intent_snapshot: None,
        model: "model".into(),
        reasoning_effort: None,
        service_tier: None,
        content: "retained answer".into(),
        images: vec![],
        output_locale: "zh-CN".into(),
        permission_mode: "requestApproval".into(),
    }
}

#[test]
fn continuation_uses_source_queue_when_managed_full_paused_or_handed_over() {
    for mode in ["full", "paused", "handed-over"] {
        let mut f = Fixture::new();
        if mode == "paused" {
            f.repo
                .orchestration()
                .pause_orchestration(&f.project, "human")
                .unwrap();
        } else if mode == "handed-over" {
            f.repo
                .orchestration()
                .handover_orchestration(&f.project, &f.change)
                .unwrap();
        }
        let before = f
            .repo
            .orchestration_read()
            .orchestration_snapshot(&f.project)
            .unwrap();
        if mode != "handed-over" {
            let task = before
                .subscriptions
                .iter()
                .find(|t| t.change_id == f.change)
                .unwrap();
            assert_eq!(task.group, Group::Blocked);
            assert_eq!(task.waiting_reason.as_deref(), Some("human"));
            assert_eq!(before.work_count(), 1);
        }
        let original = f.publish(Some(input()), false).unwrap();
        let duplicate = f.publish(None, false).unwrap();
        assert_eq!(duplicate, original);
        let stored = SessionStore::read_project_snapshot(&f.path, &f.project).unwrap();
        let queue = stored.message_queue(&f.source).unwrap();
        assert_eq!(queue.messages.len(), 1);
        assert_eq!(queue.messages[0].state, QueueMessageState::Pending);
        assert_eq!(queue.messages[0].turn_id, original.turn_id.clone().unwrap());
        assert_eq!(
            stored.queued_message_source(&f.source, original.turn_id.as_ref().unwrap()),
            sdable_core::session::SessionMessageSource::Sdable
        );
        assert_eq!(
            stored.interaction("question").unwrap().result,
            Some(InteractionResult::Answered {
                response: json!({"answer":"retained answer"}),
            })
        );
        let after = f
            .repo
            .orchestration_read()
            .orchestration_snapshot(&f.project)
            .unwrap();
        assert_eq!(
            serde_json::to_value(after).unwrap(),
            serde_json::to_value(before).unwrap()
        );
    }
}

#[test]
fn publication_failure_and_dispatch_retry_preserve_answer_and_identity() {
    let f = Fixture::new();
    let failure = f.publish(Some(input()), true).unwrap_err();
    assert!(
        failure
            .find_source::<sdable_core::session::SessionError>()
            .unwrap()
            .is_project_begin_busy()
    );
    let unchanged = SessionStore::read_project_snapshot(&f.path, &f.project).unwrap();
    assert!(
        unchanged
            .message_queue(&f.source)
            .unwrap()
            .messages
            .is_empty()
    );
    assert!(
        unchanged
            .interaction("question")
            .unwrap()
            .continuation
            .is_none()
    );
    let answer = unchanged.interaction("question").unwrap().result;
    let original = f.publish(Some(input()), false).unwrap();
    f.release(original.turn_id.as_ref().unwrap());
    assert!(f.publish(None, true).is_err());
    let unchanged = SessionStore::read_project_snapshot(&f.path, &f.project).unwrap();
    assert_eq!(
        unchanged.message_queue(&f.source).unwrap().messages[0].state,
        QueueMessageState::Suspended
    );
    let retried = f.publish(None, false).unwrap();
    assert_eq!(retried, original);
    let stored = SessionStore::read_project_snapshot(&f.path, &f.project).unwrap();
    assert_eq!(stored.interaction("question").unwrap().result, answer);
    let queue = stored.message_queue(&f.source).unwrap();
    assert_eq!(queue.messages.len(), 1);
    assert_eq!(queue.messages[0].input, input());
    assert_eq!(queue.messages[0].state, QueueMessageState::Pending);
}

#[test]
fn archived_source_retains_answer_and_cannot_enqueue_a_replacement() {
    let f = Fixture::new();
    {
        let mut store = f.sessions.lock(&f.project).unwrap();
        let mut next = store.clone();
        let revision = next.session(&f.source).unwrap().revision;
        next.archive_session(&f.source, "archive".into(), revision)
            .unwrap();
        store.persist(next).unwrap();
    }
    assert!(f.publish(Some(input()), false).is_err());
    let stored = SessionStore::read_project_snapshot(&f.path, &f.project).unwrap();
    assert!(stored.message_queue(&f.source).unwrap().messages.is_empty());
    assert!(stored.interaction("question").unwrap().result.is_some());
    assert!(
        stored
            .interaction("question")
            .unwrap()
            .continuation
            .is_none()
    );
    assert_eq!(stored.sessions_for_project(&f.project).len(), 1);
}

#[test]
fn unknown_dispatch_stays_unreplayed_on_explicit_continue() {
    let f = Fixture::new();
    let original = f.publish(Some(input()), false).unwrap();
    {
        let mut store = f.sessions.lock(&f.project).unwrap();
        let mut next = store.clone();
        next.claim_queued_message(&f.source).unwrap().unwrap();
        next.mark_queue_dispatch_uncertain(
            &f.source,
            original.turn_id.as_ref().unwrap(),
            "lost response".into(),
        );
        store.persist(next).unwrap();
    }
    assert!(f.publish(None, false).is_err());
    let stored = SessionStore::read_project_snapshot(&f.path, &f.project).unwrap();
    let queue = stored.message_queue(&f.source).unwrap();
    assert_eq!(queue.messages.len(), 1);
    assert_eq!(queue.messages[0].turn_id, original.turn_id.unwrap());
    assert_eq!(queue.messages[0].state, QueueMessageState::Uncertain);
    assert!(stored.interaction("question").unwrap().result.is_some());
}
