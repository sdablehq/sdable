#![cfg(test)]
use super::*;

#[test]
fn successful_or_interrupted_provider_output_cannot_hide_observation_failure() {
    let checkpoint = sdable_core::error::ErrorScope::named("agentTurnFailed")
        .message("checkpoint temporarily unavailable");
    let output = AgentTurnOutput {
        stopped_before_dispatch: false,
        provider_duration_ms: None,
        provider_turns: Vec::new(),
        native_tool_bindings: Vec::new(),
        tool_invocation_bindings: Vec::new(),
        provider_session_id: Some("provider-session".into()),
        provider_turn_id: Some("provider-turn".into()),
        interrupted: false,
        assistant_message: "completed answer".into(),
        parts: Vec::new(),
    };
    for interrupted in [false, true] {
        let mut output = output.clone();
        output.interrupted = interrupted;
        let failure =
            finish_observed_turn(Ok(output.clone()), Some(checkpoint.clone().into())).unwrap_err();
        assert!(
            !failure.outcome_unknown,
            "the Host rejection is a known failure"
        );
        let actual =
            sdable_core::error::ErrorScope::named("agentTurnFailed").capture(failure.into_error());
        assert_eq!(actual.error_id(), checkpoint.error_id());
        assert_eq!(actual.code, checkpoint.code);
        assert_eq!(actual.technical_detail, checkpoint.technical_detail);
        let successful = finish_observed_turn(Ok(output.clone()), None).unwrap();
        assert_eq!(successful.interrupted, interrupted);
        assert_eq!(successful.assistant_message, output.assistant_message);
    }
}

#[test]
fn final_observation_failure_keeps_checkpoint_primary_and_appends_handling_diagnostic() {
    let scope = sdable_core::error::ErrorScope::named("agentTransportFailed");
    let primary = scope.message("checkpoint write failed");
    let secondary = scope.message("final native observation failed");
    let mut error = Some(primary.clone().into());
    retain_checkpoint_error(&mut error, secondary.clone().into());
    let actual = scope.capture(error.unwrap());
    assert_eq!(actual.error_id(), primary.error_id());
    assert_eq!(actual.technical_detail, primary.technical_detail);
    assert_eq!(
        actual.diagnostic_data()["handlingErrors"][0]["data"]["errorId"],
        secondary.error_id().unwrap()
    );
}

#[test]
fn provider_failure_retains_its_identity_and_unknown_outcome_with_observation_diagnostic() {
    let scope = sdable_core::error::ErrorScope::named("agentTransportFailed");
    let provider = scope.message("provider transport failed");
    let observation = scope.message("attribution rejected");
    for unknown in [false, true] {
        let failure = if unknown {
            agents::AgentTurnFailure::unknown(provider.clone())
        } else {
            agents::AgentTurnFailure::from(ErrorInput::from(provider.clone()))
        };
        let failure =
            finish_observed_turn(Err(failure), Some(observation.clone().into())).unwrap_err();
        assert_eq!(failure.outcome_unknown, unknown);
        let actual = scope.capture(failure.into_error());
        assert_eq!(actual.error_id(), provider.error_id());
        assert_eq!(
            actual.diagnostic_data()["handlingErrors"][0]["data"]["errorId"],
            observation.error_id().unwrap()
        );
    }
}
