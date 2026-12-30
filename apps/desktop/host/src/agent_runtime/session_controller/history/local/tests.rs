#![cfg(test)]
use super::*;
use sdable_core::session::{
    AgentTurnOutcome, QueueMessageState, QueuedMessageInput, SessionMessageSource, SessionSpace,
    TurnId,
};

struct Fixture {
    root: tempfile::TempDir,
    project: ProjectId,
    id: SessionId,
}

impl Fixture {
    fn new() -> Self {
        Self::base(false)
    }
    fn base(discuss: bool) -> Self {
        let root = tempfile::tempdir().unwrap();
        let project = ProjectId::from("project:offline".to_owned());
        let mut store = SessionStore::default();
        let id = store
            .open_global_session(
                &project,
                SessionSpace::Changes,
                "codex".into(),
                "open".into(),
            )
            .unwrap()
            .id;
        if discuss {
            store
                .bind_intent(&id, sdable_core::session::AgentTrigger::ChangesNewSession)
                .unwrap();
        }
        store
            .record_provider_session(&id, "offline-provider".into(), "workspace".into())
            .unwrap();
        SessionStore::create_project_database(
            &root.path().join("project.sqlite3"),
            &project,
            &store,
        )
        .unwrap();
        Self { root, project, id }
    }

    fn open(&self) -> Arc<SessionController> {
        let controller = Arc::new(SessionController::new());
        controller
            .register(&self.project, self.root.path().join("project.sqlite3"))
            .unwrap();
        controller
    }

    fn start(
        &self,
        controller: &Arc<SessionController>,
        name: &str,
        queue_next: bool,
    ) -> SessionTurnGuard {
        let turn = TurnId::from(name.to_string());
        let message = input("  原话 😀\n下一行  ");
        if queue_next {
            let mut owner = controller.lock_session(&self.id).unwrap();
            let mut next = owner.clone();
            next.enqueue_message(&self.id, turn.clone(), message.clone())
                .unwrap();
            next.enqueue_message(&self.id, TurnId::from("second".to_owned()), input("待发送"))
                .unwrap();
            let claimed = next.claim_queued_message(&self.id).unwrap().unwrap();
            assert!(claimed.transcript_sequence.is_some());
            owner.persist(next).unwrap();
        }
        let event = SessionEvent {
            provider_duration_ms: None,
            provider_turns: Vec::new(),
            images: message.images,
            image_offsets: message.image_offsets,
            source: Some(SessionMessageSource::Composer),
            event_id: format!("user:{name}"),
            sequence: 0,
            kind: SessionEventKind::UserMessage,
            content: message.content,
            parts: vec![],
            provider_turn_id: None,
            interrupted: false,
            replaces_event_id: None,
        };
        let (cancel, _) = mpsc::channel();
        let guard = controller
            .register_turn_with_human_event(
                format!("work:{name}"),
                self.project.clone(),
                self.id.clone(),
                "model".into(),
                None,
                None,
                None,
                turn,
                format!("fingerprint:{name}"),
                format!("assistant:{name}"),
                Some(event),
                None,
                cancel,
            )
            .unwrap();
        guard.mark_running().unwrap();
        controller
            .mark_session_turn_dispatched(self.id.as_str())
            .unwrap();
        guard
    }
}

fn input(text: &str) -> QueuedMessageInput {
    QueuedMessageInput {
        model: "model".into(),
        reasoning_effort: None,
        service_tier: None,
        content: text.into(),
        images: vec![format!("data:image/png;base64,{}", "YWJj".repeat(9000))],
        image_offsets: vec![1],
        output_locale: "zh-CN".into(),
        permission_mode: "requestApproval".into(),
        intent_snapshot: None,
    }
}

fn progress(controller: &SessionController, id: &SessionId, text: &str) {
    let snapshot = AgentTurnSnapshot {
        acp_message_parts: Default::default(),
        provider_duration_ms: None,
        internal_retry: None,
        provider_turns: vec![],
        native_tool_bindings: vec![],
        tool_invocation_bindings: vec![],
        context_preparation: None,
        parts: vec![super::super::tests::stream_part(0, text)],
    };
    controller.update_snapshot(id.as_str(), &snapshot).unwrap();
}

