#![cfg(test)]
use super::*;
use crate::agent_runtime::{SessionController, SessionTurnGuard};
use sdable_core::error::ErrorScope;
use sdable_core::{
    ProjectId,
    session::{AgentTurn, AgentTurnStatus, SessionId, SessionSpace, SessionStore, TurnId},
};
use serde::Serialize;
use serde_json::{Value, json};
use std::sync::atomic::AtomicUsize;

struct Payload {
    mode: String,
    _turn: Option<SessionTurnGuard>,
}
impl Serialize for Payload {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        assert!(
            !matches!(self.mode.as_str(), "projection" | "committed-projection"),
            "response projector panic"
        );
        if self.mode == "serialization-error" {
            return Err(serde::ser::Error::custom(
                "response serializer returned Err",
            ));
        }
        serializer.serialize_str("kept-success")
    }
}
#[derive(Default)]
struct ExpectedIdentity {
    failure: Mutex<Option<sdable_core::error::ScopedError>>,
    executions: AtomicUsize,
    source_displays: Arc<AtomicUsize>,
}

struct DurableFixture {
    _root: tempfile::TempDir,
    path: std::path::PathBuf,
    project: ProjectId,
    session: SessionId,
    turn: TurnId,
    owner: Arc<SessionController>,
    committed: Mutex<Option<AgentTurn>>,
}
impl DurableFixture {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("project.sqlite3");
        let project = ProjectId::from("native-committed-reply".to_owned());
        let mut store = SessionStore::default();
        let session = store
            .open_global_session(
                &project,
                SessionSpace::Changes,
                "codex".into(),
                "native-reply".into(),
            )
            .unwrap()
            .id;
        SessionStore::create_project_database(&path, &project, &store).unwrap();
        let owner = Arc::new(SessionController::new());
        owner.register(&project, path.clone()).unwrap();
        let conflict = SessionController::new()
            .register(&project, path.clone())
            .unwrap_err();
        assert!(matches!(
            conflict.find_source::<sdable_core::session::SessionError>(),
            Some(sdable_core::session::SessionError::TurnWriterMismatch)
        ));
        Self {
            _root: root,
            path,
            project,
            session,
            turn: TurnId::from("turn:native-reply".to_owned()),
            owner,
            committed: Mutex::new(None),
        }
    }
    fn commit(&self) -> SessionTurnGuard {
        let (cancel, _) = std::sync::mpsc::channel();
        let guard = self
            .owner
            .register_turn(
                "stream:native-reply".into(),
                self.project.clone(),
                self.session.clone(),
                "model".into(),
                None,
                None,
                None,
                self.turn.clone(),
                "native-fingerprint".into(),
                "assistant:native-reply".into(),
                cancel,
            )
            .unwrap();
        guard.mark_running().unwrap();
        let mut store = self.owner.lock(&self.project).unwrap();
        let mut next = store.clone();
        let committed = next
            .finish_turn(
                &self.turn,
                AgentTurnStatus::Completed,
                Some("provider:committed-once".into()),
                None,
                guard.started_at_ms().saturating_add(1),
            )
            .unwrap();
        store.persist(next).unwrap();
        *self.committed.lock().unwrap() = Some(committed);
        guard
    }
    fn verify(&self) {
        let committed = self.committed.lock().unwrap().clone().unwrap();
        let reopened = SessionStore::read_project_snapshot(&self.path, &self.project).unwrap();
        assert_eq!(reopened.turn(&self.turn), Some(committed.clone()));
        assert_eq!(reopened.turns_for_session(&self.session).len(), 1);
        assert_eq!(self.owner.active_turn_count(), 0);
        let recovered_owner = SessionController::new();
        self.owner.remove(&self.project).unwrap();
        recovered_owner
            .register(&self.project, self.path.clone())
            .unwrap();
        let recovered = recovered_owner.snapshot(&self.project).unwrap();
        assert_eq!(recovered.turn(&self.turn), Some(committed));
        assert_eq!(recovered.turns_for_session(&self.session).len(), 1);
        assert_eq!(recovered_owner.active_turn_count(), 0);
    }
}
#[derive(Default)]
struct DurableState(Option<Arc<DurableFixture>>);

