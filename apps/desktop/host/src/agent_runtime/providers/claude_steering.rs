use super::super::acp_transport::{self, AcpServer};
use super::super::steering::{
    SteeringBoundary, SteeringDelivery, SteeringResult, SteeringUnavailable,
};
use sdable_core::error::ErrorInput;
use serde_json::{Value, json};
use std::sync::Arc;

const BOUNDARY: &str = "claudeHooks";

pub(in crate::agent_runtime) fn verify(result: &Value) -> Result<(), SteeringUnavailable> {
    let steering = result.pointer("/_meta/steering");
    if steering.and_then(|value| value.get("supported")) != Some(&Value::Bool(true)) {
        return Err(SteeringUnavailable::NotDeclared);
    }
    if steering.and_then(|value| value.get("contractVersion")) != Some(&json!(1))
        || steering
            .and_then(|value| value.get("boundary"))
            .and_then(Value::as_str)
            != Some(BOUNDARY)
    {
        return Err(SteeringUnavailable::ContractUnsupported);
    }
    if steering.and_then(|value| value.get("hostOwnedIdle")) != Some(&Value::Bool(true)) {
        return Err(SteeringUnavailable::IdleNotHostOwned);
    }
    Ok(())
}

pub(in crate::agent_runtime) fn deliver(
    server: &Arc<AcpServer>,
    session_id: &str,
    prompt: Value,
    meta: Value,
    admission: &crate::agent_runtime::supervisor::Admission,
) -> Result<SteeringDelivery, ErrorInput> {
    let response =
        acp_transport::native_steering::deliver(server, session_id, prompt, meta, admission)?;
    match decode(&response)? {
        Receipt::Injected(boundary_id) => {
            let boundary = Box::new(ClaudeSteeringBoundary {
                server: Arc::clone(server),
                session_id: session_id.to_owned(),
                boundary_id,
            });
            if let Err(primary) = server.await_steering_output(session_id, admission) {
                return Err(match boundary.release(false) {
                    Ok(()) => primary,
                    Err(secondary) => acp_transport::native_steering::combine(primary, secondary),
                });
            }
            Ok(SteeringDelivery::injected(boundary))
        }
        Receipt::NoRunningTurn => Ok(SteeringDelivery::without_native(
            SteeringResult::NoRunningTurn,
        )),
        Receipt::UnsupportedContent => Ok(SteeringDelivery::without_native(
            SteeringResult::UnsupportedContent,
        )),
    }
}

enum Receipt {
    Injected(String),
    NoRunningTurn,
    UnsupportedContent,
}

fn decode(response: &Value) -> Result<Receipt, ErrorInput> {
    if response.get("boundary").and_then(Value::as_str) != Some(BOUNDARY) {
        return Err(ErrorInput::message(
            "Steering receipt does not belong to the Claude native boundary",
        ));
    }
    match (response["outcome"].as_str(), response["reason"].as_str()) {
        (Some("injected"), _) => response["boundaryId"]
            .as_str()
            .filter(|identity| !identity.is_empty())
            .map(|identity| Receipt::Injected(identity.to_owned()))
            .ok_or_else(|| {
                ErrorInput::message("Steering receipt is missing its native boundary identity")
            }),
        (Some("promptRequired"), Some("noRunningTurn")) => Ok(Receipt::NoRunningTurn),
        (Some("promptRequired"), Some("unsupportedContent")) => Ok(Receipt::UnsupportedContent),
        _ => Err(ErrorInput::message(format!(
            "Steering result is unknown: {response}"
        ))),
    }
}

struct ClaudeSteeringBoundary {
    server: Arc<AcpServer>,
    session_id: String,
    boundary_id: String,
}

impl SteeringBoundary for ClaudeSteeringBoundary {
    fn release(self: Box<Self>, accepted: bool) -> Result<(), ErrorInput> {
        acp_transport::native_steering::release(
            &self.server,
            &self.session_id,
            &self.boundary_id,
            accepted,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn receipt(boundary: &str) -> Value {
        json!({"outcome": "injected", "boundaryId": "first", "boundary": boundary})
    }

    #[test]
    fn claude_only_consumes_receipts_from_its_own_native_boundary() {
        assert!(matches!(
            decode(&receipt(BOUNDARY)).unwrap(),
            Receipt::Injected(identity) if identity == "first"
        ));
        for foreign in ["postModelRequest", "", "unknown"] {
            assert!(decode(&receipt(foreign)).is_err());
        }
        let mut unmarked = receipt(BOUNDARY);
        unmarked.as_object_mut().unwrap().remove("boundary");
        assert!(decode(&unmarked).is_err());
    }

    #[test]
    fn claude_declaration_requires_its_own_boundary_and_host_owned_idle() {
        let declaration = |boundary: &str| {
            json!({"_meta": {"steering": {
                "supported": true, "contractVersion": 1,
                "boundary": boundary, "hostOwnedIdle": true
            }}})
        };
        verify(&declaration(BOUNDARY)).unwrap();
        assert_eq!(
            verify(&declaration("postModelRequest")),
            Err(SteeringUnavailable::ContractUnsupported)
        );
    }
}
