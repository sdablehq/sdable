use super::*;

pub(super) struct Independent {
    session: AgentSession,
    pid: u32,
}

fn snapshot(
    app: &tauri::AppHandle,
    change: &ChangeRecord,
    session: &AgentSession,
    established: bool,
) -> Value {
    let project = change.project_id.as_str().to_owned();
    let rail =
        tauri::async_runtime::block_on(crate::commands::project_surface::get_session_rail_changes(
            app.clone(),
            project.clone(),
            None,
        ))
        .unwrap();
    let navigation = established.then(|| {
        tauri::async_runtime::block_on(
            crate::commands::project_surface::get_session_navigation_projection(
                app.clone(),
                project.clone(),
                session.id.as_str().into(),
            ),
        )
        .unwrap()
    });
    let history =
        tauri::async_runtime::block_on(crate::commands::work_round::get_work_round_projection(
            app.clone(),
            project.clone(),
            change.id.as_str().into(),
            None,
        ))
        .unwrap();
    let page =
        tauri::async_runtime::block_on(crate::commands::project_surface::get_project_session_page(
            app.clone(),
            project.clone(),
            None,
        ))
        .unwrap();
    let turns = crate::commands::session_context::list_agent_turns(
        app.state::<RegistryState>(),
        session.id.as_str().into(),
    )
    .unwrap();
    let control =
        tauri::async_runtime::block_on(crate::commands::work_round::get_work_round_control(
            app.clone(),
            project,
            change.id.as_str().into(),
        ))
        .unwrap();
    let realtime = established.then(|| {
        tauri::async_runtime::block_on(
            crate::commands::session_realtime::read_session_realtime_snapshot(
                app.state::<RegistryState>(),
                change.project_id.as_str().into(),
                Some(session.id.as_str().into()),
                None,
                None,
            ),
        )
        .unwrap()
    });
    json!({"railRaw":serde_json::to_string(&rail).unwrap(),"navigationRaw":navigation.map(|value|serde_json::to_string(&value).unwrap()),"historyRaw":serde_json::to_string(&history).unwrap(),"projectPageRaw":serde_json::to_string(&page).unwrap(),"turnsRaw":serde_json::to_string(&turns).unwrap(),"realtimeRaw":realtime.map(|value|serde_json::to_string(&value).unwrap()),"control":control})
}