#[derive(Debug)]
struct ProjectorSource(Arc<AtomicBool>, Arc<AtomicUsize>);
impl std::fmt::Display for ProjectorSource {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.1.fetch_add(1, Ordering::AcqRel);
        assert!(
            !self.0.load(Ordering::Acquire),
            "diagnostic projector panic"
        );
        formatter.write_str("known producer failure")
    }
}
impl std::error::Error for ProjectorSource {}

fn boundary_result(
    mode: String,
    expected: &ExpectedIdentity,
    durable: &DurableState,
) -> Result<Payload, crate::response::CommandError> {
    match mode.as_str() {
        "panic" => panic!("synchronous body panic"),
        "error" | "error-projection" => {
            let fail = Arc::new(AtomicBool::new(false));
            let error = if mode == "error-projection" {
                ErrorScope::named("changeAuthorityRejected").source(ProjectorSource(
                    Arc::clone(&fail),
                    Arc::clone(&expected.source_displays),
                ))
            } else {
                ErrorScope::named("changeAuthorityRejected").message("known-denial")
            };
            *expected.failure.lock().unwrap() = Some(error.clone());
            if mode == "error-projection" {
                fail.store(true, Ordering::Release);
            }
            Err(crate::response::CommandError::Failure(error))
        }
        _ => {
            let turn = mode
                .starts_with("committed")
                .then(|| durable.0.as_ref().unwrap().commit());
            Ok(Payload { mode, _turn: turn })
        }
    }
}
#[tauri::command(root = "crate")]
fn sync_boundary(
    mode: String,
    expected: tauri::State<'_, ExpectedIdentity>,
    durable: tauri::State<'_, DurableState>,
) -> Result<Payload, crate::response::CommandError> {
    expected.executions.fetch_add(1, Ordering::AcqRel);
    boundary_result(mode, &expected, &durable)
}
#[tauri::command(root = "crate")]
async fn async_boundary(
    mode: String,
    expected: tauri::State<'_, ExpectedIdentity>,
    durable: tauri::State<'_, DurableState>,
) -> Result<Payload, crate::response::CommandError> {
    expected.executions.fetch_add(1, Ordering::AcqRel);
    if mode == "before" {
        panic!("before await")
    }
    tokio::task::yield_now().await;
    if mode == "after" {
        panic!("after await")
    }
    if mode == "worker" {
        #[expect(
            clippy::disallowed_methods,
            reason = "fixture awaits the injected worker panic through the production join converter"
        )]
        tokio::task::spawn_blocking(|| panic!("blocking worker"))
            .await
            .map_err(|error| {
                crate::response::CommandError::Failure(unwind::join_failure("ownedWorker", error))
            })?;
    }
    boundary_result(mode, &expected, &durable)
}

