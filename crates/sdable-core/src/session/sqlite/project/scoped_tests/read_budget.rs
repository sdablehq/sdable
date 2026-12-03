use super::*;
use crate::ProjectId;
use crate::authority::{ChangeId, Stage};
use crate::session::{
    InteractionKind, QueuedMessageInput, SessionId, SessionReadScope, SessionStore, TurnId,
};
use std::collections::BTreeSet;

struct Fixture {
    _root: tempfile::TempDir,
    path: PathBuf,
    project: ProjectId,
    change_a: ChangeId,
    change_b: ChangeId,
    a: SessionId,
    b: SessionId,
}

impl Fixture {
    fn new() -> Self {
        Self::with_history(3)
    }

    fn with_history(history_count: usize) -> Self {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("project.sqlite3");
        let project = ProjectId::from("read-budget".to_owned());
        let change_a = ChangeId::from("change-a".to_owned());
        let change_b = ChangeId::from("change-b".to_owned());
        let mut store = SessionStore::default();
        let a = store
            .open_change_session(
                &project,
                change_a.clone(),
                vec![],
                Stage::Draft,
                None,
                "codex".into(),
                "open-a".into(),
            )
            .unwrap()
            .id;
        let b = store
            .open_change_session(
                &project,
                change_b.clone(),
                vec![],
                Stage::Draft,
                None,
                "codex".into(),
                "open-b".into(),
            )
            .unwrap()
            .id;
        history(&mut store, &a, history_count);
        history(&mut store, &b, 4);
        queue(&mut store, &a, "queued-a");
        queue(&mut store, &b, "queued-b-1");
        queue(&mut store, &b, "queued-b-2");
        for (id, session) in [("question-a", &a), ("question-b", &b)] {
            store
                .submit_interaction(
                    id,
                    session,
                    None,
                    InteractionKind::Questions,
                    serde_json::json!({}),
                    false,
                )
                .unwrap();
        }
        SessionStore::create_project_database(&path, &project, &store).unwrap();
        Self {
            _root: root,
            path,
            project,
            change_a,
            change_b,
            a,
            b,
        }
    }
    fn read(&self, scope: &SessionReadScope) -> SessionStore {
        SessionStore::read_project_scope(&self.path, &self.project, scope).unwrap()
    }
    fn all(&self) -> SessionStore {
        SessionStore::read_project_snapshot(&self.path, &self.project).unwrap()
    }
}

fn queue(store: &mut SessionStore, session: &SessionId, turn: &str) {
    store
        .enqueue_message(
            session,
            TurnId::from(turn.to_owned()),
            QueuedMessageInput {
                image_offsets: Vec::new(),
                intent_snapshot: None,
                model: "model".into(),
                reasoning_effort: None,
                service_tier: None,
                content: turn.into(),
                images: vec![],
                output_locale: "zh-CN".into(),
                permission_mode: "requestApproval".into(),
            },
        )
        .unwrap();
}

struct DeclaredRead {
    interaction: &'static str,
    scope: SessionReadScope,
    sessions: usize,
    turns: usize,
    anchors: usize,
    queue_messages: usize,
    interactions: usize,
}