fn finish(guard: &mut SessionTurnGuard, name: &str, text: &str) {
    guard
        .settle(SessionTurnSettlement::Completed(TurnOutputSettlement {
            assistant_event_id: format!("assistant:{name}"),
            assistant_message: text.into(),
            parts: vec![super::super::tests::stream_part(0, text)],
            provider_turn_id: None,
            provider_turns: vec![],
            correction: None,
        }))
        .unwrap();
}

#[test]
fn restart_mid_stream_reads_only_admitted_messages_and_never_resends() {
    let fixture = Fixture::new();
    let id = &fixture.id;
    {
        let live = fixture.open();
        let mut first = fixture.start(&live, "first", true);
        progress(&live, id, "保留这段");
        first.mark_terminal_persisted_for_test();
    }
    let cold = fixture.open();
    assert!(
        !cold
            .history_read_required(id.as_str(), None, false)
            .unwrap()
    );
    let latest = cold.history_page(id.as_str(), None, 1).unwrap();
    assert_eq!(latest.messages.len(), 1);
    let reply = &latest.messages[0];
    assert_eq!(reply.content, "保留这段");
    assert!(reply.interrupted);
    assert_eq!(reply.parts[0].status, SessionMessagePartStatus::Incomplete);
    let earlier = cold
        .history_page(id.as_str(), latest.before_cursor.as_deref(), 1)
        .unwrap();
    assert_eq!(earlier.messages[0].content, "  原话 😀\n下一行  ");
    assert_eq!(earlier.messages[0].image_offsets, [1]);
    assert!(!earlier.has_more);
    let image = cold
        .history_content_range(
            id.as_str(),
            "user:first",
            None,
            crate::AgentContentField::Image,
            Some(0),
            0,
            65536,
        )
        .unwrap();
    assert_eq!(image.value, input("").images[0]);
    let store = cold.read_session(id).unwrap();
    assert_eq!(store.turns_for_session(id).len(), 1);
    assert_eq!(
        store
            .turn(&TurnId::from("first".to_owned()))
            .unwrap()
            .outcome,
        Some(AgentTurnOutcome::Unknown)
    );
    let queue = store.message_queue(id).unwrap();
    assert!(queue.paused);
    assert!(queue.messages.iter().any(|m| m.turn_id.as_str() == "second"
        && m.input.content == "待发送"
        && m.state == QueueMessageState::Suspended
        && m.transcript_sequence.is_none()));
    assert!(store.clone().claim_queued_message(id).unwrap().is_none());
}

#[test]
fn gap_without_local_messages_requires_explicit_recovery() {
    let fixture = Fixture::new();
    let id = &fixture.id;
    {
        let live = fixture.open();
        let mut owner = live.lock_session(id).unwrap();
        let mut next = owner.clone();
        next.stage_recovered_history(id, vec![], true).unwrap();
        owner.persist(next).unwrap();
    }
    let cold = fixture.open();
    assert!(
        !cold
            .history_read_required(id.as_str(), None, false)
            .unwrap()
    );
    let page = cold.history_page(id.as_str(), None, 2).unwrap();
    assert!(matches!(page.history, crate::AgentHistoryStatus::Partial));
    assert!(page.messages.is_empty());
    assert!(!page.has_more);
    assert!(
        cold.read_session(id)
            .unwrap()
            .turns_for_session(id)
            .is_empty()
    );
    assert!(cold.history_read_required(id.as_str(), None, true).unwrap());
}

