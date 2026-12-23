use super::*;
use crate::commands::candidate_and_agent_turn::send_agent_message;
use crate::response::{AppResponse, ResponseEnvelope};
use sdable_core::session::{
    AgentTrigger, AgentTurnStatus, SessionId, SessionMessageSource, SessionReadScope, SessionSpace,
    TurnId,
};
use sdable_core::session_context::OutputLocale;

const ADAPTER: &str = "opencode";
const MODEL: &str = "fixture/base";

fn configure(app: &tauri::AppHandle, root: &Path, revision: &str) {
    let state = app.state::<RegistryState>();
    let peer = root.join(format!("{revision}.mjs"));
    fs::write(&peer, include_str!("sends/peer.mjs")).unwrap();
    fs::set_permissions(&peer, fs::Permissions::from_mode(0o700)).unwrap();
    let mut entries = state.agent_availability_confirmations.verified().unwrap();
    let next = json!({"entries":{"opencode:opencode-cli":{"command":peer,"version":"1.0.0"}}});
    state
        .sessions
        .publish_preparation_input(ADAPTER, |changed| {
            entries.commit(serde_json::from_value(next).unwrap())?;
            *changed = true;
            let mut metadata = state.agent_metadata.lock().unwrap();
            metadata.invalidate_configuration(ADAPTER)?;
            metadata.persist(&state.agent_metadata_path)
        })
        .unwrap();
}

fn connect(app: &tauri::AppHandle) {
    let state = app.state::<RegistryState>();
    assert_eq!(
        drive(
            app,
            agent_connection::prepare_agent_target(app.clone(), state.clone(), ADAPTER.into())
        )
        .unwrap(),
        agent_connection::AgentTargetPreparation::Connected
    );
    drive(
        app,
        agent_model_discovery::refresh_agent_models(app.clone(), state.clone(), ADAPTER.into()),
    )
    .unwrap();
    revisions::settle(app);
    let selection = {
        let metadata = state.agent_metadata.lock().unwrap();
        let entry = metadata.usable_entry(ADAPTER).unwrap();
        let selection = agents::intents::IntentSelection {
            agent: ADAPTER.into(),
            model: MODEL.into(),
            reasoning_effort: None,
            service_tier: None,
            managed_execution_permission: Some(agents::AgentPermissionMode::RequestApproval),
            runtime_fingerprint: entry.runtime_fingerprint.clone(),
        };
        agents::intents::validate_selection(&selection, &metadata).unwrap();
        selection
    };
    let mut intents = state.agent_intents.lock().unwrap();
    let mut next = intents.clone();
    next.default_selections = vec![selection];
    next.validate().unwrap();
    intents.commit(next).unwrap();
}

fn sessions(state: &RegistryState, root: &Path) -> [SessionId; 2] {
    let source = root.join("source");
    fs::create_dir(&source).unwrap();
    let project = state.git.execute_sync(|git| {
        crate::commands::project_semantics_registry::project_registration::prepare_registration_resources(
            git, &source, &state.management_root, true, true,
        ).map_err(sdable_core::error::ErrorInput::from)
    }).unwrap();
    crate::project_data::prepare_new(&project).unwrap();
    {
        let mut current = state.registry.lock().unwrap();
        let mut next = current.clone();
        next.register(project.clone()).unwrap();
        current.commit(next).unwrap();
    }
    let lifecycle = crate::control_plane::project_handle::ProjectLifecycle::preparing();
    lifecycle.set("Activating");
    let opened = crate::project_data::open(&project).unwrap();
    crate::project_data::activate_after_preparation(state, &project, &lifecycle, opened).unwrap();
    lifecycle.set("Active");
    ["left", "right"].map(|command| {
        let scope = SessionReadScope::Admission {
            command: command.into(),
            requester: None,
        };
        state
            .sessions
            .with_scope_owned(&project.id, &scope, |store| {
                let mut next = store.clone();
                let session = next
                    .open_global_session(
                        &project.id,
                        SessionSpace::Changes,
                        ADAPTER.into(),
                        command.into(),
                    )
                    .unwrap();
                next.bind_intent(&session.id, AgentTrigger::ChangesNewSession)
                    .unwrap();
                next.record_model_selection(
                    &session.id,
                    format!("{command}:model-selection"),
                    session.revision,
                    MODEL.into(),
                    None,
                    None,
                )
                .unwrap();
                store.persist(next)?;
                Ok(session.id)
            })
            .unwrap()
    })
}