#[test]
fn representative_interactions_stay_within_declared_read_budgets() {
    let fixture = Fixture::new();
    let full = fixture.all();
    let turn_a = TurnId::from(format!("{}:0", fixture.a.as_str()));
    let declarations = [
        DeclaredRead {
            interaction: "发送消息与队列发布",
            scope: SessionReadScope::Session(fixture.a.clone()),
            sessions: 1,
            turns: 3,
            anchors: 4,
            queue_messages: 1,
            interactions: 1,
        },
        DeclaredRead {
            interaction: "Steering 与 Turn 状态",
            scope: SessionReadScope::Turn(turn_a.clone()),
            sessions: 1,
            turns: 1,
            anchors: 0,
            queue_messages: 1,
            interactions: 0,
        },
        DeclaredRead {
            interaction: "Change 详情与执行准备",
            scope: SessionReadScope::Change(fixture.change_a.clone()),
            sessions: 1,
            turns: 3,
            anchors: 4,
            queue_messages: 1,
            interactions: 1,
        },
        DeclaredRead {
            interaction: "托管队列 claim 资格",
            scope: SessionReadScope::Change(fixture.change_a.clone()),
            sessions: 1,
            turns: 3,
            anchors: 4,
            queue_messages: 1,
            interactions: 1,
        },
        DeclaredRead {
            interaction: "编排观察",
            scope: SessionReadScope::Change(fixture.change_a.clone()),
            sessions: 1,
            turns: 3,
            anchors: 4,
            queue_messages: 1,
            interactions: 1,
        },
        DeclaredRead {
            interaction: "Action 卡片",
            scope: SessionReadScope::Change(fixture.change_a.clone()),
            sessions: 1,
            turns: 3,
            anchors: 4,
            queue_messages: 1,
            interactions: 1,
        },
        DeclaredRead {
            interaction: "交互回答投影",
            scope: SessionReadScope::Interaction {
                session: fixture.a.clone(),
                interaction: "question-a".into(),
            },
            sessions: 1,
            turns: 3,
            anchors: 0,
            queue_messages: 0,
            interactions: 1,
        },
        DeclaredRead {
            interaction: "Session 导航索引",
            scope: SessionReadScope::Index,
            sessions: 2,
            turns: 0,
            anchors: 0,
            queue_messages: 0,
            interactions: 0,
        },
    ];
    for declared in declarations {
        assert!(
            !matches!(declared.scope, SessionReadScope::Project),
            "{} must not declare a Project-wide read",
            declared.interaction
        );
        let selected = fixture.read(&declared.scope);
        let rows = selected.row_counts();
        assert_eq!(
            (
                rows.sessions,
                rows.turns,
                rows.anchors,
                rows.queue_messages,
                rows.interactions
            ),
            (
                declared.sessions,
                declared.turns,
                declared.anchors,
                declared.queue_messages,
                declared.interactions,
            ),
            "{} exceeded or under-read its declared scope and row budget",
            declared.interaction
        );
        assert_eq!(
            read_counts(&fixture.path, &fixture.project, &declared.scope),
            rows,
            "{} diagnostics must record the same rows the read returned",
            declared.interaction
        );
        assert!(
            rows.sessions <= full.row_counts().sessions
                && rows.turns <= full.row_counts().turns
                && rows.queue_messages <= full.row_counts().queue_messages,
            "{} cannot exceed the Project snapshot it narrows",
            declared.interaction
        );
        if !matches!(declared.scope, SessionReadScope::Index) {
            assert!(
                !selected.sessions.contains_key(&fixture.b),
                "{} loaded another Change's Session",
                declared.interaction
            );
            assert!(
                selected
                    .turns
                    .values()
                    .all(|turn| turn.session_id == fixture.a),
                "{} loaded another Change's Turn",
                declared.interaction
            );
            assert!(
                selected.anchors.keys().all(|id| id == &fixture.a),
                "{} loaded another Change's anchors",
                declared.interaction
            );
            assert!(
                selected.message_queues.keys().all(|id| id == &fixture.a),
                "{} loaded another Change's queue",
                declared.interaction
            );
        }
    }

    let change = fixture.read(&SessionReadScope::Change(fixture.change_a.clone()));
    assert_eq!(
        change
            .interactions_for_change(&fixture.change_a)
            .iter()
            .map(|item| item.interaction_id.clone())
            .collect::<BTreeSet<_>>(),
        full.interactions_for_change(&fixture.change_a)
            .iter()
            .map(|item| item.interaction_id.clone())
            .collect::<BTreeSet<_>>(),
    );
    assert_eq!(full.interactions_for_change(&fixture.change_b).len(), 1);
    assert!(
        change
            .interactions_for_change(&fixture.change_a)
            .iter()
            .all(|item| item.change_id.as_ref() == Some(&fixture.change_a))
    );
    assert_eq!(
        change.message_queue(&fixture.a).unwrap(),
        full.message_queue(&fixture.a).unwrap()
    );
    assert_eq!(
        change.turns_for_session(&fixture.a),
        full.turns_for_session(&fixture.a)
    );

    let session = fixture.read(&SessionReadScope::Session(fixture.a.clone()));
    assert_eq!(
        session.message_queue(&fixture.a).unwrap(),
        full.message_queue(&fixture.a).unwrap()
    );

    let interaction = fixture.read(&SessionReadScope::Interaction {
        session: fixture.a.clone(),
        interaction: "question-a".into(),
    });
    assert_eq!(
        interaction
            .interactions_for_session(&fixture.a)
            .iter()
            .map(|item| item.interaction_id.clone())
            .collect::<Vec<_>>(),
        vec!["question-a".to_owned()]
    );

    let exact = fixture.read(&SessionReadScope::InteractionRequest("question-a".into()));
    assert_eq!(
        exact.interaction("question-a"),
        full.interaction("question-a")
    );
    assert_eq!(exact.row_counts().interactions, 1);
    assert_eq!(exact.row_counts().sessions, 0);
    assert_eq!(exact.row_counts().turns, 0);

    let turn = fixture.read(&SessionReadScope::Turn(turn_a.clone()));
    assert_eq!(turn.turn(&turn_a), full.turn(&turn_a));

    assert!(
        full.row_counts().sessions > change.row_counts().sessions
            && full.row_counts().turns > change.row_counts().turns
            && full.sessions.contains_key(&fixture.b)
    );
}

