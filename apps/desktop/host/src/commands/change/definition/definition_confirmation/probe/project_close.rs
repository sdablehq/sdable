use super::*;

pub(super) fn run() {
    run_probe(|app, root, _| verify_turn_journal(app, root));
}

fn verify_turn_journal(app: &tauri::AppHandle, root: &Path) {
    use sdable_core::action::{ActionActor, ActionJournal, ActionStatus};
    use std::sync::mpsc;
    let case_root = root.join("close-turn-journal");
    fs::create_dir_all(&case_root).unwrap();
    let state = app.state::<RegistryState>();
    let fixture = Fixture::new(&state, &case_root);
    let mut store = state.sessions.lock(&fixture.project.id).unwrap();
    let mut next = store.clone();
    let session = next
        .open_global_session(
            &fixture.project.id,
            sdable_core::session::SessionSpace::Changes,
            "unavailable-provider".into(),
            "journal".into(),
        )
        .unwrap();
    store.persist(next).unwrap();
    drop(store);
    let events = Arc::new(Mutex::new(Vec::<ActionExecution>::new()));
    let captured = Arc::clone(&events);
    let listener = app.listen_any("sdable-action-execution-progress", move |event| {
        if let Ok(action) = serde_json::from_str::<ActionExecution>(event.payload()) {
            captured.lock().unwrap().push(action);
        }
    });
    let mut dispatch = tauri::async_runtime::block_on(
        crate::control_plane::managed_execution::ManagedExecution::begin_turn(
            &state,
            fixture.project.id.clone(),
            session.id.as_str().to_owned(),
            ActionActor::Human,
            std::time::Duration::from_secs(30),
        ),
    )
    .unwrap();
    let action = dispatch.id().clone();
    let turn_id = TurnId::from("turn:close-journal".to_owned());
    let (cancel, _) = mpsc::channel();
    let mut turn = state
        .sessions
        .register_turn(
            "close-journal".into(),
            fixture.project.id.clone(),
            session.id.clone(),
            "model".into(),
            None,
            None,
            None,
            turn_id.clone(),
            "input".into(),
            "assistant:close-journal".into(),
            cancel,
        )
        .unwrap();
    dispatch
        .handoff_turn(|id| turn.bind_turn_receipt(id.as_str().to_owned()))
        .unwrap();
    state
        .execution_registry
        .lock()
        .unwrap()
        .closing_projects
        .insert(fixture.project.id.clone());
    turn.continuation().set_phase_for_test("Quiescing");
    state
        .sessions
        .with_scope_continuation_owned(
            &fixture.project.id,
            &sdable_core::session::SessionReadScope::Turn(turn_id.clone()),
            turn.continuation(),
            |store| {
                let mut next = store.clone();
                next.apply_turn_command_for_test(
                    sdable_core::session::TurnLifecycleCommand::Completed {
                        turn_id: turn_id.clone(),
                        provider_turn_id: None,
                        finished_at_ms: 3,
                        anchor: None,
                    },
                )
                .unwrap();
                store.persist(next).unwrap();
                Ok(())
            },
        )
        .unwrap();
    turn.mark_terminal_persisted_for_test();
    crate::commands::turn_action_receipts::finish_turn(&state, &turn, action.as_str());
    let journal_path =
        sdable_core::project_storage::ProjectDataPaths::for_project(&fixture.project)
            .unwrap()
            .action_journal
            .join("actions.jsonl");
    let journal = ActionJournal::read(&journal_path).unwrap();
    assert!(
        journal
            .iter()
            .any(|record| record.action_execution_id == action
                && record.status == ActionStatus::Completed)
    );
    assert!(
        events
            .lock()
            .unwrap()
            .iter()
            .any(|event| event.id == action && event.status == ActionStatus::Completed)
    );
    print_record(
        "project_close_turn_journal",
        json!({"journalCompleted":true,"eventCompleted":true}),
    );
    turn.continuation().set_phase_for_test("Inactive");
    drop(turn);
    drop(dispatch);
    app.unlisten(listener);
}
