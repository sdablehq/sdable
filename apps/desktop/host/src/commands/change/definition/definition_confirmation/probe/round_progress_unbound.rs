use super::*;
use std::io::Write;
use std::sync::{Arc, Mutex};
use std::time::Duration;

type Original = Arc<Mutex<fs::File>>;

fn record(original: &Original, kind: &str, value: Value) {
    let line = json!({"kind":kind,"value":value});
    let mut file = original.lock().unwrap();
    serde_json::to_writer(&mut *file, &line).unwrap();
    file.write_all(b"\n").unwrap();
    file.flush().unwrap();
    print_record(kind, &line["value"]);
}

fn child_fixture(state: &RegistryState, parent: &AgentSession) -> AgentSession {
    let mut current = state.sessions.lock_session(&parent.id).unwrap();
    let mut next = current.clone();
    let source = TurnId::from("fixture-unbound-child-source".to_owned());
    let source_started = next
        .begin_turn(
            source.clone(),
            &parent.id,
            "isolated-model".into(),
            None,
            None,
            None,
            "fixture-unbound-child-source".into(),
            "fixture-unbound-child-assistant".into(),
            3,
        )
        .unwrap()
        .started_at_ms;
    let child = next
        .admit_delegated_session(
            &parent.id,
            &source,
            "unbound-history:ordinary-child",
            "Ordinary child positive control",
            &parent.adapter,
            "isolated-model",
            None,
            None,
        )
        .unwrap()
        .session;
    let workspace = next
        .session(&parent.id)
        .unwrap()
        .provider_workspace
        .unwrap();
    let child = next.bind_delegated_workspace(&child.id, workspace).unwrap();
    let turn = sdable_core::session::initial_delegated_turn_id(&child.id);
    next.begin_turn(
        turn.clone(),
        &child.id,
        "isolated-model".into(),
        None,
        None,
        None,
        "fixture-completed-child".into(),
        format!("assistant:{}", turn.as_str()),
        1,
    )
    .unwrap();
    next.finish_turn(&turn, AgentTurnStatus::Completed, None, None, 2)
        .unwrap();
    next.finish_turn(
        &source,
        AgentTurnStatus::Completed,
        None,
        None,
        source_started + 3,
    )
    .unwrap();
    current.persist(next).unwrap();
    child
}

fn rows(db: &rusqlite::Connection, sql: &str, change: &ChangeRecord) -> Value {
    let mut statement = db.prepare(sql).unwrap();
    let columns = statement.column_count();
    let values: Vec<Vec<Value>> = statement
        .query_map([change.id.as_str()], |row| {
            (0..columns)
                .map(|column| {
                    use rusqlite::types::ValueRef;
                    Ok(match row.get_ref(column)? {
                        ValueRef::Null => Value::Null,
                        ValueRef::Integer(value) => json!(value),
                        ValueRef::Real(value) => json!(value),
                        ValueRef::Text(value) => json!(std::str::from_utf8(value).unwrap()),
                        ValueRef::Blob(value) => json!({"blob":value}),
                    })
                })
                .collect::<rusqlite::Result<Vec<_>>>()
        })
        .unwrap()
        .map(Result::unwrap)
        .collect();
    json!(values)
}

fn snapshot(fixture: &Fixture, change: &ChangeRecord) -> Value {
    let db = rusqlite::Connection::open(&fixture.database).unwrap();
    let mut saved = serde_json::Map::new();
    for table in [
        "work_rounds",
        "work_round_handoffs",
        "work_round_submissions",
        "work_reviews",
        "work_actions",
        "work_round_workflows",
    ] {
        let order = if table == "work_round_workflows" {
            "change_id"
        } else {
            "id"
        };
        saved.insert(
            table.into(),
            rows(
                &db,
                &format!("SELECT * FROM {table} WHERE change_id=?1 ORDER BY {order}"),
                change,
            ),
        );
    }
    saved.insert(
        "changes".into(),
        rows(&db, "SELECT * FROM changes WHERE id=?1", change),
    );
    saved.insert(
        "sessions".into(),
        rows(
            &db,
            "SELECT * FROM sessions WHERE subject_kind='change' AND subject_key=?1 ORDER BY id",
            change,
        ),
    );
    saved.insert("turns".into(), rows(&db, "SELECT t.* FROM turns t JOIN sessions s ON s.id=t.session_id WHERE s.subject_kind='change' AND s.subject_key=?1 ORDER BY t.id", change));
    Value::Object(saved)
}