pub(super) fn observe(
    app: &tauri::AppHandle,
    root: &Path,
    node: &Path,
    fixture: &Fixture,
    change: &ChangeRecord,
    repository: &Path,
) -> Independent {
    let state = app.state::<RegistryState>();
    let before_rounds = rounds(fixture, change);
    let session = tauri::async_runtime::block_on(
        crate::commands::intent_agent_session::ensure_intent_agent_session(
            app.state::<RegistryState>(),
            change.project_id.as_str().into(),
            sdable_core::session::SessionSpace::Changes,
            Some(sdable_core::session::SessionSubject::Change {
                change_id: change.id.clone(),
            }),
            None,
            sdable_core::session::AgentTrigger::ChangeNewSession,
            None,
            None,
            None,
            None,
            "independent-discussion:create".into(),
        ),
    )
    .unwrap()
    .session;
    let workspace = state
        .git
        .execute_sync(|git| {
            crate::commands::verified_change_workspace(git, &fixture.project.source_path, change)
        })
        .unwrap()
        .path;
    let peer = format!("independent-{}", session.id.as_str());
    let mut current = state.sessions.lock_session(&session.id).unwrap();
    let mut next = current.clone();
    next.record_provider_session(
        &session.id,
        peer.clone(),
        workspace.to_string_lossy().into_owned(),
    )
    .unwrap();
    current.persist(next).unwrap();
    drop(current);
    let before = snapshot(app, change, &session, false);
    assert_eq!(before["control"]["playing"], false);
    assert_eq!(before["control"]["reason"], "humanPaused");
    let admission = tauri::async_runtime::block_on(
        crate::commands::session_message_queue::enqueue_session_message(
            app.clone(),
            session.id.as_str().into(),
            "independent-human-turn".into(),
            None,
            QueuedMessageInput {
                image_offsets: Vec::new(),
                intent_snapshot: None,
                model: MODEL.into(),
                reasoning_effort: None,
                service_tier: None,
                content: "independent-active-turn-marker".into(),
                images: vec![],
                output_locale: "zh-CN".into(),
                permission_mode: "requestApproval".into(),
            },
        ),
    )
    .unwrap();
    wait_until(app, || {
        traffic(root)
            .iter()
            .any(|v| v["kind"] == "prompt" && v["sessionId"] == peer)
    });
    assert!(state.sessions.has_active_turn(session.id.as_str()));
    let after = snapshot(app, change, &session, true);
    let nav: Value = serde_json::from_str(after["navigationRaw"].as_str().unwrap()).unwrap();
    assert_eq!(nav["session"]["id"], session.id.as_str());
    assert!(nav["workRound"].is_null());
    assert_eq!(nav["activeTurn"], true);
    assert_eq!(before["control"], after["control"]);
    assert_eq!(before["historyRaw"], after["historyRaw"]);
    assert_eq!(before_rounds, rounds(fixture, change));
    let rail_before: Value = serde_json::from_str(before["railRaw"].as_str().unwrap()).unwrap();
    let rail_after: Value = serde_json::from_str(after["railRaw"].as_str().unwrap()).unwrap();
    let primary = |rail: &Value| {
        rail["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|v| v["change"]["id"] == change.id.as_str())
            .unwrap()["workRound"]
            .clone()
    };
    assert_eq!(primary(&rail_before), primary(&rail_after));
    assert_eq!(
        rail_after["sessions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|v| v["session"]["id"] == session.id.as_str())
            .unwrap()["activeTurn"],
        true
    );
    let db = rusqlite::Connection::open(&fixture.database).unwrap();
    let turn:Value=db.query_row("SELECT status,outcome,finished_at_ms FROM turns WHERE id=?1",["independent-human-turn"],|row|Ok(json!({"status":row.get::<_,String>(0)?,"outcome":row.get::<_,Option<String>>(1)?,"finishedAtMs":row.get::<_,Option<i64>>(2)?}))).unwrap();
    assert!(turn["finishedAtMs"].is_null() && turn["outcome"].is_null());
    let capture = json!({"projectId":change.project_id,"changeId":change.id,"changeTitle":change.title,"ordinary":nav["session"],"before":before,"after":after,"turn":turn,"roundRecordsBefore":before_rounds,"roundRecordsAfter":rounds(fixture,change),"admission":admission,"originalPrompt":traffic(root).into_iter().find(|v|v["kind"]=="prompt" && v["sessionId"]==peer).unwrap(),"boundaries":{"transport":"immutable original production response snapshot replay via VITE JSON","providerBinding":"controlled fixture","realEnqueueAndAcpPrompt":true,"nativeWindow":false,"mainRound":"Human playback paused; existing worker Turn remains in flight, as pause does not cancel it"}});
    let raw = serde_json::to_string(&capture).unwrap();
    let retained = tempfile::Builder::new()
        .prefix("sdable-stop-history-independent-")
        .tempdir()
        .unwrap()
        .keep();
    let path = retained.join("independent-capture.json");
    fs::write(&path, &raw).unwrap();
    print_record(
        "independentProductionCapture",
        json!({"path":path,"original":capture}),
    );
    let status = tauri::async_runtime::block_on(async {
        let mut browser = tokio::process::Command::new(node)
            .current_dir(repository)
            .args([
                "quality/node_modules/vitest/vitest.mjs",
                "run",
                "--config",
                "quality/vitest.config.ts",
                "--project",
                "quality-browser",
                "work-round-independent.browser.vitest.test.tsx",
            ])
            .env("VITE_INDEPENDENT_SNAPSHOT", raw)
            .spawn()
            .unwrap();
        match tokio::time::timeout(Duration::from_secs(120), browser.wait()).await {
            Ok(status) => status.unwrap(),
            Err(_) => {
                browser.kill().await.unwrap();
                panic!("independent browser exceeded 120s");
            }
        }
    });
    print_record(
        "independentBrowserExit",
        json!({"exitCode":status.code(),"success":status.success()}),
    );
    assert!(status.success());
    assert_eq!(before_rounds, rounds(fixture, change));
    assert!(state.sessions.has_active_turn(session.id.as_str()));
    print_record(
        "independentReadOnlyReread",
        json!({"roundRecordsUnchanged":true,"ordinaryStillActive":true,"control":after["control"],"sessionId":session.id}),
    );
    Independent {
        session,
        pid: pid(root, &peer),
    }
}

impl Independent {
    pub(super) fn assert_stopped(&self, app: &tauri::AppHandle) {
        wait_until(app, || !alive(self.pid));
        assert!(
            !app.state::<RegistryState>()
                .sessions
                .has_active_turn(self.session.id.as_str())
        );
        print_record(
            "independentTargetStop",
            json!({"sessionId":self.session.id,"pid":self.pid,"alive":false,"activeTurn":false}),
        );
    }
}
