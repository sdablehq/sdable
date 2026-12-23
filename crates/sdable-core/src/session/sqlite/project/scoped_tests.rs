#![cfg(test)]
use super::*;
use std::{path::PathBuf, time::Instant};

fn open_session(store: &mut SessionStore, project: &ProjectId, name: &str) -> SessionId {
    store
        .open_global_session(project, SessionSpace::Changes, "codex".into(), name.into())
        .unwrap()
        .id
}

fn begin(store: &mut SessionStore, session: &SessionId, name: &str) -> TurnId {
    let id = TurnId::from(name.to_string());
    store
        .begin_turn(
            id.clone(),
            session,
            "model".into(),
            None,
            None,
            None,
            format!("input:{name}"),
            format!("event:{name}"),
            1,
        )
        .unwrap();
    id
}

fn history(store: &mut SessionStore, session: &SessionId, count: usize) {
    for index in 0..count {
        let name = format!("{}:{index}", session.as_str());
        let turn = begin(store, session, &name);
        store
            .finish_turn(&turn, AgentTurnStatus::Completed, None, None, 2)
            .unwrap();
        store.seed_test_anchor(
            session,
            &format!("anchor:{name}"),
            SessionAnchorKind::AssistantTurn,
            None,
        );
    }
}

struct Fixture {
    _root: tempfile::TempDir,
    path: PathBuf,
    project: ProjectId,
    a: SessionId,
    b: SessionId,
}

