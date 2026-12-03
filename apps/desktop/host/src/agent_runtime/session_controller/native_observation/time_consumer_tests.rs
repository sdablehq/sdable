#![cfg(test)]
use super::*;
use crate::agent_runtime::{
    acp_history_replay::ReplayMessages,
    connection_capabilities::ConnectionCapabilities,
    providers::{AcpProviderId, codex_native_facts::LiveNativeFacts},
    session_controller::user_input::tests::fixture,
};
use sdable_core::session::{AgentTurnOutcome, TurnAnchorCommand, TurnId, TurnLifecycleCommand};

const PROVIDER: &str = "provider-session";
const REQUEST: &str = "time-consumer-prompt";

struct Observations {
    snapshot: AgentTurnSnapshot,
    native: LiveNativeFacts,
    capabilities: ConnectionCapabilities,
    updates: Vec<Value>,
    deltas: Vec<crate::AgentMessageUpdatePayload>,
}

impl Observations {
    fn new() -> Self {
        Self {
            snapshot: AgentTurnSnapshot::default(),
            native: LiveNativeFacts::new(PROVIDER, REQUEST),
            capabilities: ConnectionCapabilities::negotiate(
                &json!({"agentInfo":{"version":"controlled-input"},
                    "agentCapabilities":{"_meta":{"sdable.com/native-facts":{"version":1}}}}),
                crate::agent_runtime::provider_definition(AcpProviderId::Codex),
            ),
            updates: Vec::new(),
            deltas: Vec::new(),
        }
    }

    fn publish(&mut self, controller: &SessionController, session: &SessionId, update: Value) {
        let notification = json!({"method":"session/update", "params":{
            "sessionId":PROVIDER,"update":update}});
        let mut effect =
            crate::agent_runtime::acp_updates::apply_acp_session_update_with_capabilities(
                &mut self.snapshot,
                &notification,
                AcpProviderId::Codex,
                &mut self.capabilities,
            )
            .unwrap();
        effect.native_changed |= self
            .native
            .apply(&mut self.snapshot, &notification, &mut self.capabilities)
            .unwrap();
        self.deltas.extend(
            controller
                .update_stream(session.as_str(), &self.snapshot, effect)
                .unwrap(),
        );
        self.updates.push(notification);
    }

    fn clock(&mut self, controller: &SessionController, session: &SessionId, native: Value) {
        self.publish(
            controller,
            session,
            json!({"sessionUpdate":"session_info_update",
            "_meta":{"sdable.com/native-facts":{"version":1,"sessionId":PROVIDER,
                "requestId":REQUEST,"binding":true,"turn":native}}}),
        );
    }

    fn output(&mut self, controller: &SessionController, session: &SessionId, native_id: &str) {
        for (item, text, phase) in [
            ("commentary", "Checking the observed clock.", "commentary"),
            ("final", "Persisted time consumer answer.", "finalAnswer"),
        ] {
            self.publish(
                controller,
                session,
                json!({"sessionUpdate":"agent_message_chunk",
                "messageId":format!("{native_id}-{item}"),"content":{"type":"text","text":text},
                "_meta":{"sdable":{"messagePhase":{"version":1,"value":phase}},
                    "sdable.com/native-facts":{"version":1,"sessionId":PROVIDER,
                        "requestId":REQUEST,"turn":{"id":native_id},
                        "itemId":format!("{native_id}-{item}")}}}),
            );
        }
    }

    fn replay(&self) -> Vec<crate::agent_runtime::ReplayedMessage> {
        let mut replay = ReplayMessages::default();
        for update in &self.updates {
            replay.update(update, AcpProviderId::Codex).unwrap();
        }
        replay.finish().unwrap()
    }
}

fn consumer(controller: &SessionController, session: &SessionId) -> Value {
    let store = controller.read_session(session).unwrap();
    let (messages, history) = controller.history_messages(session.as_str()).unwrap();
    json!({"session":store.session(session).unwrap(),
        "turns":store.turns_for_session(session),"messages":messages,"history":history})
}

