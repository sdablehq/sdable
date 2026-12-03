#![cfg(test)]
use super::*;

#[test]
fn provider_primary_survives_settlement_read_error_and_unwind() {
    for unwind in [false, true] {
        let primary = ErrorScope::named("agentTurnFailed").message("Provider request failed");
        let id = primary.error_id().unwrap().to_owned();
        let code = primary.code;
        let result = settle_with_primary(Some(primary), |_| -> Result<(), ErrorInput> {
            if unwind {
                panic!("settlement read unwound");
            }
            Err("settlement read failed".into())
        });
        let returned = ErrorScope::named("send_agent_message").capture(result.unwrap_err());
        assert_eq!(returned.error_id(), Some(id.as_str()));
        assert_eq!(returned.code, code);
        assert_eq!(returned.technical_detail, "Provider request failed");
        let data = returned.diagnostic_data();
        let handling = data["handlingErrors"].as_array().unwrap();
        assert_eq!(handling.len(), 1);
        assert_ne!(handling[0]["data"]["errorId"], id);
        assert!(
            handling[0]["message"]
                .as_str()
                .unwrap()
                .contains("settlement read")
        );
    }
}

#[test]
fn existing_settlement_handling_is_not_replaced_or_duplicated() {
    let primary = ErrorScope::named("agentTurnFailed").message("Provider request failed");
    let id = primary.error_id().unwrap().to_owned();
    let mut settled = primary.clone();
    settled
        .handling_failed(ErrorScope::named("errorHandlingFailed").message("receipt write failed"));
    let result = settle_with_primary(Some(primary), |_| -> Result<(), ErrorInput> {
        Err(settled.into())
    });
    let returned = ErrorScope::named("send_agent_message").capture(result.unwrap_err());
    assert_eq!(returned.error_id(), Some(id.as_str()));
    assert_eq!(
        returned.diagnostic_data()["handlingErrors"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(settle_with_primary(None, |_| Ok(7)).unwrap(), 7);
}