struct Observation {
    result: Result<Value, Value>,
    calls: usize,
    expected: Option<Value>,
    diagnostics: Vec<crate::startup::StartupDiagnostic>,
}
fn request(command: &str, mode: &str) -> (Result<Value, Value>, usize, Option<String>) {
    let observed = request_with_delivery(command, mode, false);
    let id = observed
        .expected
        .as_ref()
        .and_then(|data| data["errorId"].as_str())
        .map(str::to_owned);
    (observed.result, observed.calls, id)
}
fn request_with_delivery(command: &str, mode: &str, panic_reply: bool) -> Observation {
    let durable = mode
        .starts_with("committed")
        .then(|| Arc::new(DurableFixture::new()));
    let app = tauri::test::mock_builder()
        .manage(Arc::new(ExitCoordinator::default()))
        .manage(ExpectedIdentity::default())
        .manage(DurableState(durable.clone()))
        .manage(crate::startup::StartupDiagnostics::default())
        .invoke_handler(|request| {
            let handler: fn(Invoke<tauri::test::MockRuntime>) -> bool =
                tauri::generate_handler![sync_boundary, async_boundary];
            invoke(request, handler)
        })
        .build(tauri::test::mock_context(tauri::test::noop_assets()))
        .unwrap();
    task_supervisor::install(app.handle());
    let owner = task_supervisor::supervisor(app.handle()).unwrap();
    let webview = tauri::WebviewWindowBuilder::new(&app, "boundary", Default::default())
        .build()
        .unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    let calls = Arc::new(AtomicUsize::new(0));
    let observed = Arc::clone(&calls);
    webview.as_ref().clone().on_message(
        tauri::webview::InvokeRequest {
            cmd: command.into(),
            callback: tauri::ipc::CallbackFn(0),
            error: tauri::ipc::CallbackFn(1),
            url: "tauri://localhost".parse().unwrap(),
            body: tauri::ipc::InvokeBody::Json(json!({"mode":mode})),
            headers: Default::default(),
            invoke_key: tauri::test::INVOKE_KEY.into(),
        },
        Box::new(move |_, _, response, _, _| {
            observed.fetch_add(1, Ordering::AcqRel);
            tx.send(response).unwrap();
            assert!(!panic_reply, "native responder callback panic");
        }),
    );
    let result = rx
        .recv_timeout(std::time::Duration::from_secs(3))
        .expect("native request must finish");
    let result = match result {
        tauri::ipc::InvokeResponse::Ok(body) => Ok(body.deserialize().unwrap()),
        tauri::ipc::InvokeResponse::Err(InvokeError(value)) => Err(value),
    };
    #[expect(
        clippy::disallowed_methods,
        reason = "test waits for the actual App receiver and its delivery settlement before inspecting facts"
    )]
    tauri::async_runtime::block_on(owner.finish_all(std::time::Duration::from_secs(3))).unwrap();
    let expected = app
        .state::<ExpectedIdentity>()
        .failure
        .lock()
        .unwrap()
        .as_ref()
        .map(|error| {
            if mode == "error-projection" {
                assert_eq!(
                    app.state::<ExpectedIdentity>()
                        .source_displays
                        .load(Ordering::Acquire),
                    1,
                    "native response projection must not revisit captured Display"
                );
            }
            error.diagnostic_data()
        });
    assert_eq!(
        app.state::<ExpectedIdentity>()
            .executions
            .load(Ordering::Acquire),
        1,
        "the consumed request must never rerun business work"
    );
    if let Some(durable) = &durable {
        durable.verify();
    }
    Observation {
        result,
        calls: calls.load(Ordering::Acquire),
        expected,
        diagnostics: app.state::<crate::startup::StartupDiagnostics>().snapshot(),
    }
}

#[test]
fn actual_tauri_dispatch_covers_sync_poll_worker_and_projection_unwind() {
    for (command, modes) in [
        ("sync_boundary", vec!["panic", "projection"]),
        (
            "async_boundary",
            vec!["before", "after", "worker", "projection"],
        ),
    ] {
        for mode in modes {
            let (result, calls, _) = request(command, mode);
            let error = result.unwrap_err();
            assert_eq!(calls, 1, "exactly one reply for {command}/{mode}");
            assert_eq!(
                error["code"],
                ErrorScope::named("hostTaskPanicked")
                    .descriptor()
                    .code
                    .get()
            );
            assert!(error["data"]["errorId"].as_str().is_some());
            assert_eq!(error["data"]["context"]["executionOutcome"], "unconfirmed");
        }
    }
}

