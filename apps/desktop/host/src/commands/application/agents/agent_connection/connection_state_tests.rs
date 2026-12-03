#![cfg(test)]
use super::{
    AgentConnectionState, AgentPreparationError, AgentTargetPreparation, preparation_outcome,
    project_agent_connection_state,
};

#[test]
fn live_connection_is_projected_independently_from_configuration() {
    assert_eq!(
        project_agent_connection_state(true, None),
        AgentConnectionState::Connected
    );
    assert_eq!(
        project_agent_connection_state(false, None),
        AgentConnectionState::Disconnected
    );
    assert_eq!(
        project_agent_connection_state(
            false,
            Some(&crate::agent_runtime::AgentConnectionAttemptState::Connecting),
        ),
        AgentConnectionState::Connecting
    );
    assert_eq!(
        project_agent_connection_state(
            false,
            Some(&crate::agent_runtime::AgentConnectionAttemptState::Failed(
                "connection failed".into(),
            )),
        ),
        AgentConnectionState::Failed
    );
}

#[test]
fn expected_runtime_unavailability_is_distinct_from_connection_success_and_errors() {
    let unavailable = preparation_outcome(Err(AgentPreparationError::RuntimeUnavailable(
        "missing package entrypoint".into(),
    )))
    .unwrap();
    assert_eq!(unavailable, AgentTargetPreparation::RuntimeUnavailable);
    assert_eq!(
        serde_json::to_value(unavailable).unwrap(),
        "runtimeUnavailable"
    );
    let failed = preparation_outcome(Err(AgentPreparationError::Failed(
        "ACP initialize refused".into(),
    )));
    assert_eq!(
        failed.unwrap_err().as_error().to_string(),
        "ACP initialize refused"
    );
    assert_eq!(
        preparation_outcome(Ok(())).unwrap(),
        AgentTargetPreparation::Connected
    );
    assert_eq!(
        AgentPreparationError::RuntimeUnavailable("missing runtime".into())
            .into_error()
            .as_error()
            .to_string(),
        "missing runtime"
    );
}
