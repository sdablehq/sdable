use super::AcpServer;
use crate::agent_runtime::supervisor::Admission;
use sdable_core::error::{ErrorInput, ErrorScope};
use serde_json::{Value, json};
use std::sync::{Arc, Condvar, Mutex, mpsc};
use std::time::Duration;

pub(in crate::agent_runtime) const OUTPUT_BARRIER_KEY: &str = "$sdableOutputBarrier";
pub(in crate::agent_runtime) const STEERING_METHOD: &str = "_session/steering";
pub(in crate::agent_runtime) const COMMIT_METHOD: &str = "_session/steering/commit";

/// The adapter's ordered observation of one Provider Session's assistant output.
/// It records the latest assistant message identity and holds the first message
/// that differs from the accepted reference until the Host has recorded where
/// that cut belongs.
#[derive(Default)]
pub(in crate::agent_runtime) struct SteeringOutputState {
    generation: u64,
    last_assistant_message: Option<String>,
    pending: Option<PendingSteeringOutput>,
}

struct PendingSteeringOutput {
    generation: u64,
    reference: Option<String>,
    switched: Option<String>,
    outcome: mpsc::Sender<Result<String, String>>,
    release: Arc<(Mutex<bool>, Condvar)>,
}

pub(in crate::agent_runtime) struct SteeringConsumptionWatch {
    pub(in crate::agent_runtime) generation: u64,
    pub(in crate::agent_runtime) receiver: mpsc::Receiver<Result<String, String>>,
}

