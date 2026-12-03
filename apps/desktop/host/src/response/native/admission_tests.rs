#![cfg(test)]
use super::*;
use crate::control_plane::exit::ExitCoordinator;
use serde_json::{Value, json};
use std::{
    sync::{atomic::AtomicUsize, mpsc},
    time::{Duration, Instant},
};

type Reply = mpsc::Receiver<tauri::ipc::InvokeResponse>;
#[derive(Default)]
struct Fixture {
    changed: Option<mpsc::Sender<()>>,
    owner: Mutex<Option<Arc<task_supervisor::TaskSupervisor>>>,
    release: Mutex<Option<tokio::sync::oneshot::Receiver<()>>>,
    entered: AtomicBool,
    executions: AtomicUsize,
    update_started: AtomicBool,
    drained: AtomicBool,
    cleanup: AtomicUsize,
}
#[tauri::command(root = "crate")]
async fn ordinary_work(held: bool, fixture: tauri::State<'_, Fixture>) -> Result<Value, String> {
    controlled_work(held, &fixture).await
}
async fn controlled_work(held: bool, fixture: &Fixture) -> Result<Value, String> {
    fixture.executions.fetch_add(1, Ordering::AcqRel);
    let release = if held {
        fixture.release.lock().unwrap().take()
    } else {
        None
    };
    fixture.entered.store(true, Ordering::Release);
    let _ = fixture.changed.as_ref().map(|changed| changed.send(()));
    if let Some(release) = release {
        release.await.unwrap();
    }
    Ok(json!({"completed":true}))
}
async fn update_owner(fixture: &Fixture, exit: &ExitCoordinator) -> Result<Value, String> {
    exit.begin_update()
        .map_err(|error| error.as_error().to_string())?;
    fixture.update_started.store(true, Ordering::Release);
    let _ = fixture.changed.as_ref().map(|changed| changed.send(()));
    let owner = fixture.owner.lock().unwrap().as_ref().unwrap().clone();
    owner
        .finish_work(Duration::from_millis(350))
        .await
        .map_err(|error| error.as_error().to_string())?;
    fixture.drained.store(true, Ordering::Release);
    let _ = fixture.changed.as_ref().map(|changed| changed.send(()));
    let release = fixture.release.lock().unwrap().take().unwrap();
    release.await.unwrap();
    exit.finish_update();
    Ok(json!({"updateOwnerCompleted":true}))
}
#[tauri::command(root = "crate")]
async fn install_app_update(
    fixture: tauri::State<'_, Fixture>,
    exit: tauri::State<'_, Arc<ExitCoordinator>>,
) -> Result<Value, String> {
    update_owner(&fixture, &exit).await
}
#[tauri::command(root = "crate")]
async fn restart_after_uncertain_install(
    fixture: tauri::State<'_, Fixture>,
    exit: tauri::State<'_, Arc<ExitCoordinator>>,
) -> Result<Value, String> {
    update_owner(&fixture, &exit).await
}
#[tauri::command(root = "crate")]
async fn get_startup_diagnostics(fixture: tauri::State<'_, Fixture>) -> Result<Value, String> {
    Ok(json!({"drained":fixture.drained.load(Ordering::Acquire)}))
}
#[tauri::command(root = "crate")]
async fn resolve_app_exit(fixture: tauri::State<'_, Fixture>) -> Result<Value, String> {
    fixture.cleanup.fetch_add(1, Ordering::AcqRel);
    Ok(json!({"cleanup":true}))
}

#[tauri::command(root = "crate")]
async fn respond_agent_interaction(fixture: tauri::State<'_, Fixture>) -> Result<Value, String> {
    controlled_work(true, &fixture).await
}
#[tauri::command(root = "crate")]
async fn stop_project_execution(fixture: tauri::State<'_, Fixture>) -> Result<Value, String> {
    controlled_work(true, &fixture).await
}
#[tauri::command(root = "crate")]
async fn retry_preview_bundle_cleanup(fixture: tauri::State<'_, Fixture>) -> Result<Value, String> {
    controlled_work(true, &fixture).await
}