fn settle(guard: &mut SessionTurnGuard, outcome: AgentTurnOutcome) {
    let turn = guard.turn_id().clone();
    let command = match outcome {
        AgentTurnOutcome::Completed => TurnLifecycleCommand::Completed {
            turn_id: turn.clone(),
            provider_turn_id: None,
            finished_at_ms: now_ms(),
            anchor: Some(TurnAnchorCommand::SettleAssistant {
                interrupted: false,
                provider_turn_id: None,
                replaces_event_id: None,
            }),
        },
        AgentTurnOutcome::Failed => TurnLifecycleCommand::Failed {
            turn_id: turn.clone(),
            diagnostic: "Controlled failed result".into(),
            finished_at_ms: now_ms(),
            anchor: Some(TurnAnchorCommand::SettleAssistant {
                interrupted: true,
                provider_turn_id: None,
                replaces_event_id: None,
            }),
        },
        AgentTurnOutcome::Interrupted => TurnLifecycleCommand::Interrupted {
            turn_id: turn.clone(),
            provider_turn_id: None,
            diagnostic: None,
            finished_at_ms: now_ms(),
            anchor: Some(TurnAnchorCommand::SettleAssistant {
                interrupted: true,
                provider_turn_id: None,
                replaces_event_id: None,
            }),
        },
        AgentTurnOutcome::Unknown => TurnLifecycleCommand::Unknown {
            turn_id: turn.clone(),
            diagnostic: "Controlled unknown result".into(),
            finished_at_ms: now_ms(),
            anchor: Some(TurnAnchorCommand::SettleAssistant {
                interrupted: true,
                provider_turn_id: None,
                replaces_event_id: None,
            }),
        },
    };
    guard
        .controller
        .with_turn_owned(&turn, |owner| {
            let mut next = owner.clone();
            guard.controller.turn_authority.apply(&mut next, command)?;
            owner.persist(next)
        })
        .unwrap();
    guard.mark_terminal_persisted_for_test();
}

fn cold_controller(directory: &tempfile::TempDir) -> SessionController {
    let controller = SessionController::new();
    controller
        .register(
            &ProjectId::from("project:input".to_owned()),
            directory.path().join("sessions.sqlite3"),
        )
        .unwrap();
    controller
}

fn install_page(
    controller: &SessionController,
    session: &SessionId,
    observations: &Observations,
    cursor: Option<&str>,
    next_cursor: Option<&str>,
) -> crate::AgentEventPage {
    let request = controller
        .begin_native_history_page(session.as_str(), PROVIDER, "/work", cursor, 10, true)
        .unwrap()
        .unwrap();
    controller
        .finish_native_history_page(
            session.as_str(),
            crate::agent_runtime::AgentNativeHistoryPage {
                request,
                messages: observations.replay(),
                native_tool_bindings: Vec::new(),
                next_cursor: next_cursor.map(str::to_owned),
                backwards_cursor: None,
                has_earlier: next_cursor.is_some(),
                range_complete: next_cursor.is_none(),
            },
        )
        .unwrap();
    controller
        .history_page(session.as_str(), cursor, 10)
        .unwrap()
}

