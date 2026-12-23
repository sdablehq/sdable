use super::*;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::{Arc, Mutex, atomic::Ordering};
use std::time::{Duration, Instant};

pub(super) fn request(stream: &mut TcpStream) -> Option<Value> {
    stream.set_nonblocking(false).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    let mut bytes = Vec::new();
    let end = loop {
        let mut byte = [0];
        stream.read_exact(&mut byte).unwrap();
        bytes.push(byte[0]);
        if bytes.ends_with(b"\r\n\r\n") {
            break bytes.len();
        }
    };
    let headers = std::str::from_utf8(&bytes).unwrap();
    if headers.starts_with("OPTIONS ") {
        return None;
    }
    let length: usize = headers
        .lines()
        .find_map(|line| {
            let (key, value) = line.split_once(':')?;
            key.eq_ignore_ascii_case("content-length")
                .then(|| value.trim().parse().unwrap())
        })
        .unwrap();
    bytes.resize(end + length, 0);
    stream.read_exact(&mut bytes[end..]).unwrap();
    Some(serde_json::from_slice(&bytes[end..]).unwrap())
}

pub(super) fn respond(stream: &mut TcpStream, value: &Value) {
    let body = serde_json::to_vec(value).unwrap();
    write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Methods: POST, OPTIONS\r\nAccess-Control-Allow-Headers: content-type\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).unwrap();
    stream.write_all(&body).unwrap();
}