#[test]
fn actual_tauri_success_and_existing_failure_preserve_contract() {
    assert_eq!(
        request("sync_boundary", "success").0.unwrap(),
        "kept-success"
    );
    assert_eq!(
        request("async_boundary", "success").0.unwrap(),
        "kept-success"
    );
    for command in ["sync_boundary", "async_boundary"] {
        let observed = request_with_delivery(command, "error", false);
        let failure = observed.result.unwrap_err();
        assert_eq!(observed.calls, 1);
        assert_eq!(
            failure["code"],
            ErrorScope::named("changeAuthorityRejected")
                .descriptor()
                .code
                .get()
        );
        assert_eq!(
            failure["data"],
            observed.expected.unwrap(),
            "native delivery must preserve the complete producer diagnostics for {command}"
        );
    }
}

#[test]
fn captured_native_source_is_not_revisited_by_response_projection() {
    for command in ["sync_boundary", "async_boundary"] {
        let (result, calls, expected) = request(command, "error-projection");
        let error = result.unwrap_err();
        assert_eq!(calls, 1);
        assert_eq!(
            error["code"],
            ErrorScope::named("changeAuthorityRejected")
                .descriptor()
                .code
                .get()
        );
        assert_eq!(error["data"]["errorId"].as_str(), expected.as_deref());
        assert_eq!(error["data"]["technicalDetail"], "known producer failure");
        assert_eq!(
            error["data"]["sources"][0]["message"],
            "known producer failure"
        );
        assert!(
            error["data"]["handlingErrors"]
                .as_array()
                .unwrap()
                .is_empty()
        );
        assert!(error["data"].get("projectionIncomplete").is_none());
    }
}

#[test]
fn actual_tauri_ordinary_serialization_error_is_structured_on_both_paths() {
    for command in ["sync_boundary", "async_boundary"] {
        let observed = request_with_delivery(command, "serialization-error", false);
        let failure = observed.result.unwrap_err();
        assert_eq!(observed.calls, 1);
        assert_eq!(
            failure["code"],
            ErrorScope::named("responseSerialization")
                .descriptor()
                .code
                .get()
        );
        assert_eq!(
            failure["data"]["scenario"],
            ErrorScope::named("responseSerialization")
                .descriptor()
                .scenario
        );
        assert!(failure["data"]["errorId"].as_str().is_some());
        assert!(
            failure["data"]["technicalDetail"]
                .as_str()
                .unwrap()
                .contains("response serializer returned Err")
        );
    }
}

#[test]
fn committed_turn_survives_native_projection_and_consumed_callback_panics() {
    for command in ["sync_boundary", "async_boundary"] {
        for (mode, panic_reply) in [("committed-projection", false), ("committed", true)] {
            let observed = request_with_delivery(command, mode, panic_reply);
            assert_eq!(
                observed.calls, 1,
                "a consumed responder must not receive a second reply"
            );
            if panic_reply {
                assert_eq!(observed.result.unwrap(), "kept-success");
                assert!(
                    observed
                        .diagnostics
                        .iter()
                        .any(|error| error.data["context"]["operation"] == "nativeReplyDelivery")
                );
            } else {
                assert_eq!(
                    observed.result.unwrap_err()["code"],
                    ErrorScope::named("hostTaskPanicked")
                        .descriptor()
                        .code
                        .get()
                );
            }
        }
    }
}

#[test]
fn consumed_native_error_callback_panic_retains_the_primary_identity_and_handling() {
    for command in ["sync_boundary", "async_boundary"] {
        let observed = request_with_delivery(command, "error", true);
        assert_eq!(observed.calls, 1);
        let failure = observed.result.unwrap_err();
        assert_eq!(failure["data"], observed.expected.unwrap());
        let diagnostic = observed
            .diagnostics
            .iter()
            .find(|diagnostic| diagnostic.data["errorId"] == failure["data"]["errorId"])
            .expect("this App must receive the original failure after its responder is consumed");
        assert_eq!(diagnostic.code, failure["code"].as_u64().unwrap() as u32);
        assert!(
            diagnostic.data["handlingErrors"]
                .as_array()
                .unwrap()
                .iter()
                .any(|error| error["data"]["context"]["operation"] == "nativeReplyDelivery")
        );
    }
}