async fn send(
    app: &tauri::AppHandle,
    session: &SessionId,
    tag: &str,
    model: &str,
) -> ResponseEnvelope {
    let response = send_agent_message(
        app.clone(),
        app.state(),
        session.as_str().into(),
        model.into(),
        None,
        None,
        format!("LOCAL_SEND_{tag}"),
        Vec::new(),
        None,
        OutputLocale::EnUs,
        agents::AgentPermissionMode::RequestApproval,
        format!("turn:{tag}"),
        Some(SessionMessageSource::Sdable),
        Some(format!("Local probe {tag}")),
        None,
        None,
    )
    .await
    .unwrap();
    let AppResponse::Completed(envelope) = response else {
        panic!("{response:?}")
    };
    envelope
}

fn wire(root: &Path) -> Vec<Value> {
    fs::read_to_string(root.join("wire"))
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

fn verify_turn(state: &RegistryState, id: &SessionId, tag: &str, admitted: bool) {
    let store = state.sessions.read_session(id).unwrap();
    let turn = store.turn(&TurnId::from(format!("turn:{tag}")));
    if admitted {
        let turn = turn.unwrap();
        assert_eq!(&turn.session_id, id);
        assert_eq!(turn.status, AgentTurnStatus::Completed);
    } else {
        assert!(turn.is_none());
    }
}

pub(super) fn run(app: &tauri::AppHandle, root: &Path, step: &str) {
    assert!(matches!(step, "success" | "failure" | "stale"));
    task_supervisor::install(app);
    let state = app.state::<RegistryState>();
    let node = root.join("observed-node");
    fs::write(
        &node,
        r#"#!/bin/sh
IFS="$(printf '\t')"
case "$1" in
  */openspec.js|--version|-v) line="$*" ;;
  *) line="unexpected Node invocation" ;;
esac
printf '%s\n' "$line" >> "$(dirname "$0")/node.calls"
exec "$SDABLE_TEST_NODE" "$@"
"#,
    )
    .unwrap();
    fs::set_permissions(&node, fs::Permissions::from_mode(0o700)).unwrap();
    crate::isolated_host::select_node(&state, &node);
    configure(app, root, "A");
    connect(app);
    let [left, right] = sessions(&state, root);
    assert_ne!(left, right);
    state.sessions.invalidate(ADAPTER);
    let baseline = wire(root).len();
    fs::write(root.join("node.calls"), "").unwrap();
    print_record(
        "sendSetup",
        json!({"step":step,"wire":wire(root),"sessions":[left,right]}),
    );
    fs::write(root.join("hold"), "").unwrap();
    if step == "failure" {
        fs::write(root.join("refuse"), "").unwrap();
    }
    let release = async {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let waiting = state
                .agent_preparations
                .lock()
                .unwrap()
                .pending_waiters(ADAPTER);
            let log = wire(root);
            if waiting == 2 && log.len() > baseline {
                assert_eq!(log.len(), baseline + 1);
                assert_eq!(log[baseline]["method"], "initialize");
                print_record(
                    "sendBarrier",
                    json!({"step":step,"waiting":waiting,"wire":&log[baseline..]}),
                );
                break;
            }
            assert!(Instant::now() < deadline, "waiting={waiting}, wire={log:?}");
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        verify_turn(&state, &left, "LEFT", false);
        verify_turn(&state, &right, "RIGHT", false);
        if step == "stale" {
            configure(app, root, "B");
        }
        fs::remove_file(root.join("hold")).unwrap();
    };
    let (a, b, ()) = drive(app, async {
        tokio::join!(
            send(app, &left, "LEFT", MODEL),
            send(app, &right, "RIGHT", MODEL),
            release
        )
    });
    revisions::settle(app);
    let log = wire(root);
    print_record(
        "parallelSends",
        json!({"step":step,"codes":[a.code,b.code],"wire":&log[baseline..]}),
    );
    for (id, tag, response) in [(&left, "LEFT", &a), (&right, "RIGHT", &b)] {
        assert_eq!(
            response.code == crate::i18n::CODE_OK,
            step == "success",
            "{response:?}"
        );
        verify_turn(&state, id, tag, step == "success");
    }
    let pair = &log[baseline..];
    match step {
        "success" => {
            verify_wire(
                root,
                "pair",
                pair,
                "A",
                3,
                &[(&left, "LEFT"), (&right, "RIGHT")],
            );
            let (reused, denied) = drive(app, async {
                tokio::join!(
                    send(app, &left, "REUSE", MODEL),
                    send(app, &right, "DENIED", "fixture/not-in-catalog")
                )
            });
            revisions::settle(app);
            assert_eq!(reused.code, crate::i18n::CODE_OK, "{reused:?}");
            assert_ne!(denied.code, crate::i18n::CODE_OK);
            assert!(
                denied.data.to_string().contains("fixture/not-in-catalog"),
                "{denied:?}"
            );
            verify_turn(&state, &left, "REUSE", true);
            verify_turn(&state, &right, "DENIED", false);
            let after = wire(root);
            let reuse = &after[log.len()..];
            verify_wire(
                root,
                "independentAdmission",
                reuse,
                "A",
                0,
                &[(&left, "REUSE")],
            );
            assert_eq!(prompt(pair, "LEFT")["pid"], prompt(reuse, "REUSE")["pid"]);
            assert!(state.sessions.is_connected(ADAPTER));
            for call in pair.iter().filter(|call| call["method"] == "initialize") {
                fs::write(root.join(format!("disconnect-{}", call["pid"])), "").unwrap();
            }
            drive(app, async {
                let deadline = Instant::now() + Duration::from_secs(6);
                while state.sessions.is_connected(ADAPTER) {
                    assert!(
                        Instant::now() < deadline,
                        "local transport did not disconnect"
                    );
                    tokio::time::sleep(Duration::from_millis(10)).await;
                }
            });
            let restored = explicit_send(app, root, &left, "RECONNECT", "A", 2);
            assert_ne!(
                prompt(pair, "LEFT")["pid"],
                prompt(&restored, "RECONNECT")["pid"]
            );
            assert_eq!(
                prompt(pair, "LEFT")["sessionId"],
                prompt(&restored, "RECONNECT")["sessionId"]
            );
            assert!(restored.iter().any(|call| call["method"] == "session/load"));
        }
        "failure" => {
            verify_wire(root, "failure", pair, "A", 1, &[]);
            let detail = format!("local shared initialize refused {}", pair[0]["pid"]);
            assert_eq!(a.code, b.code);
            for failed in [&a, &b] {
                assert!(failed.data.to_string().contains(&detail), "{failed:?}");
            }
            assert!(a.data["errorId"].is_string());
            assert_eq!(a.data["errorId"], b.data["errorId"]);
            print_record(
                "sharedFailure",
                json!({"errorIds":[a.data["errorId"],b.data["errorId"]],"detail":detail}),
            );
            assert!(!state.sessions.is_connected(ADAPTER));
            fs::remove_file(root.join("refuse")).unwrap();
            explicit_send(app, root, &left, "RETRY", "A", 2);
            explicit_send(app, root, &left, "REUSE", "A", 0);
        }
        "stale" => {
            verify_wire(root, "invalidated", pair, "A", 1, &[]);
            assert!(!state.sessions.is_connected(ADAPTER));
            {
                let metadata = state.agent_metadata.lock().unwrap();
                assert!(metadata.configured_entry(ADAPTER).is_err());
                assert!(!metadata.connection_warnings.contains_key(ADAPTER));
            }
            connect(app);
            let refreshed = wire(root);
            let changed = &refreshed[log.len()..];
            print_record("explicitBConnection", json!({"wire":changed}));
            assert!(
                changed
                    .iter()
                    .all(|call| call["revision"] == "B" && call["method"] != "session/prompt")
            );
            explicit_send(app, root, &left, "CURRENT", "B", 1);
        }
        _ => unreachable!(),
    }
    state
        .sessions
        .close_agent_connections(Duration::from_secs(4))
        .unwrap();
}