fn read_counts(
    path: &Path,
    project: &ProjectId,
    scope: &SessionReadScope,
) -> crate::session::SessionReadRowCounts {
    let (_, diagnostics) = crate::session::observe_read_diagnostics(|| {
        SessionStore::read_project_scope(path, project, scope)
    });
    assert_eq!(diagnostics.len(), 1, "one scoped read must record once");
    assert_eq!(
        std::mem::discriminant(&diagnostics[0].scope),
        std::mem::discriminant(scope)
    );
    diagnostics[0].rows.clone()
}

#[test]
fn coordinator_reads_only_the_latest_turn_for_one_worker() {
    let fixture = super::Fixture::new(80);
    let full = fixture.all();
    let expected = full
        .turns_for_session(&fixture.a)
        .into_iter()
        .max_by(|a, b| (a.started_at_ms, &a.id).cmp(&(b.started_at_ms, &b.id)))
        .unwrap();
    let selected = fixture.read(SessionReadScope::LatestTurn(fixture.a.clone()));
    assert_eq!(selected.sessions.len(), 1);
    assert_eq!(selected.turns.len(), 1);
    assert_eq!(selected.turn(&expected.id).unwrap().id, expected.id);
    assert!(selected.anchors.is_empty());
    assert!(selected.interactions.is_empty());
}

#[test]
fn queue_projection_reads_only_live_turn_and_its_messages_anchors() {
    use rusqlite::{
        StatementStatus,
        trace::{TraceEvent, TraceEventCodes},
    };
    use std::cell::Cell;

    thread_local! {
        static COST: Cell<(usize, i64)> = const { Cell::new((0, 0)) };
    }

    let mut previous_cost = None;
    for history_count in [80, 800] {
        let fixture = Fixture::with_history(history_count);
        let before = fixture.all();
        let mut updated = before.clone();
        let active = begin(&mut updated, &fixture.a, "live");
        queue(&mut updated, &fixture.a, "queued-after-live");
        updated
            .persist_project_delta(&fixture.path, &fixture.project, &before)
            .unwrap();
        let db = rusqlite::Connection::open(&fixture.path).unwrap();
        db.trace_v2(
            TraceEventCodes::SQLITE_TRACE_PROFILE,
            Some(|event| {
                if let TraceEvent::Profile(statement, _) = event {
                    COST.with(|cost| {
                        let (statements, steps) = cost.get();
                        cost.set((
                            statements + 1,
                            steps + i64::from(statement.get_status(StatementStatus::VmStep)),
                        ));
                    });
                }
            }),
        );
        let read = |scope| {
            COST.with(|cost| cost.set((0, 0)));
            let store =
                SessionStore::read_owner_verified_scope_in(&db, &fixture.project, &scope).unwrap();
            (store, COST.with(Cell::get))
        };
        let (full, baseline_cost) = read(SessionReadScope::Session(fixture.a.clone()));
        let (selected, current_cost) = read(SessionReadScope::Queue(fixture.a.clone()));
        let messages = selected.message_queue(&fixture.a).unwrap();
        assert_eq!(messages, full.message_queue(&fixture.a).unwrap());
        assert!(messages.messages[0].transcript_sequence.is_some());
        assert_eq!(messages.messages[1].transcript_sequence, None);
        assert_eq!(
            selected.active_turn_for_session(&fixture.a).unwrap().id,
            active
        );
        let rows = selected.row_counts();
        assert_eq!(
            (rows.sessions, rows.turns, rows.anchors, rows.interactions),
            (1, 1, 1, 0)
        );
        assert!(current_cost.0 < baseline_cost.0);
        assert!(current_cost.1 < baseline_cost.1);
        if let Some(expected) = previous_cost {
            assert_eq!(current_cost, expected);
        }
        previous_cost = Some(current_cost);
        eprintln!(
            "queue projection with {history_count} historic Turns: SQL {} → {}; VM steps {} → {}",
            baseline_cost.0, current_cost.0, baseline_cost.1, current_cost.1
        );
    }
}