pub(super) fn read_command(app: &tauri::AppHandle, input: &Value) -> Value {
    if let Some(output) = detail::read(app, input) {
        return output;
    }
    let args = &input["args"];
    let project = || args["projectId"].as_str().unwrap().to_owned();
    match input["command"].as_str().unwrap() {
        "read_project_plan_entry" => tauri::async_runtime::block_on(
            crate::commands::definition_material_read::read_project_plan_entry(
                app.state::<RegistryState>(),
                project(),
                args["sessionId"].as_str().unwrap().into(),
            ),
        )
        .unwrap(),
        "get_change_summary_sync_revisions" => serde_json::to_value(
            crate::commands::change_query::get_change_summary_sync_revisions(
                app.clone(),
                serde_json::from_value(args["projectIds"].clone()).unwrap(),
            ),
        )
        .unwrap(),
        "list_agent_events" => serde_json::to_value(
            tauri::async_runtime::block_on(
                crate::commands::session_history_read::list_agent_events(
                    app.state::<RegistryState>(),
                    args["sessionId"].as_str().unwrap().into(),
                    args["beforeCursor"].as_str().map(str::to_owned),
                    args["limit"].as_u64().map(|n| n as usize),
                    args["retryHistory"].as_bool(),
                    args["restoreAgentHistory"].as_bool(),
                    args["includeDefinitionMaterials"].as_bool(),
                ),
            )
            .unwrap(),
        )
        .unwrap(),
        "read_definition_materials" => serde_json::to_value(
            tauri::async_runtime::block_on(
                crate::commands::definition_material_read::read_definition_materials(
                    app.state::<RegistryState>(),
                    args["sessionId"].as_str().unwrap().into(),
                ),
            )
            .unwrap(),
        )
        .unwrap(),
        "list_agent_turns" => serde_json::to_value(
            crate::commands::session_context::list_agent_turns(
                app.state::<RegistryState>(),
                args["sessionId"].as_str().unwrap().into(),
            )
            .unwrap(),
        )
        .unwrap(),
        "read_session_realtime_snapshot" => serde_json::to_value(
            tauri::async_runtime::block_on(
                crate::commands::session_realtime::read_session_realtime_snapshot(
                    app.state::<RegistryState>(),
                    project(),
                    args["sessionId"].as_str().map(str::to_owned),
                    args["changeId"].as_str().map(str::to_owned),
                    args.get("sessionIds")
                        .filter(|ids| !ids.is_null())
                        .map(|ids| serde_json::from_value(ids.clone()).unwrap()),
                ),
            )
            .unwrap(),
        )
        .unwrap(),
        "list_evidence_reviews" => serde_json::to_value(
            tauri::async_runtime::block_on(
                crate::commands::evidence_review::presentation::list_evidence_reviews(
                    app.state::<RegistryState>(),
                    project(),
                    args["changeId"].as_str().unwrap().into(),
                    args["cursor"].as_str().map(str::to_owned),
                ),
            )
            .unwrap(),
        )
        .unwrap(),
        "get_evidence_review" => serde_json::to_value(
            tauri::async_runtime::block_on(
                crate::commands::evidence_review::presentation::get_evidence_review(
                    app.state::<RegistryState>(),
                    project(),
                    args["changeId"].as_str().unwrap().into(),
                    args["reviewSessionId"].as_str().unwrap().into(),
                ),
            )
            .unwrap(),
        )
        .unwrap(),
        "get_attempt_preparation" => serde_json::to_value(
            tauri::async_runtime::block_on(
                crate::commands::workspace_preparation::get_attempt_preparation(
                    app.clone(),
                    project(),
                    args["attemptId"].as_str().unwrap().into(),
                ),
            )
            .unwrap(),
        )
        .unwrap(),
        "get_projection_invalidation_revision" => json!(
            app.state::<RegistryState>()
                .projection_invalidation_revision
                .load(Ordering::SeqCst)
        ),
        "get_work_round_projection" => {
            tauri::async_runtime::block_on(crate::commands::work_round::get_work_round_projection(
                app.clone(),
                project(),
                args["changeId"].as_str().unwrap().into(),
                args.get("roundIds")
                    .map(|ids| serde_json::from_value(ids.clone()).unwrap()),
            ))
            .unwrap()
        }
        "get_session_navigation_projection" => serde_json::to_value(
            tauri::async_runtime::block_on(
                crate::commands::project_surface::get_session_navigation_projection(
                    app.clone(),
                    project(),
                    args["sessionId"].as_str().unwrap().into(),
                ),
            )
            .unwrap(),
        )
        .unwrap(),
        "get_session_rail_changes" => serde_json::to_value(
            tauri::async_runtime::block_on(
                crate::commands::project_surface::get_session_rail_changes(
                    app.clone(),
                    project(),
                    args.get("cursor")
                        .and_then(Value::as_str)
                        .map(str::to_owned),
                ),
            )
            .unwrap(),
        )
        .unwrap(),
        "get_project_session_page" => serde_json::to_value(
            tauri::async_runtime::block_on(
                crate::commands::project_surface::get_project_session_page(
                    app.clone(),
                    project(),
                    args.get("cursor")
                        .filter(|v| !v.is_null())
                        .map(|v| serde_json::from_value(v.clone()).unwrap()),
                ),
            )
            .unwrap(),
        )
        .unwrap(),
        command => panic!("unexpected browser read {command}"),
    }
}

pub(super) fn discussion_fixture(state: &RegistryState, session: &AgentSession) {
    use sdable_core::session::{AgentTurnStatus, SessionAnchorKind, SessionMessageSource, TurnId};
    let mut current = state.sessions.lock_session(&session.id).unwrap();
    let mut next = current.clone();
    let id = TurnId::from(format!("fixture-conversation:{}", session.id.as_str()));
    next.begin_turn(
        id.clone(),
        &session.id,
        "isolated-model".into(),
        None,
        None,
        None,
        "fixture-old-discussion".into(),
        format!("assistant:{}", id.as_str()),
        1,
    )
    .unwrap();
    next.admit_human_anchor(
        &session.id,
        &id,
        &format!("human:{}", id.as_str()),
        SessionAnchorKind::UserMessage,
        SessionMessageSource::Composer,
        "Fixture existing discussion",
    )
    .unwrap();
    next.finish_turn(&id, AgentTurnStatus::Completed, None, None, 2)
        .unwrap();
    current.persist(next).unwrap();
}

