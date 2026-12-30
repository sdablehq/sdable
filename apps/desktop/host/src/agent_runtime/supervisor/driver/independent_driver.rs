use super::*;
use crate::agent_runtime::steering::{SteeringDelivery, SteeringRoute};
use agents::AgentPermissionMode;

const ADAPTER: &str = "independent";
const SESSION: &str = "local-session";
const NATIVE: &str = "remote-session";
const PERMISSION: AgentPermissionMode = AgentPermissionMode::RequestApproval;

#[derive(Default)]
struct Probe {
    events: Mutex<Vec<String>>,
    open: AtomicBool,
    lookup_fails: AtomicBool,
    release_fails: AtomicBool,
    pause_release: Mutex<Option<(mpsc::Sender<()>, mpsc::Receiver<()>)>>,
}

impl Probe {
    fn record(&self, event: String) {
        self.events.lock().unwrap().push(event);
    }
}

impl SteeringRoute for Probe {
    fn require_compatible(&self) -> Result<(), ErrorInput> {
        Ok(())
    }

    fn inject(
        &self,
        admission: &Admission,
        content: &dyn AcpPrompt,
        _: &[String],
        _: &[usize],
    ) -> Result<SteeringDelivery, ErrorInput> {
        let blocks = content.text_blocks()?;
        admission.check()?;
        self.record(format!("steer {}", blocks[0]["text"]));
        Ok(SteeringDelivery::without_native(SteeringResult::Injected))
    }
}

impl SessionDriver for Probe {
    fn owns(&self, session: &str) -> Result<bool, ErrorInput> {
        if self.lookup_fails.load(Ordering::SeqCst) {
            return Err("ownership unavailable".into());
        }
        Ok(session == SESSION && self.open.load(Ordering::SeqCst))
    }

    fn release(&self, session: &str, closed: bool) -> Result<(), ErrorInput> {
        assert!(self.owns(session)?);
        if let Some((started, paused)) = self.pause_release.lock().unwrap().take() {
            started.send(()).unwrap();
            paused.recv_timeout(Duration::from_secs(5)).unwrap();
        }
        if self.release_fails.load(Ordering::SeqCst) {
            self.record("refused".into());
            return Err("release refused".into());
        }
        if !closed {
            self.record("native".into());
        }
        self.record(format!("close {session}"));
        self.open.store(false, Ordering::SeqCst);
        Ok(())
    }

    fn history_mode(
        &self,
        session: &str,
        _: &str,
        _: AgentPermissionMode,
    ) -> Result<AgentHistoryReadMode, ErrorInput> {
        assert!(self.owns(session)?);
        Ok(AgentHistoryReadMode::FullReplay)
    }

    fn read(
        &self,
        session: &str,
        _: &Path,
        _: &str,
        _: AgentPermissionMode,
        source: History<'_>,
    ) -> Result<AgentHistoryReadResult, ErrorInput> {
        assert!(self.owns(session)?);
        match source {
            History::Full(id, _) => {
                self.record(format!("history {id}"));
                Ok(AgentHistoryReadResult::Replay(Vec::new()))
            }
            History::Page(page) => {
                self.record(format!("page {}", page.session_id));
                Ok(AgentHistoryReadResult::Unsupported)
            }
        }
    }

    fn run(&self, turn: Turn<'_>) -> Result<AgentTurnOutput, agents::AgentTurnFailure> {
        self.record(format!("open {}", turn.session));
        self.open.store(true, Ordering::SeqCst);
        (turn.opened)(NATIVE, turn.request.cwd)?;
        let input = turn.request.prompt.text_blocks()?[0]["text"].clone();
        turn.request.prompt.admission().unwrap().check()?;
        self.record(format!("send {input}"));
        (turn.dispatched)()?;
        let interrupted = input == "hold-probe";
        if interrupted {
            turn.request
                .cancel
                .recv_timeout(Duration::from_secs(10))
                .unwrap();
            self.record("cancel remote-turn".into());
        }
        Ok(serde_json::from_value(serde_json::json!({
            "providerSessionId": NATIVE, "providerTurnId": "remote-turn",
            "interrupted": interrupted, "assistantMessage": "answer", "parts": []
        }))
        .unwrap())
    }

    fn steering(
        self: Arc<Self>,
        id: &SessionId,
        _: bool,
    ) -> Result<Option<Arc<dyn SteeringRoute>>, ErrorInput> {
        assert!(self.owns(id.as_str())?);
        Ok(Some(self))
    }

    fn steering_capability(&self) -> Option<bool> {
        Some(true)
    }
}

#[test]
fn independent_driver_routes_the_session_and_reports_missing_capabilities() {
    let probe = Arc::new(Probe::default());
    let controller = SessionController::new();
    controller
        .runtime
        .drivers
        .lock()
        .unwrap()
        .publish(ADAPTER.into(), probe.clone())
        .unwrap();
    let runtime = &controller.runtime;
    let cwd = Path::new("/project");
    let (_cancel, receiver) = std::sync::mpsc::channel();
    let request = AgentTurnRequest {
        cwd,
        prompt: "hello",
        provider_title: None,
        provider_session_id: None,
        fork_before_turn_id: None,
        permission_mode: PERMISSION,
        permission_handler: None,
        elicitation_handler: None,
        writable_roots: &[],
        model: Some("model"),
        reasoning_effort: None,
        service_tier: None,
        images: &[],
        image_offsets: &[],
        cancel: receiver,
        dynamic_tools: &[],
    };
    let mut opened = None;
    let output = runtime
        .run_turn_bound(
            SESSION,
            ADAPTER,
            request,
            None,
            |id, path| {
                assert_eq!(path, cwd);
                opened = Some(id.to_string());
                Ok(())
            },
            || {
                assert!(runtime.steering_supported(ADAPTER)?);
                assert!(runtime.steering_driver("other", SESSION)?.is_none());
                let route = controller
                    .steering_connection(ADAPTER, &SessionId::from(SESSION.to_owned()), false)?
                    .unwrap();
                route.require_compatible()?;
                let delivery = route.inject("follow-up", &[], &[])?;
                assert_eq!(delivery.result, SteeringResult::Injected);
                delivery.release(true)
            },
            |_, _| {},
        )
        .unwrap();
    assert_eq!(opened.as_deref(), Some(NATIVE));
    assert_eq!(output.provider_session_id, opened);
    assert_eq!(output.provider_turn_id.as_deref(), Some("remote-turn"));
    assert_eq!(
        runtime
            .history_read_mode(ADAPTER, SESSION, "model", PERMISSION)
            .unwrap(),
        AgentHistoryReadMode::FullReplay
    );
    assert!(matches!(
        runtime
            .read_full_history(ADAPTER, SESSION, NATIVE, cwd, "model", PERMISSION)
            .unwrap(),
        AgentHistoryReadResult::Replay(_)
    ));
    assert!(matches!(
        runtime
            .read_native_history_page(
                ADAPTER,
                SESSION,
                cwd,
                "model",
                PERMISSION,
                AgentNativeHistoryRequest::latest(NATIVE, 10)
            )
            .unwrap(),
        AgentHistoryReadResult::Unsupported
    ));
    runtime.release_closed_sessions(&[SESSION.into()]).unwrap();
    assert!(runtime.steering_driver(ADAPTER, SESSION).unwrap().is_none());
    assert_eq!(
        *probe.events.lock().unwrap(),
        [
            "open local-session",
            "send \"hello\"",
            "steer \"follow-up\"",
            "history remote-session",
            "page remote-session",
            "close local-session"
        ]
    );
}

mod route_tests;