fn unlock<T>(value: std::sync::LockResult<T>) -> T {
    value.unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn release_output(release: &Arc<(Mutex<bool>, Condvar)>) {
    let (lock, ready) = &**release;
    *unlock(lock.lock()) = true;
    ready.notify_all();
}

impl AcpServer {
    /// Marks the start of a new native output route for this Provider Session.
    /// Watches registered for an earlier route can no longer be confirmed by it.
    pub(in crate::agent_runtime) fn begin_steering_output_route(
        &self,
        session: &str,
    ) -> Result<(), ErrorInput> {
        let mut states = self
            .steering_output
            .lock()
            .map_err(|_| "ACP steering output lock poisoned")?;
        let state = states.entry(session.to_owned()).or_default();
        state.generation += 1;
        state.last_assistant_message = None;
        if let Some(pending) = state.pending.take() {
            if pending.switched.is_none() {
                let _ = pending.outcome.send(Err(
                    "The original Turn ended before its output switched assistant messages.".into(),
                ));
            }
            release_output(&pending.release);
        }
        Ok(())
    }

    /// Ends the current native output route. A watch that has not observed a
    /// message switch keeps its unknown outcome; any held message is released.
    pub(in crate::agent_runtime) fn end_steering_output_route(&self, session: &str) {
        let Ok(mut states) = self.steering_output.lock() else {
            return;
        };
        let Some(pending) = states
            .get_mut(session)
            .and_then(|state| state.pending.take())
        else {
            return;
        };
        if pending.switched.is_none() {
            let _ = pending.outcome.send(Err(
                "The original Turn ended before its output switched assistant messages.".into(),
            ));
        }
        release_output(&pending.release);
    }

    /// Observes one assistant output identity on the current route. Returns the
    /// release signal when this identity is the first switch after acceptance.
    pub(in crate::agent_runtime) fn observe_steering_output_message(
        &self,
        session: &str,
        message_id: &str,
    ) -> Option<Arc<(Mutex<bool>, Condvar)>> {
        let mut states = self.steering_output.lock().ok()?;
        let state = states.entry(session.to_owned()).or_default();
        state.last_assistant_message = Some(message_id.to_owned());
        let pending = state.pending.as_mut()?;
        if pending.generation != state.generation || pending.switched.is_some() {
            return None;
        }
        let reference = pending.reference.as_deref()?;
        if reference == message_id {
            return None;
        }
        pending.switched = Some(message_id.to_owned());
        let _ = pending.outcome.send(Ok(message_id.to_owned()));
        Some(Arc::clone(&pending.release))
    }

    /// Starts watching this Provider Session for the first assistant message
    /// that differs from the output observed so far.
    pub(in crate::agent_runtime) fn begin_steering_consumption_watch(
        &self,
        session: &str,
    ) -> Result<SteeringConsumptionWatch, ErrorInput> {
        let mut states = self
            .steering_output
            .lock()
            .map_err(|_| "ACP steering output lock poisoned")?;
        let state = states.entry(session.to_owned()).or_default();
        if state.pending.is_some() {
            return Err("A Steering consumption observation is already pending".into());
        }
        let (sender, receiver) = mpsc::channel();
        state.pending = Some(PendingSteeringOutput {
            generation: state.generation,
            reference: state.last_assistant_message.clone(),
            switched: None,
            outcome: sender,
            release: Arc::new((Mutex::new(false), Condvar::new())),
        });
        Ok(SteeringConsumptionWatch {
            generation: state.generation,
            receiver,
        })
    }

    /// A late receipt must not release a newer Turn's held output.
    pub(in crate::agent_runtime) fn release_steering_consumption_watch(
        &self,
        session: &str,
        generation: u64,
    ) {
        let Ok(mut states) = self.steering_output.lock() else {
            return;
        };
        if let Some(pending) = states
            .get_mut(session)
            .filter(|state| state.generation == generation)
            .and_then(|state| state.pending.take())
        {
            release_output(&pending.release);
        }
    }

    /// Reports whether the watched route is still the current one for this
    /// Provider Session. Output from another Turn cannot confirm the watch.
    pub(in crate::agent_runtime) fn steering_consumption_turn_current(
        &self,
        session: &str,
        generation: u64,
    ) -> bool {
        let current = self.steering_output.lock().is_ok_and(|states| {
            states
                .get(session)
                .is_some_and(|state| state.generation == generation)
        });
        current
            && self
                .by_session
                .lock()
                .is_ok_and(|routes| routes.contains_key(session))
    }
}

pub(in crate::agent_runtime) fn deliver(
    server: &AcpServer,
    session_id: &str,
    prompt: Value,
    meta: Value,
    admission: &Admission,
) -> Result<Value, ErrorInput> {
    let meta = match meta {
        Value::Object(mut meta) => {
            meta.insert("steering".into(), json!({"idleBehavior": "promptRequired"}));
            Value::Object(meta)
        }
        _ => json!({"steering": {"idleBehavior": "promptRequired"}}),
    };
    server.request_steering(
        json!({
            "sessionId": session_id,
            "prompt": prompt,
            "_meta": meta
        }),
        admission,
    )
}

pub(in crate::agent_runtime) fn release(
    server: &AcpServer,
    session_id: &str,
    boundary_id: &str,
    accepted: bool,
) -> Result<(), ErrorInput> {
    server
        .request(
            COMMIT_METHOD,
            json!({
                "sessionId": session_id, "boundaryId": boundary_id, "accepted": accepted
            }),
        )
        .map(|_| ())
}

pub(in crate::agent_runtime) fn combine(primary: ErrorInput, handling: ErrorInput) -> ErrorInput {
    let scope = ErrorScope::named("enqueue_session_message");
    let mut primary = scope.capture(primary);
    primary.handling_failed(scope.capture(handling));
    primary.into()
}

impl AcpServer {
    pub(in crate::agent_runtime) fn await_steering_output(
        &self,
        session: &str,
        admission: &Admission,
    ) -> Result<(), ErrorInput> {
        let id = self.command_id();
        let (sender, receiver) = std::sync::mpsc::channel();
        self.pending
            .lock()
            .map_err(|_| "ACP request lock poisoned")?
            .insert(id, sender);
        let result = (|| {
            let active = self
                .by_session
                .lock()
                .map_err(|_| "ACP Session route lock poisoned")?;
            if !admission.is_current() {
                return Err("The original Steering Turn ended before the output boundary".into());
            }
            let route = active
                .get(session)
                .ok_or("Steering output route already ended")?;
            route
                .send(json!({ OUTPUT_BARRIER_KEY: id }))
                .map_err(ErrorInput::source)?;
            drop(active);
            let response = receiver
                .recv_timeout(Duration::from_secs(10))
                .map_err(ErrorInput::source)?;
            if response.get(OUTPUT_BARRIER_KEY).and_then(Value::as_i64) != Some(id) {
                return Err(super::readers::closed_error(&response)
                    .map(ErrorInput::from)
                    .unwrap_or_else(|| "Steering output route closed".into()));
            }
            Ok(())
        })();
        self.pending
            .lock()
            .map_err(|_| "ACP request lock poisoned")?
            .remove(&id);
        result.map_err(|error: ErrorInput| {
            self.request_failure(error, STEERING_METHOD, Some(id), "output", Some(session))
        })
    }

    pub(in crate::agent_runtime) fn complete_steering_output(
        &self,
        value: &Value,
    ) -> Result<bool, ErrorInput> {
        let Some(id) = value.get(OUTPUT_BARRIER_KEY).and_then(Value::as_i64) else {
            return Ok(false);
        };
        if let Some(waiter) = self
            .pending
            .lock()
            .map_err(|_| "ACP request lock poisoned")?
            .remove(&id)
        {
            let _ = waiter.send(value.clone());
        }
        Ok(true)
    }
}