fn prompt<'a>(calls: &'a [Value], tag: &str) -> &'a Value {
    calls
        .iter()
        .find(|call| {
            call["method"] == "session/prompt"
                && call["markers"] == json!([format!("LOCAL_SEND_{tag}")])
        })
        .unwrap()
}

fn verify_wire(
    root: &Path,
    stage: &str,
    calls: &[Value],
    revision: &str,
    initializations: usize,
    messages: &[(&SessionId, &str)],
) {
    let count = |method: &str| calls.iter().filter(|call| call["method"] == method).count();
    let log = root.join("node.calls");
    let contents = fs::read_to_string(&log).unwrap();
    fs::rename(&log, root.join(format!("{stage}.node.calls"))).unwrap();
    fs::write(&log, "").unwrap();
    let args = contents
        .lines()
        .map(|line| line.split('\t').collect::<Vec<_>>())
        .collect::<Vec<_>>();
    let cli = PathBuf::from(std::env::var_os("SDABLE_TEST_RESOURCES").unwrap())
        .join("openspec/package/bin/openspec.js")
        .canonicalize()
        .unwrap();
    let schema_calls = |action: &str| {
        args.iter()
            .filter(|argv| {
                argv.len() == 5
                    && Path::new(argv[0]) == cli
                    && argv[1..] == ["schema", action, "spec-driven", "--json"]
            })
            .count()
    };
    let which = schema_calls("which");
    let validate = schema_calls("validate");
    print_record(
        "sendTraffic",
        json!({"stage":stage,"wire":calls,"initializations":count("initialize"),"messages":count("session/prompt"),"nodeInvocations":args,"schemaWhich":which,"schemaValidate":validate,"unexpectedNodeInvocations":args.len()-which-validate,"versions":count("--version"),"catalogs":count("models")}),
    );
    assert_eq!(args.len(), which + validate, "{args:?}");
    assert_eq!(which, messages.len());
    assert_eq!(validate, messages.len());
    assert_eq!(count("--version"), 0);
    assert_eq!(count("models"), 0);
    assert!(calls.iter().all(|call| call["revision"] == revision));
    assert_eq!(count("initialize"), initializations);
    assert_eq!(count("session/prompt"), messages.len());
    for open in calls.iter().filter(|call| {
        matches!(
            call["method"].as_str(),
            Some("session/new" | "session/load")
        )
    }) {
        assert_eq!(open["launchers"], json!([root.join("observed-node")]));
    }
    for (session, tag) in messages {
        let call = prompt(calls, tag);
        assert_eq!(call["session"], session.as_str());
        assert_eq!(call["turn"], format!("turn:{tag}"));
    }
}

fn explicit_send(
    app: &tauri::AppHandle,
    root: &Path,
    session: &SessionId,
    tag: &str,
    revision: &str,
    initializations: usize,
) -> Vec<Value> {
    let cursor = wire(root).len();
    let response = drive(app, send(app, session, tag, MODEL));
    revisions::settle(app);
    assert_eq!(response.code, crate::i18n::CODE_OK, "{response:?}");
    verify_turn(&app.state::<RegistryState>(), session, tag, true);
    let calls = wire(root).split_off(cursor);
    verify_wire(
        root,
        tag,
        &calls,
        revision,
        initializations,
        &[(session, tag)],
    );
    calls
}