struct NativeFixture {
    app: tauri::App<tauri::test::MockRuntime>,
    webview: tauri::WebviewWindow<tauri::test::MockRuntime>,
    owner: Arc<task_supervisor::TaskSupervisor>,
    release: Option<tokio::sync::oneshot::Sender<()>>,
    changes: mpsc::Receiver<()>,
}
impl NativeFixture {
    fn new() -> Self {
        let (release, receiver) = tokio::sync::oneshot::channel();
        let (changed, changes) = mpsc::channel();
        let app = tauri::test::mock_builder()
            .manage(Arc::new(ExitCoordinator::default()))
            .manage(Fixture { changed: Some(changed), release: Mutex::new(Some(receiver)), ..Default::default() })
            .manage(crate::startup::StartupDiagnostics::default())
            .invoke_handler(|request| {
                let handler: fn(Invoke<tauri::test::MockRuntime>) -> bool = tauri::generate_handler![
                    ordinary_work, install_app_update, restart_after_uncertain_install,
                    get_startup_diagnostics, resolve_app_exit, respond_agent_interaction,
                    stop_project_execution, retry_preview_bundle_cleanup
                ];
                invoke(request, handler)
            })
            .build(tauri::test::mock_context(tauri::test::noop_assets())).unwrap();
        task_supervisor::install(app.handle());
        let owner = task_supervisor::supervisor(app.handle()).unwrap();
        *app.state::<Fixture>().owner.lock().unwrap() = Some(owner.clone());
        let webview = tauri::WebviewWindowBuilder::new(&app, "admission", Default::default())
            .build()
            .unwrap();
        Self {
            app,
            webview,
            owner,
            release: Some(release),
            changes,
        }
    }
    fn send(&self, command: &str, body: Value) -> Reply {
        let (tx, rx) = mpsc::channel();
        let changed = self.app.state::<Fixture>().changed.clone();
        self.webview.as_ref().clone().on_message(
            tauri::webview::InvokeRequest {
                cmd: command.into(),
                callback: tauri::ipc::CallbackFn(0),
                error: tauri::ipc::CallbackFn(1),
                url: "tauri://localhost".parse().unwrap(),
                body: tauri::ipc::InvokeBody::Json(body),
                headers: Default::default(),
                invoke_key: tauri::test::INVOKE_KEY.into(),
            },
            Box::new(move |_, _, response, _, _| {
                tx.send(response).unwrap();
                let _ = changed.as_ref().map(|changed| changed.send(()));
            }),
        );
        rx
    }
    fn wait(&self, condition: impl Fn() -> bool) {
        let deadline = Instant::now() + Duration::from_secs(2);
        while !condition() {
            self.changes
                .recv_timeout(deadline.saturating_duration_since(Instant::now()))
                .expect("native contract observation must finish");
        }
    }
    fn receive(&self, reply: Reply) -> Result<Value, Value> {
        match reply.recv_timeout(Duration::from_secs(2)).expect("native response must finish") {
            tauri::ipc::InvokeResponse::Ok(body) => Ok(body.deserialize().unwrap()),
            tauri::ipc::InvokeResponse::Err(InvokeError(error)) => Err(error),
        }
    }
    fn reject_ordinary(&self, expected_executions: usize) {
        let failure = self
            .receive(self.send("ordinary_work", json!({"held":false})))
            .unwrap_err();
        assert_eq!(
            failure,
            json!({"kind":"notAdmitted", "reason":"applicationClosing"})
        );
        assert!(
            self.app
                .state::<crate::startup::StartupDiagnostics>()
                .snapshot()
                .is_empty()
        );
        assert_eq!(
            self.app
                .state::<Fixture>()
                .executions
                .load(Ordering::Acquire),
            expected_executions,
            "fenced request must never run its producer"
        );
    }
    fn release(&mut self) {
        self.release.take().unwrap().send(()).unwrap();
    }
    #[expect(
        clippy::disallowed_methods,
        reason = "fixture waits for real receiver settlement"
    )]
    fn finish(&self) {
        tauri::async_runtime::block_on(self.owner.finish_work(Duration::from_secs(1))).unwrap();
    }
}
impl Drop for NativeFixture {
    fn drop(&mut self) {
        if let Some(release) = self.release.take() {
            let _ = release.send(());
        }
        self.app.state::<Arc<ExitCoordinator>>().finish_update();
        self.owner.poll();
    }
}