pub(super) fn admitted(
    app: &tauri::AppHandle,
    root: &Path,
    fixture: &Fixture,
    change: &ChangeRecord,
    workers: &[(AgentSession, String)],
    ordinal: usize,
) {
    wait_until(app, || {
        prompt_log(root)
            .iter()
            .any(|p| p["sessionId"] == workers[ordinal].1)
    });
    let (rounds, actual) = persisted(fixture, change);
    let executed: Vec<_> = actual
        .iter()
        .filter(|turn| {
            !turn["id"]
                .as_str()
                .unwrap()
                .starts_with("fixture-conversation:")
        })
        .collect();
    assert_eq!(rounds.len(), ordinal + 1);
    assert_eq!(
        executed
            .iter()
            .filter(|turn| workers
                .iter()
                .any(|worker| turn["sessionId"] == worker.0.id.as_str()))
            .count(),
        ordinal + 1
    );
    assert_eq!(rounds[ordinal].worker_session_id, workers[ordinal].0.id);
    print_record(
        "liveHostCommittedRoundsAndTurns",
        json!({"rounds":rounds,"allTurns":actual,
        "fixtureConversationHistory":true,"realAcpTurns":executed,"prompts":prompt_log(root)}),
    );
}

pub(super) fn run(app: &tauri::AppHandle, root: &Path, node: &Path, repository: &Path) {
    let state = app.state::<RegistryState>();
    rotate_workers(&state);
    let directory = root.join("browser-chain");
    fs::create_dir(&directory).unwrap();
    let fixture = Fixture::new(&state, &directory);
    let change = running_with_preparation(&state, &fixture, "browser-chain", None, true);
    record_worker_definition(&state, &fixture, &change, node);
    playback(app, &change, false, "browser-fixture-initial-pause");
    let workers: Vec<_> = (0..3)
        .map(|n| bind_peer(app, &fixture, &change, n))
        .collect();
    discussion_fixture(&state, &workers[0].0);
    discussion_fixture(&state, &workers[2].0);
    settle(app);
    assert!(persisted(&fixture, &change).0.is_empty());
    let events = Arc::new(Mutex::new(Vec::<Value>::new()));
    let listener = app.listen("sdable-projection-invalidated", {
        let events = events.clone();
        move |event| {
            let raw: Value = serde_json::from_str(event.payload()).unwrap();
            print_record(
                "liveHostEvent",
                json!({"rawPayload":event.payload(),"payload":raw}),
            );
            events.lock().unwrap().push(raw);
        }
    });
    let boards = Arc::new(Mutex::new(Vec::<Value>::new()));
    let board_listener = app.listen("sdable-change-summaries-changed", {
        let boards = boards.clone();
        move |event| {
            let raw: Value = serde_json::from_str(event.payload()).unwrap();
            print_record(
                "liveHostBoardEvent",
                json!({"rawPayload":event.payload(),"payload":raw}),
            );
            boards.lock().unwrap().push(raw);
        }
    });
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let server = runtime
        .block_on(tokio::net::TcpListener::bind("127.0.0.1:0"))
        .unwrap();
    let endpoint = format!("http://{}", server.local_addr().unwrap());
    let mut browser = runtime.block_on(async {
        tokio::process::Command::new(node)
            .current_dir(repository)
            .args([
                "quality/node_modules/vitest/vitest.mjs",
                "run",
                "--config",
                "quality/vitest.config.ts",
                "--project",
                "quality-browser",
                "work-round-coordinator.browser.vitest.test.tsx",
            ])
            .env("VITE_ROUND_PROGRESS_HOST", endpoint)
            .spawn()
            .unwrap()
    });
    let deadline = tokio::time::Instant::now() + Duration::from_secs(120);
    let mut bound_reviewer = None;
    let mut after_rotation = None;
    let mut readers = Vec::new();
    let status = loop {
        let accepted = runtime.block_on(async {
            tokio::select! {
                biased;
                status = browser.wait() => std::ops::ControlFlow::Break(status.unwrap()),
                _ = tokio::time::sleep_until(deadline) => {
                    browser.kill().await.unwrap();
                    panic!("browser evidence exceeded bounded 120s deadline");
                }
                accepted = server.accept() => std::ops::ControlFlow::Continue(accepted.unwrap()),
            }
        });
        let (stream, _) = match accepted {
            std::ops::ControlFlow::Break(status) => break status,
            std::ops::ControlFlow::Continue(pair) => pair,
        };
        let mut stream = stream.into_std().unwrap();
        let Some(input) = request(&mut stream) else {
            respond(&mut stream, &Value::Null);
            continue;
        };
        if input["operation"] == "read" {
            let app = app.clone();
            readers.push(std::thread::spawn(move || {
                let started = Instant::now();
                print_record("liveBrowserReadStarted", &input);
                let output = read_command(&app, &input);
                print_record("liveBrowserExchange", json!({"request":input,"response":output,"elapsedMs":started.elapsed().as_millis()}));
                respond(&mut stream, &output);
            }));
            continue;
        }
        let output = match input["operation"].as_str().unwrap() {
            "context" => {
                json!({"projectId":change.project_id,"changeId":change.id,"sessions":workers.iter().map(|w| &w.0).collect::<Vec<_>>(),
                "boundaries":{"transport":"loopback probe replacing Tauri WebView IPC","controlledAcpPeer":true,"fixtureConversationHistory":true,"fixtureWorkerProviderBindings":true,"authenticatedCallbackCaller":"probe","fixtureReview":false,"vendorModel":false,"formalReviewExecuted":true,"nativeWindow":false}})
            }
            "events" => json!(std::mem::take(&mut *events.lock().unwrap())),
            "boards" => json!(std::mem::take(&mut *boards.lock().unwrap())),
            "play" => {
                playback(app, &change, true, "browser-first-bind");
                admitted(app, root, &fixture, &change, &workers, 0);
                Value::Null
            }
            "review" => {
                let (reviewer, receipt) =
                    reviewer::start(app, root, &fixture, &change, &workers[0]);
                let output = json!({"reviewer":reviewer,"receipt":receipt});
                bound_reviewer = Some(reviewer);
                output
            }
            "advance" => {
                reviewer::finish(
                    app,
                    root,
                    &fixture,
                    &change,
                    bound_reviewer.as_ref().unwrap(),
                );
                admitted(app, root, &fixture, &change, &workers, 1);
                wait_until(app, || {
                    reviewer::snapshot(&state, &fixture, &change)["source"]["status"] == "completed"
                });
                let snapshot = reviewer::snapshot(&state, &fixture, &change);
                assert_eq!(snapshot["source"]["status"], "completed");
                assert_eq!(snapshot["source"]["result"]["status"], "continue");
                assert_eq!(snapshot["rounds"][0]["outcome"], "rejected");
                assert_eq!(snapshot["review"]["result"]["codebase"]["approved"], false);
                after_rotation = Some(snapshot.clone());
                print_record("productionReviewSettledAndRotated", &snapshot);
                snapshot
            }
            "verifyReadOnly" => {
                let saved = reviewer::snapshot(&state, &fixture, &change);
                assert_eq!(
                    after_rotation.as_ref().unwrap(),
                    &saved,
                    "read-only UI rewrote Review/request/history or admitted another Turn"
                );
                print_record("productionReviewReadOnlyPersistence", &saved);
                saved
            }
            "observe" => {
                print_record("liveReactObservation", &input["value"]);
                Value::Null
            }
            other => panic!("unexpected browser evidence operation {other}"),
        };
        print_record(
            "liveBrowserExchange",
            json!({"request":input,"response":output}),
        );
        respond(&mut stream, &output);
    };
    app.unlisten(listener);
    app.unlisten(board_listener);
    playback(app, &change, false, "browser-cleanup");
    for worker in &workers {
        fs::write(root.join("gates").join(&worker.1), b"end_turn\n").unwrap();
    }
    if let Some(reviewer) = bound_reviewer {
        let session = state
            .sessions
            .read_session(&reviewer.id)
            .unwrap()
            .session(&reviewer.id)
            .unwrap();
        if let Some(provider) = session.provider_session_id {
            fs::write(root.join("gates").join(provider), b"end_turn\n").unwrap();
        }
    }
    settle(app);
    for reader in readers {
        reader.join().unwrap();
    }
    assert!(status.success(), "browser evidence failed: {status}");
}