#[test]
fn persisted_native_time_and_core_outcomes_export_actual_cold_consumer_material() {
    let observed_at_ms = now_ms();
    let mut cases = Vec::new();
    for (label, outcome, time_mode, day_offset) in [
        ("completed", AgentTurnOutcome::Completed, "full", 0),
        ("failed", AgentTurnOutcome::Failed, "full", 86_400_000),
        ("interrupted", AgentTurnOutcome::Interrupted, "full", 0),
        ("unknown", AgentTurnOutcome::Unknown, "full", 0),
        ("missing", AgentTurnOutcome::Completed, "missing", 0),
        (
            "durationOnly",
            AgentTurnOutcome::Completed,
            "durationOnly",
            0,
        ),
        ("startOnly", AgentTurnOutcome::Completed, "startOnly", 0),
        ("endpoints", AgentTurnOutcome::Completed, "endpoints", 0),
    ] {
        let (directory, controller, mut guard, session) = fixture();
        guard.mark_running().unwrap();
        controller
            .bind_opened_provider_session(session.as_str(), PROVIDER, Path::new("/work"))
            .unwrap();
        let native_id = format!("native-{label}");
        let start = observed_at_ms - 90_000 - day_offset;
        let mut source = Observations::new();
        let initial = if matches!(time_mode, "full" | "startOnly" | "endpoints") {
            json!({"id":native_id,"startedAtMs":start})
        } else {
            json!({"id":native_id})
        };
        source.clock(&controller, &session, initial);
        let before_output = consumer(&controller, &session);
        source.output(&controller, &session, &native_id);
        let running = consumer(&controller, &session);
        let native = match time_mode {
            "full" => json!({"id":native_id,"startedAtMs":start,
                "completedAtMs":start+70_000,"durationMs":65_000}),
            "durationOnly" => json!({"id":native_id,"durationMs":65_000}),
            "endpoints" => json!({"id":native_id,"startedAtMs":start,"completedAtMs":start+70_000}),
            "startOnly" => json!({"id":native_id,"startedAtMs":start}),
            _ => json!({"id":native_id}),
        };
        source.clock(&controller, &session, native.clone());
        let native_finished_core_running = consumer(&controller, &session);
        assert!(
            !controller
                .read_session(&session)
                .unwrap()
                .turn(guard.turn_id())
                .unwrap()
                .status
                .is_terminal()
        );
        settle(&mut guard, outcome);
        let committed = controller
            .read_session(&session)
            .unwrap()
            .turn(guard.turn_id())
            .unwrap();
        assert_eq!(committed.outcome, Some(outcome));
        assert_eq!(committed.provider_turns, source.snapshot.provider_turns);
        drop(guard);
        drop(controller);
        let cold = cold_controller(&directory);
        let cold_turn = cold
            .read_session(&session)
            .unwrap()
            .turn(&committed.id)
            .unwrap();
        assert_eq!(cold_turn, committed);
        let before_replay = serde_json::to_value(cold.read_session(&session).unwrap()).unwrap();
        let page = install_page(&cold, &session, &source, None, None);
        assert_eq!(page.messages.len(), 1);
        assert_eq!(page.messages[0].event_id, committed.event_id);
        let after = consumer(&cold, &session);
        assert_eq!(
            after["turns"][0]["outcome"],
            serde_json::to_value(outcome).unwrap()
        );
        assert_eq!(
            serde_json::to_value(cold.read_session(&session).unwrap()).unwrap(),
            before_replay
        );
        cases.push(
            json!({"label":label,"nativeInput":native,"updates":source.updates,
            "beforeOutput":before_output,"running":running,
            "nativeFinishedCoreRunning":native_finished_core_running,
            "cold":after,"page":page}),
        );
        println!(
            "time consumer {label}: native observation persisted; Core outcome={outcome:?}; new Controller read and native page preserved the same Turn"
        );
    }
    let multi_turn = multiple_turn_pages(observed_at_ms);
    let output = json!({"observedAtMs":observed_at_ms,
        "provenance":{"core":"registered Turn, Session-owned terminal commit, new Controller read_session",
            "nativeTime":"controlled versioned ACP facts through LiveNativeFacts and update_stream",
            "body":"ReplayMessages and finish_native_history_page from controlled ACP updates",
            "limits":"same-process controller cold read; no real Provider, process restart, native window or command-level settlement"},
        "cases":cases,"multiTurn":multi_turn});
    if let Some(path) = std::env::var_os("SDABLE_TIME_CONSUMER_EXPORT") {
        let path = PathBuf::from(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, serde_json::to_vec_pretty(&output).unwrap()).unwrap();
        println!("time consumer export: {}", path.display());
    }
}