#[test]
fn native_work_admission_and_update_fence_share_the_original_owner() {
    let mut native = NativeFixture::new();
    let original = native.send("ordinary_work", json!({"held":true}));
    native.wait(|| {
        native
            .app
            .state::<Fixture>()
            .entered
            .load(Ordering::Acquire)
    });
    native
        .app
        .state::<Arc<ExitCoordinator>>()
        .begin_update()
        .unwrap();
    native.reject_ordinary(1);
    assert!(
        matches!(original.try_recv(), Err(mpsc::TryRecvError::Empty)),
        "accepted work stays owned until release"
    );
    native.release();
    assert_eq!(native.receive(original).unwrap()["completed"], true);
    native.finish();
    native.app.state::<Arc<ExitCoordinator>>().finish_update();
    assert_eq!(
        native
            .receive(native.send("ordinary_work", json!({"held":false})))
            .unwrap()["completed"],
        true
    );
    native.finish();
    assert_eq!(
        native
            .app
            .state::<Fixture>()
            .executions
            .load(Ordering::Acquire),
        2
    );
}

#[test]
fn both_native_update_commands_drain_work_without_waiting_for_their_own_reply() {
    for command in ["install_app_update", "restart_after_uncertain_install"] {
        let mut native = NativeFixture::new();
        let update = native.send(command, json!({}));
        native.wait(|| {
            native
                .app
                .state::<Fixture>()
                .update_started
                .load(Ordering::Acquire)
        });
        native.wait(|| {
            native
                .app
                .state::<Fixture>()
                .drained
                .load(Ordering::Acquire)
                || !matches!(update.try_recv(), Err(mpsc::TryRecvError::Empty))
        });
        assert!(
            native
                .app
                .state::<Fixture>()
                .drained
                .load(Ordering::Acquire),
            "{command} must not wait for itself"
        );
        let observed = native
            .receive(native.send("get_startup_diagnostics", json!({})))
            .unwrap();
        assert_eq!(observed["drained"], true);
        native.reject_ordinary(0);
        assert_eq!(
            native
                .receive(native.send("resolve_app_exit", json!({})))
                .unwrap()["cleanup"],
            true
        );
        assert_eq!(
            native
                .app
                .state::<Fixture>()
                .cleanup
                .load(Ordering::Acquire),
            1
        );
        native.release();
        assert_eq!(
            native.receive(update).unwrap()["updateOwnerCompleted"],
            true
        );
        native.finish();
        assert_eq!(
            native
                .receive(native.send("ordinary_work", json!({"held":false})))
                .unwrap()["completed"],
            true
        );
        native.finish();
    }
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "fixture awaits real receiver while a native continuation is held"
)]
fn native_continuations_enter_the_fence_and_remain_owned_work() {
    for command in [
        "respond_agent_interaction",
        "stop_project_execution",
        "retry_preview_bundle_cleanup",
    ] {
        let mut native = NativeFixture::new();
        native
            .app
            .state::<Arc<ExitCoordinator>>()
            .begin_update()
            .unwrap();
        let continuation = native.send(command, json!({}));
        native.wait(|| {
            native
                .app
                .state::<Fixture>()
                .entered
                .load(Ordering::Acquire)
        });
        assert_eq!(
            native
                .app
                .state::<Fixture>()
                .executions
                .load(Ordering::Acquire),
            1
        );
        let pending =
            tauri::async_runtime::block_on(native.owner.finish_work(Duration::from_millis(100)));
        assert!(
            pending.is_err(),
            "{command} remains Work until its actual producer and reply settle"
        );
        assert!(matches!(
            continuation.try_recv(),
            Err(mpsc::TryRecvError::Empty)
        ));
        native.release();
        assert_eq!(native.receive(continuation).unwrap()["completed"], true);
        native.finish();
        native.app.state::<Arc<ExitCoordinator>>().finish_update();
    }
}
