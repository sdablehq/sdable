use super::AcpServer;
use sdable_core::error::{ErrorInput, ErrorScope};
use serde_json::{Value, json};
use std::time::Duration;

pub(in crate::agent_runtime) const OUTPUT_BARRIER_KEY: &str = "$sdableOutputBarrier";
pub(in crate::agent_runtime) const STEERING_METHOD: &str = "_session/steering";
pub(in crate::agent_runtime) const COMMIT_METHOD: &str = "_session/steering/commit";

pub(in crate::agent_runtime) fn deliver(
    server: &AcpServer,
    session_id: &str,
    prompt: Value,
    meta: Value,
) -> Result<Value, ErrorInput> {
    let meta = match meta {
        Value::Object(mut meta) => {
            meta.insert("steering".into(), json!({"idleBehavior": "promptRequired"}));
            Value::Object(meta)
        }
        _ => json!({"steering": {"idleBehavior": "promptRequired"}}),
    };
    server.request(
        STEERING_METHOD,
        json!({
            "sessionId": session_id,
            "prompt": prompt,
            "_meta": meta
        }),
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