#[test]
fn first_message_admission_reloads_queue_and_retries_without_duplication() {
    let fixture = Fixture::new(2);
    let scope = SessionReadScope::FirstMessageAdmission {
        command: "first".into(),
        source: None,
    };
    let before = fixture.read(scope.clone());
    let mut next = before.clone();
    let session = next
        .open_global_session(
            &fixture.project,
            SessionSpace::Changes,
            "codex".into(),
            "first".into(),
        )
        .unwrap();
    let turn = TurnId::from("first-turn".to_owned());
    let input = QueuedMessageInput {
        image_offsets: Vec::new(),
        intent_snapshot: None,
        model: "model".into(),
        reasoning_effort: None,
        service_tier: None,
        content: "hello".into(),
        images: vec![],
        output_locale: "en-US".into(),
        permission_mode: "requestApproval".into(),
    };
    let mut failed = next.clone();
    let invalid = QueuedMessageInput {
        image_offsets: Vec::new(),
        content: String::new(),
        ..input.clone()
    };
    assert!(
        failed
            .enqueue_message(&session.id, turn.clone(), invalid)
            .is_err()
    );
    assert!(fixture.all().session(&session.id).is_none());
    next.enqueue_message(&session.id, turn.clone(), input.clone())
        .unwrap();
    let mut connection = open_project(&fixture.path, &fixture.project, true).unwrap();
    connection.execute_batch("CREATE TEMP TRIGGER fail_first_queue BEFORE INSERT ON session_message_queues BEGIN SELECT RAISE(ABORT, 'injected queue write failure'); END;").unwrap();
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .unwrap();
    let error = next
        .persist_project_delta_in(&transaction, &fixture.project, &before)
        .unwrap_err();
    assert!(error.to_string().contains("injected queue write failure"));
    let staged: i64 = transaction
        .query_row(
            "SELECT count(*) FROM sessions WHERE id = ?1",
            [session.id.as_str()],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(staged, 1);
    drop(transaction);
    assert!(fixture.all().session(&session.id).is_none());
    let queue_rows: i64 = connection
        .query_row(
            "SELECT count(*) FROM session_message_queues WHERE session_id = ?1",
            [session.id.as_str()],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(queue_rows, 0);
    drop(connection);
    next.persist_project_delta(&fixture.path, &fixture.project, &before)
        .unwrap();
    let mut replay = fixture.read(scope);
    assert!(replay.session(&fixture.b).is_none());
    assert_eq!(replay.message_queue(&session.id).unwrap().messages.len(), 1);
    replay
        .enqueue_message(&session.id, turn.clone(), input.clone())
        .unwrap();
    assert_eq!(replay.message_queue(&session.id).unwrap().messages.len(), 1);
    let changed = QueuedMessageInput {
        image_offsets: Vec::new(),
        content: "different".into(),
        ..input
    };
    assert!(replay.enqueue_message(&session.id, turn, changed).is_err());
    assert_eq!(
        fixture
            .all()
            .message_queue(&session.id)
            .unwrap()
            .messages
            .len(),
        1
    );
}
impl Fixture {
    fn new(peer_history: usize) -> Self {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("project.sqlite3");
        let project = ProjectId::from("scoped-project".to_string());
        let mut store = SessionStore::default();
        let a = open_session(&mut store, &project, "open-a");
        let b = open_session(&mut store, &project, "open-b");
        history(&mut store, &a, 3);
        history(&mut store, &b, peer_history);
        SessionStore::create_project_database(&path, &project, &store).unwrap();
        Self {
            _root: root,
            path,
            project,
            a,
            b,
        }
    }
    fn read(&self, scope: SessionReadScope) -> SessionStore {
        SessionStore::read_project_scope(&self.path, &self.project, &scope).unwrap()
    }
    fn all(&self) -> SessionStore {
        SessionStore::read_project_snapshot(&self.path, &self.project).unwrap()
    }
    fn connect(&self, id: &SessionId, command: &str) -> AgentSession {
        let previous = self.read(SessionReadScope::Session(id.clone()));
        let mut next = previous.clone();
        let revision = previous.session(id).unwrap().revision;
        let result = next
            .record_connection(id, command.into(), revision, SessionStatus::Connected, None)
            .unwrap();
        next.persist_project_delta(&self.path, &self.project, &previous)
            .unwrap();
        result
    }
}

#[test]
fn interleaved_scoped_updates_preserve_unloaded_sessions_and_histories() {
    let fixture = Fixture::new(12);
    let a_before = fixture.read(SessionReadScope::Session(fixture.a.clone()));
    assert_eq!(a_before.sessions.len(), 1);
    assert!(
        a_before
            .turns
            .values()
            .all(|turn| turn.session_id == fixture.a)
    );
    assert!(a_before.anchors.keys().all(|id| id == &fixture.a));
    let b_committed = fixture.connect(&fixture.b, "connect-b");
    let b_history = fixture.read(SessionReadScope::Session(fixture.b.clone()));
    let mut a_after = a_before.clone();
    a_after
        .record_connection(
            &fixture.a,
            "connect-a".into(),
            a_before.session(&fixture.a).unwrap().revision,
            SessionStatus::Connected,
            None,
        )
        .unwrap();
    a_after
        .persist_project_delta(&fixture.path, &fixture.project, &a_before)
        .unwrap();
    let final_store = fixture.all();
    assert_eq!(final_store.session(&fixture.b).unwrap(), b_committed);
    assert_eq!(
        serde_json::to_value(fixture.read(SessionReadScope::Session(fixture.b.clone()))).unwrap(),
        serde_json::to_value(b_history).unwrap()
    );
    assert_eq!(final_store.turns.len(), 15);
    assert_eq!(final_store.anchors_for_session(&fixture.b).len(), 12);
    assert!(final_store.command_payloads.contains_key("connect-b"));
    assert!(final_store.command_payloads.contains_key("connect-a"));
}

#[test]
fn unloaded_existing_session_turn_and_receipt_cannot_be_forged_as_new() {
    let fixture = Fixture::new(2);
    let before_all = serde_json::to_value(fixture.all()).unwrap();
    let previous = fixture.read(SessionReadScope::Session(fixture.a.clone()));
    let peer = fixture.read(SessionReadScope::Session(fixture.b.clone()));
    assert!(!previous.sessions.contains_key(&fixture.b));
    let mut forged = previous.clone();
    let mut session = peer.session(&fixture.b).unwrap();
    session.title = Some("forged replacement".into());
    forged.sessions.insert(fixture.b.clone(), session);
    assert!(
        forged
            .persist_project_delta(&fixture.path, &fixture.project, &previous)
            .is_err()
    );

    let mut forged = previous.clone();
    let (id, mut turn) = peer
        .turns
        .iter()
        .next()
        .map(|(id, turn)| (id.clone(), turn.clone()))
        .unwrap();
    turn.model = Some("forged-model".into());
    forged.turns.insert(id, turn);
    assert!(
        forged
            .persist_project_delta(&fixture.path, &fixture.project, &previous)
            .is_err()
    );

    let mut forged = previous.clone();
    assert!(!previous.command_payloads.contains_key("open-b"));
    forged
        .command_payloads
        .insert("open-b".into(), "forged payload".into());
    forged
        .command_outcomes
        .insert("open-b".into(), peer.command_outcomes["open-b"].clone());
    assert!(
        forged
            .persist_project_delta(&fixture.path, &fixture.project, &previous)
            .is_err()
    );
    assert_eq!(serde_json::to_value(fixture.all()).unwrap(), before_all);
}

#[test]
fn turn_and_read_marker_scopes_preserve_other_history_and_merge_observed_prefix() {
    let fixture = Fixture::new(10);
    let target_turn = fixture
        .all()
        .turns
        .values()
        .find(|turn| turn.session_id == fixture.a)
        .unwrap()
        .id
        .clone();
    let turn_before = fixture.read(SessionReadScope::Turn(target_turn.clone()));
    assert_eq!(turn_before.sessions.len(), 1);
    assert_eq!(turn_before.turns.len(), 1);
    assert!(turn_before.turns.contains_key(&target_turn));
    assert!(turn_before.anchors.is_empty());
    assert!(turn_before.command_payloads.contains_key("open-a"));
    assert!(!turn_before.command_payloads.contains_key("open-b"));
    let mut turn_after = turn_before.clone();
    turn_after
        .turns
        .get_mut(&target_turn)
        .unwrap()
        .provider_turn_id = Some("provider-result".into());
    turn_after
        .persist_project_delta(&fixture.path, &fixture.project, &turn_before)
        .unwrap();
    assert_eq!(fixture.all().turns.len(), 13);

    let observed = fixture.read(SessionReadScope::Session(fixture.a.clone()));
    let revision = observed.session(&fixture.a).unwrap().revision;
    let read_through = observed.latest_anchor_sequence(&fixture.a).unwrap();
    fixture.connect(&fixture.a, "new-connection");
    let previous = fixture.read(SessionReadScope::Session(fixture.a.clone()));
    let mut appended = previous.clone();
    appended.seed_test_anchor(
        &fixture.a,
        "new-after-read",
        SessionAnchorKind::AssistantTurn,
        None,
    );
    appended
        .persist_project_delta(&fixture.path, &fixture.project, &previous)
        .unwrap();
    let scope = SessionReadScope::ReadMarker {
        session: fixture.a.clone(),
        command: "read-prefix".into(),
    };
    let previous = fixture.read(scope.clone());
    assert_eq!(previous.sessions.len(), 1);
    assert!(previous.turns.is_empty());
    assert!(previous.message_queues.is_empty());
    assert_eq!(previous.anchors_for_session(&fixture.a).len(), 1);
    assert!(previous.command_payloads.is_empty());
    let mut next = previous.clone();
    next.mark_read(
        &fixture.a,
        "read-prefix".into(),
        revision,
        Some(read_through),
    )
    .unwrap();
    next.persist_project_delta(&fixture.path, &fixture.project, &previous)
        .unwrap();
    let replay = fixture.read(scope);
    assert_eq!(replay.command_payloads.len(), 1);
    let mut duplicate = replay.clone();
    duplicate
        .mark_read(
            &fixture.a,
            "read-prefix".into(),
            revision,
            Some(read_through),
        )
        .unwrap();
    duplicate
        .persist_project_delta(&fixture.path, &fixture.project, &replay)
        .unwrap();
    let committed = fixture.all();
    assert_eq!(
        committed.session(&fixture.a).unwrap().last_read_sequence,
        Some(read_through)
    );
    assert_eq!(
        committed.session(&fixture.a).unwrap().status,
        SessionStatus::Connected
    );
    assert_eq!(committed.anchors_for_session(&fixture.a).len(), 4);
    assert_eq!(committed.unread_event_count(&fixture.a), 1);
    assert_eq!(committed.anchors_for_session(&fixture.b).len(), 10);
}

#[test]
fn family_scope_resolves_stored_relations_and_replays_stop_once() {
    let root = tempfile::tempdir().unwrap();
    let project = ProjectId::from("families".to_string());
    let path = root.path().join("project.sqlite3");
    let mut initial = SessionStore::default();
    let mut families = Vec::new();
    for number in 0..2 {
        let parent = open_session(&mut initial, &project, &format!("parent-{number}"));
        let turn = begin(&mut initial, &parent, &format!("running-{number}"));
        initial.mark_turn_running(&turn).unwrap();
        let child = initial
            .admit_delegated_session(
                &parent,
                &turn,
                &format!("child-{number}"),
                "Inspect",
                "codex",
                "model",
                None,
                None,
            )
            .unwrap()
            .session
            .id;
        families.push((parent, turn, child));
    }
    SessionStore::create_project_database(&path, &project, &initial).unwrap();
    let (parent, turn, child) = &families[0];
    let scope = SessionReadScope::Family(child.clone());
    let previous = SessionStore::read_project_scope(&path, &project, &scope).unwrap();
    assert_eq!(previous.sessions.len(), 2);
    assert!(previous.session(parent).is_some());
    assert!(previous.session(child).is_some());
    assert!(previous.session(&families[1].0).is_none());
    assert!(previous.session(&families[1].2).is_none());
    let mut next = previous.clone();
    next.record_delegated_stop(parent, turn, child, "stop-once", None)
        .unwrap();
    next.persist_project_delta(&path, &project, &previous)
        .unwrap();
    let replay = SessionStore::read_project_scope(&path, &project, &scope).unwrap();
    let mut retry = replay.clone();
    retry
        .record_delegated_stop(parent, turn, child, "stop-once", None)
        .unwrap();
    retry
        .persist_project_delta(&path, &project, &replay)
        .unwrap();
    let all = SessionStore::read_project_snapshot(&path, &project).unwrap();
    assert_eq!(all.sessions.len(), 4);
    assert_eq!(all.delegated_facts.len(), 1);
    assert_eq!(all.session(&families[1].0), initial.session(&families[1].0));
    assert_eq!(all.session(&families[1].2), initial.session(&families[1].2));
}

#[test]
fn sql_failure_rolls_back_only_target_work_and_retry_reads_latest_target() {
    let fixture = Fixture::new(4);
    let a_before = fixture.read(SessionReadScope::Session(fixture.a.clone()));
    let b_committed = fixture.connect(&fixture.b, "b-before-failure");
    let mut db = open_project(&fixture.path, &fixture.project, true).unwrap();
    db.execute_batch("CREATE TEMP TRIGGER reject_scoped_receipt BEFORE INSERT ON session_command_receipts WHEN NEW.id='fail-a' BEGIN SELECT RAISE(ABORT,'injected scoped failure'); END;").unwrap();
    let mut a_after = a_before.clone();
    a_after
        .record_connection(
            &fixture.a,
            "fail-a".into(),
            a_before.session(&fixture.a).unwrap().revision,
            SessionStatus::Connected,
            None,
        )
        .unwrap();
    let transaction = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .unwrap();
    let error = a_after
        .persist_project_delta_in(&transaction, &fixture.project, &a_before)
        .unwrap_err();
    assert!(error.to_string().contains("injected scoped failure"));
    let staged_revision: i64 = transaction
        .query_row(
            "SELECT revision FROM sessions WHERE id=?1",
            [fixture.a.as_str()],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(
        staged_revision as u64,
        a_after.session(&fixture.a).unwrap().revision
    );
    assert!(staged_revision as u64 > a_before.session(&fixture.a).unwrap().revision);
    drop(transaction);
    let failed = fixture.all();
    assert_eq!(failed.session(&fixture.a), a_before.session(&fixture.a));
    assert_eq!(failed.session(&fixture.b), Some(b_committed.clone()));
    assert!(!failed.command_payloads.contains_key("fail-a"));
    drop(db);
    fixture.connect(&fixture.a, "fail-a");
    let retried = fixture.all();
    assert_eq!(retried.session(&fixture.b), Some(b_committed));
    assert!(retried.command_payloads.contains_key("fail-a"));
    assert_eq!(
        retried.session(&fixture.a).unwrap().status,
        SessionStatus::Connected
    );
}

#[test]
fn scoped_working_set_measurement_does_not_grow_with_unrelated_turn_history() {
    for peer_history in [16, 2048] {
        let fixture = Fixture::new(peer_history);
        let started = Instant::now();
        let scoped = fixture.read(SessionReadScope::Session(fixture.a.clone()));
        let read_elapsed = started.elapsed();
        let working_set = (
            scoped.sessions.len(),
            scoped.turns.len(),
            scoped.anchors.values().map(Vec::len).sum::<usize>(),
            scoped.command_payloads.len(),
        );
        assert_eq!(working_set, (1, 3, 3, 1));
        let started = Instant::now();
        let mut next = scoped.clone();
        next.record_connection(
            &fixture.a,
            "measured-connect".into(),
            scoped.session(&fixture.a).unwrap().revision,
            SessionStatus::Connected,
            None,
        )
        .unwrap();
        next.persist_project_delta(&fixture.path, &fixture.project, &scoped)
            .unwrap();
        let operation_elapsed = started.elapsed();
        eprintln!(
            "scoped measurement: peer_turns={peer_history}, loaded_sessions={}, loaded_turns={}, loaded_anchors={}, loaded_receipts={}, read_us={}, reduce_and_commit_us={}",
            working_set.0,
            working_set.1,
            working_set.2,
            working_set.3,
            read_elapsed.as_micros(),
            operation_elapsed.as_micros()
        );
        assert_eq!(fixture.all().turns.len(), peer_history + 3);
    }
}

#[test]
fn admission_loads_exact_creation_model_receipts_and_existing_review_requester() {
    let fixture = Fixture::new(9);
    let scope = SessionReadScope::Admission {
        command: "review-admission".into(),
        requester: Some(fixture.a.clone()),
    };
    let before = fixture.read(scope.clone());
    assert_eq!(before.sessions.len(), 1);
    assert!(before.session(&fixture.a).is_some());
    assert!(before.session(&fixture.b).is_none());
    assert!(before.turns.is_empty());
    assert!(before.anchors.is_empty());
    assert!(before.command_payloads.is_empty());
    let mut admitted = before.clone();
    let created = admitted
        .open_global_session(
            &fixture.project,
            SessionSpace::Changes,
            "codex".into(),
            "review-admission".into(),
        )
        .unwrap();
    let selected = admitted
        .record_model_selection(
            &created.id,
            "review-admission:model-selection".into(),
            created.revision,
            "review-model".into(),
            None,
            None,
        )
        .unwrap();
    admitted
        .persist_project_delta(&fixture.path, &fixture.project, &before)
        .unwrap();
    let replay = fixture.read(scope);
    assert_eq!(replay.sessions.len(), 2);
    assert!(replay.session(&fixture.a).is_some());
    assert_eq!(replay.session(&created.id), Some(selected.clone()));
    assert_eq!(replay.command_payloads.len(), 2);
    assert!(replay.command_payloads.contains_key("review-admission"));
    assert!(
        replay
            .command_payloads
            .contains_key("review-admission:model-selection")
    );
    assert!(replay.turns.is_empty());
    assert!(replay.anchors.is_empty());
    let mut retry = replay.clone();
    let repeated = retry
        .open_global_session(
            &fixture.project,
            SessionSpace::Changes,
            "codex".into(),
            "review-admission".into(),
        )
        .unwrap();
    assert_eq!(repeated.id, created.id);
    assert_eq!(
        retry
            .record_model_selection(
                &repeated.id,
                "review-admission:model-selection".into(),
                created.revision,
                "review-model".into(),
                None,
                None
            )
            .unwrap(),
        selected
    );
    retry
        .persist_project_delta(&fixture.path, &fixture.project, &replay)
        .unwrap();
    assert_eq!(fixture.all().sessions.len(), 3);
    assert_eq!(fixture.all().turns.len(), 12);
}

#[test]
fn aggregated_peer_context_matches_domain_projection_filters_activity_and_limits() {
    use crate::session_context::{PEER_SESSION_CONTEXT_LIMIT, peer_session_context};
    let fixture = Fixture::new(2);
    let previous = fixture.all();
    let mut populated = previous.clone();
    let mut eligible = Vec::new();
    for index in 0..9 {
        let peer = open_session(&mut populated, &fixture.project, &format!("peer-{index}"));
        history(&mut populated, &peer, 2);
        let latest = begin(&mut populated, &peer, &format!("latest-{index}"));
        populated
            .admit_human_anchor(
                &peer,
                &latest,
                &format!("peer-title-{index}"),
                SessionAnchorKind::UserMessage,
                SessionMessageSource::Composer,
                &format!("Peer task {index}"),
            )
            .unwrap();
        if index < 2 {
            populated.mark_turn_running(&latest).unwrap();
        } else {
            populated
                .finish_turn(&latest, AgentTurnStatus::Completed, None, None, 100 + index)
                .unwrap();
        }
        eligible.push(peer);
    }
    let archived = open_session(&mut populated, &fixture.project, "archived-peer");
    populated
        .archive_session(&archived, "archive-peer".into(), 0)
        .unwrap();
    let other_space = populated
        .open_global_session(
            &fixture.project,
            SessionSpace::Guide,
            "codex".into(),
            "other-space".into(),
        )
        .unwrap()
        .id;
    let change = ChangeId::from("peer-change".to_string());
    let subject_current = populated
        .open_change_session(
            &fixture.project,
            change.clone(),
            Vec::new(),
            Stage::Running,
            None,
            "codex".into(),
            "subject-current".into(),
        )
        .unwrap();
    let subject_active = populated
        .open_change_session(
            &fixture.project,
            change.clone(),
            Vec::new(),
            Stage::Running,
            None,
            "codex".into(),
            "subject-active".into(),
        )
        .unwrap();
    let active = begin(&mut populated, &subject_active.id, "subject-active-turn");
    populated.mark_turn_running(&active).unwrap();
    populated.seed_test_anchor(
        &subject_active.id,
        "subject-event",
        SessionAnchorKind::AssistantTurn,
        None,
    );
    let subject_idle = populated
        .open_change_session(
            &fixture.project,
            change,
            Vec::new(),
            Stage::Running,
            None,
            "codex".into(),
            "subject-idle".into(),
        )
        .unwrap();
    let other_subject = populated
        .open_change_session(
            &fixture.project,
            ChangeId::from("other-change".to_string()),
            Vec::new(),
            Stage::Running,
            None,
            "codex".into(),
            "other-subject".into(),
        )
        .unwrap();
    populated
        .persist_project_delta(&fixture.path, &fixture.project, &previous)
        .unwrap();
    let committed = fixture.all();
    for current in [
        committed.session(&fixture.a).unwrap(),
        committed.session(&subject_current.id).unwrap(),
    ] {
        let expected = peer_session_context(&current, &committed);
        let actual = SessionStore::read_peer_context(&fixture.path, &current).unwrap();
        assert_eq!(actual, expected);
        assert!(
            actual
                .sessions
                .iter()
                .all(|peer| peer.session_id != current.id
                    && peer.session_id != archived
                    && peer.session_id != other_space
                    && peer.session_id != other_subject.id)
        );
        if current.id == fixture.a {
            assert_eq!(actual.sessions.len(), PEER_SESSION_CONTEXT_LIMIT);
            assert_eq!(actual.omitted_count, 2);
            assert!(actual.sessions[..2].iter().all(|peer| peer.active_turn));
            let running = actual
                .sessions
                .iter()
                .find(|peer| peer.session_id == eligible[0])
                .unwrap();
            assert_eq!(running.latest_turn_status, Some(AgentTurnStatus::Running));
            assert_eq!(running.last_activity_ms, Some(3));
            assert_eq!(running.event_count, 3);
            assert_eq!(running.title.as_deref(), Some("Peer task 0"));
            assert!(actual.sessions[2..].iter().all(|peer| !peer.active_turn
                && peer.latest_turn_status == Some(AgentTurnStatus::Completed)));
        } else {
            assert_eq!(actual.omitted_count, 0);
            assert_eq!(actual.sessions.len(), 2);
            assert_eq!(actual.sessions[0].session_id, subject_active.id);
            assert!(actual.sessions[0].active_turn);
            assert_eq!(actual.sessions[0].event_count, 1);
            let idle = actual
                .sessions
                .iter()
                .find(|peer| peer.session_id == subject_idle.id)
                .unwrap();
            assert!(!idle.active_turn);
            assert_eq!(idle.latest_turn_status, None);
            assert_eq!(idle.last_activity_ms, None);
            assert_eq!(idle.event_count, 0);
        }
    }
}

#[test]
fn project_stop_candidates_preserve_unfinished_facts_without_selecting_history() {
    let fixture = Fixture::new(100);
    let before = fixture.all();
    let mut next = before.clone();
    let active = begin(&mut next, &fixture.a, "stop:active");
    next.mark_turn_running(&active).unwrap();
    next.bind_turn_receipt(&active, "pending-action".into())
        .unwrap();
    let child = next
        .admit_delegated_session(
            &fixture.a,
            &active,
            "stop:child",
            "work",
            "codex",
            "model",
            None,
            None,
        )
        .unwrap()
        .session
        .id;
    let receipt_only = open_session(&mut next, &fixture.project, "terminal-receipt");
    let completed = begin(&mut next, &receipt_only, "stop:terminal-receipt");
    next.bind_turn_receipt(&completed, "terminal-action".into())
        .unwrap();
    next.finish_turn(&completed, AgentTurnStatus::Completed, None, None, 2)
        .unwrap();
    let history_only = open_session(&mut next, &fixture.project, "history-only");
    history(&mut next, &history_only, 20);
    next.enqueue_message(
        &fixture.b,
        TurnId::from("stop:queued".to_owned()),
        QueuedMessageInput {
            image_offsets: Vec::new(),
            intent_snapshot: None,
            model: "model".into(),
            reasoning_effort: None,
            service_tier: None,
            content: "queued".into(),
            images: vec![],
            output_locale: "en".into(),
            permission_mode: "requestApproval".into(),
        },
    )
    .unwrap();
    next.persist_project_delta(&fixture.path, &fixture.project, &before)
        .unwrap();
    let selected =
        SessionStore::project_stop_candidate_ids(&fixture.path, &fixture.project).unwrap();
    assert!(selected.contains(&fixture.a));
    assert!(selected.contains(&fixture.b));
    assert!(selected.contains(&child));
    assert!(!selected.contains(&receipt_only));
    assert!(
        fixture
            .all()
            .pending_terminal_receipts()
            .iter()
            .any(|(turn, action)| turn.id == completed && action == "terminal-action")
    );
    assert!(!selected.contains(&history_only));
    let db = Connection::open(&fixture.path).unwrap();
    let historical_turn = format!("{}:0", fixture.b.as_str());
    db.execute("UPDATE session_message_queues SET queue_json=json_set(queue_json,'$.messages[0].state','dispatched','$.messages[0].turnId',?2) WHERE session_id=?1", (fixture.b.as_str(), historical_turn)).unwrap();
    drop(db);
    let selected =
        SessionStore::project_stop_candidate_ids(&fixture.path, &fixture.project).unwrap();
    assert!(!selected.contains(&fixture.b));
}

#[test]
fn navigation_scope_does_not_decode_terminal_sessions_and_globals_are_bounded() {
    let fixture = Fixture::new(1);
    let before = fixture.all();
    let mut populated = before.clone();
    for i in 0..60 {
        let id = open_session(
            &mut populated,
            &fixture.project,
            &format!("navigation-global:{i}"),
        );
        populated.seed_test_anchor(
            &id,
            &format!("navigation-anchor:{i}"),
            SessionAnchorKind::HumanCommand,
            None,
        );
    }
    populated
        .persist_project_delta(&fixture.path, &fixture.project, &before)
        .unwrap();
    let mut authority = crate::authority_storage::AuthorityRepository::open_project(
        &fixture.path,
        &fixture.project,
    )
    .unwrap();
    let change = authority
        .create_change(
            &fixture.project,
            crate::authority::CommandId::from("navigation-change".to_owned()),
            crate::authority::CreateChangeInput {
                title: "Terminal history".into(),
                ..Default::default()
            },
        )
        .unwrap();
    let db = open_project(&fixture.path, &fixture.project, true).unwrap();
    db.execute(
        "UPDATE changes SET stage='Done' WHERE id=?",
        [change.id.as_str()],
    )
    .unwrap();
    db.execute("UPDATE sessions SET subject_kind='change',subject_key=?1,status='unreadable-terminal' WHERE id=?2",(change.id.as_str(),fixture.a.as_str())).unwrap();
    db.execute(
        "UPDATE session_anchors SET kind=?1 WHERE session_id=?2",
        (
            serde_json::to_string(&SessionAnchorKind::UserMessage).unwrap(),
            fixture.b.as_str(),
        ),
    )
    .unwrap();
    drop(db);
    drop(authority);
    let selected = fixture.read(SessionReadScope::Navigation(vec![]));
    assert!(selected.session(&fixture.a).is_none());
    assert!(selected.sessions.len() <= 50);
    assert!(!selected.sessions.is_empty());
    assert!(SessionStore::read_project_snapshot(&fixture.path, &fixture.project).is_err());
    let family = SessionStore::read_project_scope(
        &fixture.path,
        &fixture.project,
        &SessionReadScope::Family(fixture.a.clone()),
    );
    assert!(family.is_err());
}

mod busy_tests;

mod navigation_page_tests;

mod bounded_navigation_summaries;
mod read_budget;

#[test]
fn change_scope_reads_only_its_own_sessions_turns_queues_and_anchors() {
    use std::collections::BTreeSet;

    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("project.sqlite3");
    let project = ProjectId::from("change-scope".to_owned());
    let change_a = crate::authority::ChangeId::from("change-a".to_owned());
    let change_b = crate::authority::ChangeId::from("change-b".to_owned());
    let mut store = SessionStore::default();
    let a = store
        .open_change_session(
            &project,
            change_a.clone(),
            vec![],
            crate::authority::Stage::Draft,
            None,
            "codex".into(),
            "a".into(),
        )
        .unwrap()
        .id;
    let b = store
        .open_change_session(
            &project,
            change_b.clone(),
            vec![],
            crate::authority::Stage::Draft,
            None,
            "codex".into(),
            "b".into(),
        )
        .unwrap()
        .id;
    history(&mut store, &a, 3);
    history(&mut store, &b, 4);
    SessionStore::create_project_database(&path, &project, &store).unwrap();

    let selected =
        SessionStore::read_project_scope(&path, &project, &SessionReadScope::Change(change_a))
            .unwrap();
    assert_eq!(
        selected.sessions.keys().cloned().collect::<BTreeSet<_>>(),
        BTreeSet::from([a.clone()]),
        "a single Change read must not load another Change's Session"
    );
    assert!(selected.turns.values().all(|turn| turn.session_id == a));
    assert!(selected.anchors.keys().all(|id| id == &a));
    assert!(selected.message_queues.keys().all(|id| id == &a));

    let full = SessionStore::read_project_snapshot(&path, &project).unwrap();
    assert!(full.sessions.contains_key(&b));
    assert!(selected.turns.len() < full.turns.len());
    assert!(selected.anchors.len() < full.anchors.len());
}

#[test]
fn replacement_database_cannot_accept_a_stale_session_delta() {
    let fixture = Fixture::new(1);
    let before = fixture.all();
    let identity = crate::project_storage::database_identity(&fixture.path).unwrap();
    std::fs::rename(&fixture.path, fixture.path.with_extension("backup")).unwrap();
    crate::project_storage::ProjectDatabase::create(&fixture.path, &fixture.project).unwrap();
    let mut busy = false;
    assert!(
        before
            .persist_project_delta_observed(
                &fixture.path,
                &fixture.project,
                &SessionStore::default(),
                identity,
                false,
                &mut busy,
            )
            .is_err()
    );
    let db =
        crate::project_storage::ProjectDatabase::open(&fixture.path, &fixture.project).unwrap();
    assert_eq!(
        db.query_row("SELECT COUNT(*) FROM sessions", [], |row| row
            .get::<_, i64>(0))
            .unwrap(),
        0
    );
}