#[test]
fn offline_read_is_stable_after_completion_and_a_new_turn_before_paging() {
    let fixture = Fixture::new();
    let id = fixture.id.as_str();
    {
        let live = fixture.open();
        let mut guard = fixture.start(&live, "one", false);
        progress(&live, &fixture.id, "中间版本");
        finish(&mut guard, "one", "最终版本");
        drop(guard);
        assert!(!live.history_read_required(id, None, false).unwrap());
        assert!(live.history_read_required(id, None, true).unwrap());
    }
    {
        let live = fixture.open();
        let mut guard = fixture.start(&live, "two", false);
        finish(&mut guard, "two", "第二次");
        let last = live.history_page(id, None, 2).unwrap();
        assert_eq!(last.messages[0].sequence, 2);
        let earlier = live
            .history_page(id, last.before_cursor.as_deref(), 2)
            .unwrap();
        assert_eq!(earlier.messages[1].content, "最终版本");
        assert!(!earlier.messages[1].interrupted);
        assert_eq!(
            earlier.messages[1].parts[0].status,
            SessionMessagePartStatus::Complete
        );
    }
    let cold = fixture.open();
    assert!(!cold.history_read_required(id, None, false).unwrap());
    let latest = cold.history_page(id, None, 2).unwrap();
    let cursor = latest.before_cursor.as_deref().unwrap();
    assert!(!cold.history_read_required(id, Some(cursor), false).unwrap());
    let earlier = cold.history_page(id, Some(cursor), 2).unwrap();
    assert!(!earlier.has_more);
    let ordered = earlier
        .messages
        .iter()
        .chain(&latest.messages)
        .map(|event| event.event_id.as_str())
        .collect::<Vec<_>>();
    assert_eq!(
        ordered,
        ["user:one", "assistant:one", "user:two", "assistant:two"]
    );
    for page in [&earlier, &latest] {
        let user = &page.messages[0];
        assert_eq!(user.image_offsets, [1]);
        let image = cold
            .history_content_range(
                id,
                &user.event_id,
                None,
                crate::AgentContentField::Image,
                Some(0),
                0,
                65536,
            )
            .unwrap();
        assert_eq!(image.value, input("").images[0]);
    }
    assert_eq!(cold.runtime.owners.spawned_processes(), 0);
    assert_eq!(
        cold.read_session(&fixture.id)
            .unwrap()
            .turns_for_session(&fixture.id)
            .len(),
        2
    );
}

#[test]
fn verified_replay_cannot_replace_local_input_or_duplicate_a_submission() {
    let fixture = Fixture::new();
    let id = fixture.id.as_str();
    {
        let live = fixture.open();
        let mut guard = fixture.start(&live, "submitted", false);
        finish(&mut guard, "submitted", "完成");
        drop(guard);
        let mut messages = live.history_messages(id).unwrap().0;
        messages[0].content = "injected context".into();
        messages[0].images.clear();
        let mut old = messages[0].clone();
        old.event_id = "unverified".to_owned();
        old.content = "早期记录".to_owned();
        messages.insert(0, old);
        for _ in 0..2 {
            assert!(
                live.begin_history_load(id, "offline-provider", "workspace", true)
                    .unwrap()
            );
            live.finish_projected_history_load(
                id,
                crate::agent_runtime::input_replay::ProjectedHistory {
                    messages: messages.clone(),
                    steering_boundaries: Default::default(),
                    unverified_input_position_ids: Default::default(),
                    matched_input_turn_ids: BTreeSet::from(["submitted".to_owned()]),
                    verified_event_ids: BTreeSet::from([
                        "user:submitted".to_owned(),
                        "assistant:submitted".to_owned(),
                    ]),
                    tool_observations: vec![],
                },
            )
            .unwrap();
        }
    }
    let live = fixture.open();
    let (messages, _) = live.history_messages(id).unwrap();
    assert_eq!(messages.len(), 3);
    assert_eq!(messages[0].content, "早期记录");
    assert_eq!(messages[1].content, "  原话 😀\n下一行  ");
    assert_eq!(messages[1].images, input("").images);
    assert_eq!(messages[2].content, "完成");
}

#[test]
fn confirmed_steering_checkpoints_the_exact_output_boundary_with_the_receipt() {
    let fixture = Fixture::new();
    let id = &fixture.id;
    let message_id = TurnId::from("supplement".to_owned());
    {
        let live = fixture.open();
        let mut guard = fixture.start(&live, "initial", false);
        progress(&live, id, "a");
        progress(&live, id, "a🧭b");
        {
            let mut owner = live.lock_session(id).unwrap();
            let mut next = owner.clone();
            next.enqueue_message(id, message_id.clone(), input("还有一个条件"))
                .unwrap();
            next.claim_steering_message(id, &message_id, 0, guard.turn_id())
                .unwrap();
            owner.persist(next).unwrap();
        }
        live.settle_steering_delivery(
            id,
            &message_id,
            guard.turn_id(),
            sdable_core::session::SteeringSettlement::Injected,
            None,
        )
        .unwrap();
        guard.mark_terminal_persisted_for_test();
    }
    let cold = fixture.open();
    let page = cold.history_page(id.as_str(), None, 50).unwrap();
    assert_eq!(page.messages.len(), 3);
    assert_eq!(page.messages[1].content, "a🧭b");
    assert_eq!(page.messages[2].content, "还有一个条件");
    assert_eq!(page.steering_boundaries.len(), 1);
    assert_eq!(page.steering_boundaries[0].parts[0].text_offset_utf16, 4);
    assert_eq!(
        page.steering_boundaries[0].assistant_event_id,
        "assistant:initial"
    );
    assert_eq!(
        cold.read_session(id).unwrap().turns_for_session(id).len(),
        1
    );
}