fn source(app: &tauri::AppHandle, change: &ChangeRecord, request: &str) -> Value {
    app.state::<RegistryState>()
        .change
        .authority
        .read_owned(&change.project_id, |repo| {
            Ok(serde_json::to_value(
                repo.ready_request_for_change(&change.project_id, &change.id, request)?
                    .unwrap(),
            )
            .unwrap())
        })
        .unwrap()
}

pub(super) fn run(app: &tauri::AppHandle, root: &Path, node: &Path, repository: &Path) {
    let original_path = std::env::var_os("SDABLE_UNBOUND_ORIGINAL_PATH")
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("unbound-review-history-original.jsonl"));
    let original = Arc::new(Mutex::new(fs::File::create(&original_path).unwrap()));
    let state = app.state::<RegistryState>();
    rotate_workers(&state);
    let directory = root.join("unbound-review-history");
    fs::create_dir(&directory).unwrap();
    let fixture = Fixture::new(&state, &directory);
    let change = running_with_preparation(&state, &fixture, "unbound-review-history", None, true);
    record_worker_definition(&state, &fixture, &change, node);
    playback(app, &change, false, "unbound-fixture-initial-pause");
    let workers: Vec<_> = (0..2)
        .map(|n| bind_peer(app, &fixture, &change, n))
        .collect();
    browser::discussion_fixture(&state, &workers[0].0);
    settle(app);
    playback(app, &change, true, "unbound-fixture-produce-review");
    browser::admitted(app, root, &fixture, &change, &workers, 0);
    let (reviewer, receipt) = reviewer::start(app, root, &fixture, &change, &workers[0]);
    reviewer::finish(app, root, &fixture, &change, &reviewer);
    browser::admitted(app, root, &fixture, &change, &workers, 1);
    wait_until(app, || {
        reviewer::snapshot(&state, &fixture, &change)["source"]["status"] == "completed"
    });
    playback(app, &change, false, "unbound-fixture-freeze");
    fs::write(root.join("gates").join(&workers[1].1), b"end_turn\n").unwrap();
    wait_until(app, || {
        turns(&state, &change)
            .iter()
            .all(|turn| turn.status.is_terminal())
    });
    settle(app);
    let produced = reviewer::snapshot(&state, &fixture, &change);
    record(
        &original,
        "unboundProductionReviewBeforeHistoricalFixture",
        json!({"produced":produced,"receipt":receipt,"sql":snapshot(&fixture,&change)}),
    );
    let child = child_fixture(&state, &workers[0].0);

    let mut db = rusqlite::Connection::open(&fixture.database).unwrap();
    let tx = db.transaction().unwrap();
    let request_id = receipt["requestId"].as_str().unwrap();
    assert_eq!(tx.execute("UPDATE work_round_submissions SET record_json=json_remove(record_json,'$.roundId') WHERE change_id=?1 AND id=?2", (change.id.as_str(),request_id)).unwrap(), 1);
    assert_eq!(tx.execute("UPDATE work_rounds SET record_json=json_remove(record_json,'$.reviewSessionId','$.submissionId') WHERE change_id=?1 AND review_session_id=?2", (change.id.as_str(),reviewer.id.as_str())).unwrap(), 1);
    tx.commit().unwrap();
    let references: i64 = db
        .query_row(
            "SELECT count(*) FROM work_rounds WHERE change_id=?1 AND review_session_id=?2",
            (change.id.as_str(), reviewer.id.as_str()),
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(references, 0);
    let saved_source = source(app, &change, request_id);
    assert!(saved_source.get("roundId").is_none());
    let mut expected_source = produced["source"].clone();
    expected_source.as_object_mut().unwrap().remove("roundId");
    assert_eq!(saved_source, expected_source);
    let saved_review = state
        .change
        .authority
        .read_owned(&change.project_id, |repo| {
            Ok(repo
                .evidence_for_change(&change.project_id, &change.id)?
                .review_for_session(&reviewer.id)
                .unwrap()
                .clone())
        })
        .unwrap();
    assert_eq!(
        serde_json::to_value(saved_review).unwrap(),
        produced["review"]
    );
    assert_eq!(persisted(&fixture, &change).0.len(), 2);
    let before = snapshot(&fixture, &change);
    let boundaries = json!({"controlledHistoricalFixture":true,"fixtureChanges":["original request optional roundId removed","first round optional submissionId and reviewSessionId removed"],"generatedReviewerIndexUpdatedBySQLite":true,"fixtureConversationHistory":true,"fixtureProviderBindings":true,"fixtureCompletedChildTurn":true,"fixtureCompletedParentSourceTurn":true,"childAdmission":"SessionStore::admit_delegated_session","controlledAcpPeer":true,"authenticatedCallbackCaller":"probe","formalReviewProducedThroughHostHandler":true,"historicalShapeProducedByMigration":false,"vendorModel":false,"nativeWindow":false,"transport":"loopback replacing Tauri WebView IPC"});
    record(
        &original,
        "unboundHistoricalFixtureFrozen",
        json!({"boundaries":boundaries,"review":produced["review"],"source":saved_source,"sql":before,"originalResultPath":original_path}),
    );
    let prompts_before = prompt_log(root);
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    let server = runtime.block_on(tokio::net::TcpListener::bind("127.0.0.1:0")).unwrap();
    let endpoint = format!("http://{}", server.local_addr().unwrap());
    let mut browser = runtime.block_on(async { tokio::process::Command::new(node)
        .current_dir(repository)
        .args([
            "quality/node_modules/vitest/vitest.mjs",
            "run",
            "--config",
            "quality/vitest.config.ts",
            "--project",
            "quality-browser",
            "unbound-review-history.browser.vitest.test.tsx",
        ])
        .env("VITE_UNBOUND_REVIEW_HISTORY_HOST", endpoint)
        .spawn()
        .unwrap() });
    let deadline = tokio::time::Instant::now() + Duration::from_secs(120);
    let mut readers = Vec::new();
    let mut verified = false;
    let status = loop {
        let accepted = runtime.block_on(async {
            tokio::select! {
                biased;
                status = browser.wait() => std::ops::ControlFlow::Break(status.unwrap()),
                _ = tokio::time::sleep_until(deadline) => {
                    browser.kill().await.unwrap();
                    panic!("unbound browser evidence exceeded bounded 120s deadline");
                }
                accepted = server.accept() => std::ops::ControlFlow::Continue(accepted.unwrap()),
            }
        });
        let (stream, _) = match accepted {
            std::ops::ControlFlow::Break(status) => break status,
            std::ops::ControlFlow::Continue(pair) => pair,
        };
        let mut stream = stream.into_std().unwrap();
        let Some(input) = browser::request(&mut stream) else {
            browser::respond(&mut stream, &Value::Null);
            continue;
        };
        if input["operation"] == "read" {
            let app = app.clone();
            let original = original.clone();
            readers.push(std::thread::spawn(move || {
                record(&original, "unboundReadStarted", input.clone());
                let output = browser::read_command(&app, &input);
                record(
                    &original,
                    "unboundHostExchange",
                    json!({"request":input,"response":output}),
                );
                browser::respond(&mut stream, &output);
            }));
            continue;
        }
        let output = match input["operation"].as_str().unwrap() {
            "context" => {
                json!({"projectId":change.project_id,"changeId":change.id,"requester":workers[0].0,"nextWorker":workers[1].0,"reviewer":reviewer,"child":child,"requestId":request_id,"boundaries":boundaries,"originalResultPath":original_path})
            }
            "source" => source(app, &change, request_id),
            "observe" => {
                record(&original, "unboundReactObservation", input["value"].clone());
                Value::Null
            }
            "verifyReadOnly" => {
                let after = snapshot(&fixture, &change);
                assert_eq!(
                    before, after,
                    "historical UI reads changed persistent facts"
                );
                assert_eq!(
                    prompts_before,
                    prompt_log(root),
                    "historical UI reads dispatched a Provider prompt"
                );
                verified = true;
                record(
                    &original,
                    "unboundReadOnlyPersistence",
                    json!({"before":before,"after":after,"promptsBefore":prompts_before,"promptsAfter":prompt_log(root),"source":source(app,&change,request_id)}),
                );
                json!({"unchanged":true})
            }
            other => panic!("unexpected unbound browser operation {other}"),
        };
        record(
            &original,
            "unboundHostExchange",
            json!({"request":input,"response":output}),
        );
        browser::respond(&mut stream, &output);
    };
    for reader in readers {
        reader.join().unwrap();
    }
    assert!(
        status.success(),
        "unbound browser evidence failed: {status}"
    );
    assert!(verified, "browser never completed persistence verification");
    assert_eq!(before, snapshot(&fixture, &change));
    record(
        &original,
        "unboundReviewHistoryCompleted",
        json!({"browserExit":status.code(),"originalResultPath":original_path,"boundaries":boundaries}),
    );
}