fn multiple_turn_pages(observed_at_ms: u64) -> Value {
    let (directory, controller, first_guard, session) = fixture();
    let mut pending_guard = Some(first_guard);
    let mut sources = Vec::new();
    for index in 0..2 {
        let mut guard = pending_guard.take().unwrap();
        guard.mark_running().unwrap();
        controller
            .bind_opened_provider_session(session.as_str(), PROVIDER, Path::new("/work"))
            .unwrap();
        let mut source = Observations::new();
        let native_id = format!("native-multi-{index}");
        let start = observed_at_ms - (2 - index) * 86_400_000;
        source.clock(
            &controller,
            &session,
            json!({"id":native_id,"startedAtMs":start}),
        );
        source.output(&controller, &session, &native_id);
        source.clock(
            &controller,
            &session,
            json!({"id":native_id,
            "completedAtMs":start+70_000,"durationMs":(index+1)*60_000}),
        );
        settle(&mut guard, AgentTurnOutcome::Completed);
        sources.push(source);
        drop(guard);
        if index == 0 {
            pending_guard = Some(admit_next(&controller, &session, 1));
        }
    }
    drop(controller);
    let cold = Arc::new(cold_controller(&directory));
    let latest_page = install_page(&cold, &session, &sources[1], None, Some("older"));
    let first_window = consumer(&cold, &session);
    let older_page = install_page(&cold, &session, &sources[0], Some("older"), None);
    let expanded_window = consumer(&cold, &session);
    assert_eq!(expanded_window["messages"].as_array().unwrap().len(), 2);
    assert_eq!(expanded_window["turns"].as_array().unwrap().len(), 2);
    let guard = admit_next(&cold, &session, 2);
    guard.mark_running().unwrap();
    let with_new_running_turn = consumer(&cold, &session);
    assert_eq!(with_new_running_turn["turns"].as_array().unwrap().len(), 3);
    for old in expanded_window["turns"].as_array().unwrap() {
        assert!(
            with_new_running_turn["turns"]
                .as_array()
                .unwrap()
                .contains(old)
        );
    }
    println!(
        "time consumer multiTurn: two terminal SQL Turns, one actual running Turn, two native pages"
    );
    json!({"withNewRunningTurn":with_new_running_turn,"firstWindow":first_window,
        "expandedWindow":expanded_window,"latestPage":latest_page,"olderPage":older_page})
}

fn admit_next(
    controller: &Arc<SessionController>,
    session: &SessionId,
    index: usize,
) -> SessionTurnGuard {
    let (cancel, _) = mpsc::channel();
    controller
        .register_turn(
            format!("stream:multi:{index}"),
            ProjectId::from("project:input".to_owned()),
            session.clone(),
            "model".into(),
            None,
            None,
            None,
            TurnId::from(format!("turn:multi:{index}")),
            "fingerprint".into(),
            format!("assistant:multi:{index}"),
            cancel,
        )
        .unwrap()
}

#[test]
fn first_bound_native_start_publishes_once_before_body() {
    let (_directory, controller, guard, session) = fixture();
    guard.mark_running().unwrap();
    controller
        .bind_opened_provider_session(session.as_str(), PROVIDER, Path::new("/work"))
        .unwrap();
    let mut source = Observations::new();
    let start = now_ms() - 5000;
    let native = json!({"id":"native-live","startedAtMs":start});
    source.clock(&controller, &session, native.clone());
    assert_eq!(
        source.deltas.len(),
        1,
        "the first bound start must reach the open transcript"
    );
    let first = &source.deltas[0];
    assert_eq!(first.part_count, 0);
    assert_eq!(first.provider_turns[0].started_at_ms, Some(start));
    source.clock(&controller, &session, native);
    assert_eq!(source.deltas.len(), 1);
    source.output(&controller, &session, "native-live");
    let body = &source.deltas[1];
    assert_eq!(body.event_id, source.deltas[0].event_id);
    assert_eq!(body.revision, source.deltas[0].revision + 1);
    assert_eq!(
        body.parts[0].part.provider_turn_id.as_deref(),
        Some("native-live")
    );
    println!(
        "live-deltas {}",
        serde_json::to_value(&source.deltas).unwrap()
    );
}

#[test]
fn withdrawn_duration_clears_the_persisted_clock_before_the_live_update() {
    let (directory, controller, guard, session) = fixture();
    guard.mark_running().unwrap();
    controller
        .bind_opened_provider_session(session.as_str(), PROVIDER, Path::new("/work"))
        .unwrap();
    let mut snapshot = AgentTurnSnapshot::default();
    for duration in [Some(1234), None] {
        snapshot.provider_duration_ms = duration;
        let update = controller
            .update_stream(
                session.as_str(),
                &snapshot,
                AcpSessionUpdateEffect::ControlOnly.with_native_change(true),
            )
            .unwrap()
            .unwrap();
        assert_eq!(update.provider_duration_ms, duration);
        let store = controller.read_session(&session).unwrap();
        assert_eq!(
            store.turn(guard.turn_id()).unwrap().provider_duration_ms,
            duration
        );
    }
    let turn = guard.turn_id().clone();
    drop(guard);
    drop(controller);
    let store = cold_controller(&directory).read_session(&session).unwrap();
    assert_eq!(store.turn(&turn).unwrap().provider_duration_ms, None);
}