#[test]
fn stopped_turn_is_distinct_from_connection_loss_and_its_correction_replaces_both_messages() {
    let fixture = Fixture::new();
    let id = &fixture.id;
    {
        let live = fixture.open();
        let mut guard = fixture.start(&live, "first", false);
        let interrupted = guard
            .settle(SessionTurnSettlement::Interrupted(TurnOutputSettlement {
                assistant_event_id: "assistant:first".into(),
                assistant_message: "停止前".into(),
                parts: vec![super::super::tests::stream_part(0, "停止前")],
                provider_turn_id: Some("stopped".into()),
                provider_turns: vec![],
                correction: None,
            }))
            .unwrap();
        assert_eq!(interrupted.outcome, Some(AgentTurnOutcome::Interrupted));
    }
    {
        let live = fixture.open();
        let first = live.history_page(id.as_str(), None, 50).unwrap();
        assert!(first.messages[1].interrupted);
        let target = live
            .read_session(id)
            .unwrap()
            .correction_target(id, "user:first")
            .unwrap();
        let (cancel, _) = mpsc::channel();
        let mut guard = live
            .register_turn(
                "work:edit".into(),
                fixture.project.clone(),
                id.clone(),
                "model".into(),
                None,
                None,
                None,
                TurnId::from("edit".to_string()),
                "fingerprint:edit".into(),
                "assistant:edit".into(),
                cancel,
            )
            .unwrap();
        guard.mark_running().unwrap();
        live.mark_session_turn_dispatched(id.as_str()).unwrap();
        progress(&live, id, "新");
        guard
            .settle(SessionTurnSettlement::Completed(TurnOutputSettlement {
                assistant_event_id: "assistant:edit".into(),
                assistant_message: "新回复".into(),
                parts: vec![super::super::tests::stream_part(0, "新回复")],
                provider_turn_id: Some("corrected".into()),
                provider_turns: vec![],
                correction: Some(TurnCorrectionSettlement {
                    target,
                    user_event_id: "user:edit".into(),
                    content: "修改后".into(),
                }),
            }))
            .unwrap();
        let page = live.history_page(id.as_str(), None, 50).unwrap();
        assert_eq!(page.messages.len(), 2);
        assert_eq!(page.messages[0].event_id, "user:edit");
    }
    let cold = fixture.open();
    let page = cold.history_page(id.as_str(), None, 50).unwrap();
    assert_eq!(page.messages.len(), 2);
    assert_eq!(page.messages[0].content, "修改后");
    assert_eq!(
        page.messages[0].replaces_event_id.as_deref(),
        Some("user:first")
    );
    assert_eq!(page.messages[1].content, "新回复");
    assert_eq!(
        page.messages[1].replaces_event_id.as_deref(),
        Some("assistant:first")
    );
    assert_eq!(
        page.messages[1].parts[0].status,
        SessionMessagePartStatus::Complete
    );
}

