use super::super::acp_transport::AcpServer;
use super::super::steering::SteeringResult;
use sdable_core::error::ErrorInput;
use serde_json::{Value, json};
use std::time::Duration;

const OUTPUT_BARRIER_KEY: &str = "$sdableOutputBarrier";
const STEERING_METHOD: &str = "_session/steering";
const COMMIT_METHOD: &str = "_session/steering/commit";

pub(super) fn deliver(
    server: &AcpServer,
    session_id: &str,
    prompt: Value,
    meta: Value,
) -> Result<SteeringResult, ErrorInput> {
    let meta = match meta {
        Value::Object(mut meta) => {
            meta.insert("steering".into(), json!({"idleBehavior": "promptRequired"}));
            Value::Object(meta)
        }
        _ => json!({"steering": {"idleBehavior": "promptRequired"}}),
    };
    let response = server.request(
        STEERING_METHOD,
        json!({
            "sessionId": session_id,
            "prompt": prompt,
            "_meta": meta
        }),
    )?;
    decode(&response)
}

pub(in crate::agent_runtime) fn decode(response: &Value) -> Result<SteeringResult, ErrorInput> {
    match (response["outcome"].as_str(), response["reason"].as_str()) {
        (Some("injected"), _) => response["boundaryId"]
            .as_str()
            .filter(|identity| !identity.is_empty())
            .map(|identity| SteeringResult::Injected {
                boundary_id: identity.to_owned(),
            })
            .ok_or_else(|| {
                ErrorInput::message("Steering receipt is missing its native boundary identity")
            }),
        (Some("promptRequired"), Some("noRunningTurn")) => Ok(SteeringResult::NoRunningTurn),
        (Some("promptRequired"), Some("unsupportedContent")) => {
            Ok(SteeringResult::UnsupportedContent)
        }
        _ => Err(sdable_core::error::ErrorInput::message(format!(
            "Steering result is unknown: {response}"
        ))),
    }
}

pub(super) fn release_boundary(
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
                return Err(
                    super::super::acp_transport::readers::closed_error(&response)
                        .map(ErrorInput::from)
                        .unwrap_or_else(|| "Steering output route closed".into()),
                );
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