#[test]
fn exploration_branch_reopens_and_takes_first_message_without_reusing_source_binding() {
    use sdable_core::session::{ExplorationAction, ExplorationQuery, SessionReadScope};
    let fixture = Fixture::base(true);
    let child = {
        let c = fixture.open();
        let mut guard = fixture.start(&c, "original", false);
        finish(&mut guard, "original", "保留这段");
        drop(guard);
        let scope = SessionReadScope::Admission {
            command: "explore:from-chat".into(),
            requester: Some(fixture.id.clone()),
        };
        let open = || {
            c.with_scope_owned(&fixture.project, &scope, |current| {
                let mut next = (**current).clone();
                let id = next
                    .stage_exploration(
                        &fixture.project,
                        Some(fixture.id.clone()),
                        "from-chat",
                        false,
                        ExplorationAction::Create {
                            title: "新方向".into(),
                            profile: None,
                            attach: false,
                            idea: None,
                        },
                    )
                    .unwrap();
                current.persist(next)?;
                Ok(SessionId::from(id))
            })
            .unwrap()
        };
        let child = open();
        assert_eq!(open(), child);
        assert_eq!(c.session_owner(&child).unwrap(), fixture.project);
        let index = c
            .read_exploration(&fixture.project, ExplorationQuery::Index)
            .unwrap();
        assert_eq!(index["links"][0]["session"], child.as_str());
        let mut next = fixture.start(&c, "later", false);
        finish(&mut next, "later", "后文");
        child
    };
    let f = Fixture {
        root: fixture.root,
        project: fixture.project,
        id: child,
    };
    {
        let c = f.open();
        let session = c.read_session(&f.id).unwrap().session(&f.id).unwrap();
        assert!(session.provider_binding().is_none());
        let experience = c.read_experience(&session).unwrap().unwrap();
        assert_eq!(experience.context["inherited"]["messageCount"], 2);
        assert!(!experience.context.to_string().contains("后文"));
        let page = c.history_page(f.id.as_str(), None, 20).unwrap();
        assert_eq!(page.messages.len(), 2);
        assert_eq!(page.messages[1].content, "保留这段");
        let mut next = f.start(&c, "independent", false);
        finish(&mut next, "independent", "独立回答");
    }
    let c = f.open();
    let page = c.history_page(f.id.as_str(), None, 20).unwrap();
    assert_eq!(page.messages.len(), 4);
    assert_eq!(page.messages[3].content, "独立回答");
}
#[test]
fn ideas_survive_real_turn_admission_observation_and_reopen() {
    use sdable_core::session::{
        IdeaAction, IdeaQuery, IdeaQueueState, IdeaWriter, SessionReadScope,
    };
    use serde_json::json;
    let f = Fixture::base(true);
    {
        let controller = f.open();
        let commit =
            |key: &str, writer: IdeaWriter, source: Option<SessionId>, actions: Vec<IdeaAction>| {
                let scope = SessionReadScope::Admission {
                    command: format!("ideas:{key}"),
                    requester: source.clone(),
                };
                controller
                    .with_scope_owned(&f.project, &scope, |owner| {
                        let mut next = (**owner).clone();
                        for (i, action) in actions.into_iter().enumerate() {
                            next.stage_ideas(
                                &f.project,
                                source.clone(),
                                &format!("{key}:{i}"),
                                writer,
                                action,
                            )
                            .unwrap();
                        }
                        owner.persist(next)
                    })
                    .unwrap()
            };
        commit(
            "cfg",
            IdeaWriter::Human,
            None,
            vec![IdeaAction::SyncQueue(IdeaQueueState {
                generation: "run".into(),
                needs_review: true,
            })],
        );
        let mut turn = f.start(&controller, "ideas", false);
        progress(&controller, &f.id, "临时输出");
        let pending = |review| {
            controller
                .read_ideas(
                    &f.project,
                    IdeaQuery::Batch {
                        session: f.id.clone(),
                        review,
                    },
                )
                .unwrap()
        };
        let initial = pending(false);
        assert_eq!(initial["messages"].as_array().unwrap().len(), 1);
        assert_eq!(initial["messages"][0]["event"], "user:ideas");
        finish(&mut turn, "ideas", "下周试一版侧栏");
        drop(turn);
        let input = pending(false);
        let answer = &input["messages"][1];
        assert_eq!(answer["text"], "下周试一版侧栏");
        assert_eq!(answer["speaker"], "agent");
        let events: Vec<(String, i64)> = serde_json::from_value(input["covered"].clone()).unwrap();
        commit(
            "observe",
            IdeaWriter::Observer,
            Some(f.id.clone()),
            vec![
                serde_json::from_value(
                    json!({"kind":"capture","points":[{"body":"暂定下周试一版侧栏","sources":[{
                        "event":answer["event"],"revision":answer["revision"],"quote":"试一版侧栏"
                    }]}]}),
                )
                .unwrap(),
                IdeaAction::Settle {
                    generation: "run".into(),
                    events: events.clone(),
                    failed: false,
                },
            ],
        );
        assert_eq!(pending(false)["messages"], json!([]));
        assert_eq!(pending(true)["messages"], input["messages"]);
        commit(
            "delivery",
            IdeaWriter::Agent,
            Some(f.id.clone()),
            vec![IdeaAction::Review {
                generation: "old".into(),
                events: events.clone(),
            }],
        );
        assert_eq!(pending(true)["messages"], input["messages"]);
        commit(
            "current-delivery",
            IdeaWriter::Agent,
            Some(f.id.clone()),
            vec![IdeaAction::Review {
                generation: "run".into(),
                events,
            }],
        );
        assert_eq!(pending(true)["messages"], json!([]));
    }
    let c = f.open();
    let data = c
        .read_ideas(
            &f.project,
            IdeaQuery::Library {
                session: Some(f.id.clone()),
                agent: true,
                search: "侧栏".into(),
            },
        )
        .unwrap();
    assert_eq!(data["points"][0]["body"], "暂定下周试一版侧栏");
    assert_eq!(data["discrete"][0], data["points"][0]["id"]);
}

#[test]
#[ignore = "requires a checkpointed test project database with at least four local history entries"]
fn offline_project_copy_reopens_and_recovers_overlapping_windows_without_a_driver() {
    let fixture = Fixture {
        root: tempfile::tempdir().unwrap(),
        project: ProjectId::from(std::env::var("SDABLE_TEST_PROJECT_ID").unwrap()),
        id: SessionId::from(std::env::var("SDABLE_TEST_SESSION_ID").unwrap()),
    };
    std::fs::copy(
        std::env::var("SDABLE_TEST_PROJECT_COPY").unwrap(),
        fixture.root.path().join("project.sqlite3"),
    )
    .unwrap();
    let id = fixture.id.as_str();
    let local = fixture.open();
    let latest = local.history_page(id, None, 2).unwrap();
    let cursor = latest.before_cursor.as_deref().unwrap();
    assert!(
        !local
            .history_read_required(id, Some(cursor), false)
            .unwrap()
    );
    let earlier = local.history_page(id, Some(cursor), 2).unwrap();
    let original = earlier
        .messages
        .iter()
        .chain(&latest.messages)
        .map(|m| {
            local
                .history
                .cached_event(id, &m.event_id)
                .unwrap()
                .unwrap()
        })
        .collect::<Vec<_>>();
    let turns = local
        .read_session(&fixture.id)
        .unwrap()
        .turns_for_session(&fixture.id)
        .len();
    let recover = |controller: &SessionController, events: &[SessionEvent], gap: bool| {
        let mut owner = controller.lock_session(&fixture.id).unwrap();
        let mut next = owner.clone();
        next.stage_recovered_history(
            &fixture.id,
            events.iter().cloned().map(HistoryEntry::new).collect(),
            gap,
        )
        .unwrap();
        owner.persist(next).unwrap();
    };
    assert_eq!(local.runtime.owners.spawned_processes(), 0);
    recover(&local, &[], true);
    drop(local);
    for round in 0..2 {
        let path = fixture.root.path().join("project.sqlite3");
        let db = rusqlite::Connection::open(&path).unwrap();
        let missing = &original[2].event_id;
        assert_eq!(
            db.execute(
                "DELETE FROM session_history WHERE session_id=?1 AND event_id=?2",
                rusqlite::params![id, missing]
            )
            .unwrap(),
            1
        );
        drop(db);
        let cold = fixture.open();
        assert!(!cold.history_read_required(id, None, false).unwrap());
        assert!(matches!(
            cold.history_page(id, None, 4).unwrap().history,
            crate::AgentHistoryStatus::Partial
        ));
        assert!(cold.history.cached_event(id, missing).unwrap().is_none());
        assert!(cold.runtime.acp.lock().unwrap().is_empty());
        recover(&cold, &original[1..], true);
        recover(&cold, &original[..3], false);
        assert_eq!(cold.runtime.owners.spawned_processes(), 0);
        drop(cold);
        let reopened = fixture.open();
        let page = reopened.history_page(id, None, 4).unwrap();
        assert!(matches!(page.history, crate::AgentHistoryStatus::Loaded));
        assert_eq!(page.messages.len(), 4);
        for (item, expected) in page.messages.iter().zip(&original) {
            assert_eq!(item.event_id, expected.event_id);
            assert_eq!(
                reopened
                    .history
                    .cached_event(id, &item.event_id)
                    .unwrap()
                    .unwrap()
                    .content,
                expected.content
            );
        }
        assert_eq!(
            reopened
                .read_session(&fixture.id)
                .unwrap()
                .turns_for_session(&fixture.id)
                .len(),
            turns
        );
        assert!(reopened.runtime.acp.lock().unwrap().is_empty());
        assert_eq!(reopened.runtime.owners.spawned_processes(), 0);
        if round == 0 {
            recover(&reopened, &[], true);
        }
    }
}
