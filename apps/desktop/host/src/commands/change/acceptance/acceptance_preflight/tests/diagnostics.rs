#![cfg(test)]
use super::*;
use sdable_core::checks::{CheckConclusion, CheckState};
use sdable_core::error::ErrorScope;

#[test]
fn preflight_preserves_original_identity_and_secondary_handling_failure() {
    let fixture = QualificationFixture::new();
    let source = ErrorScope::named("changeAuthorityRejected").message("fixture review read failed");
    let original_id = source.error_id().map(str::to_owned).unwrap();
    let mut with_handling = source.clone();
    with_handling
        .handling_failed(ErrorScope::named("acceptFailed").message("fixture cleanup failed"));
    let failed_basis =
        |_: &sdable_core::authority::ChangeRecord| Err(ErrorInput::from(with_handling.clone()));
    let report = fixture.try_read_with_basis(&failed_basis).unwrap();
    assert!(!report.eligible);
    let review = report
        .checks
        .iter()
        .find(|check| check.id == "review")
        .unwrap();
    let CheckState::Settled {
        conclusion: CheckConclusion::Failed { error },
    } = &review.state
    else {
        panic!("review read failure must remain a failed check: {review:?}");
    };
    assert_eq!(error.code, source.code.get());
    assert_eq!(error.data["errorId"], original_id);
    assert!(
        error
            .data
            .to_string()
            .contains("fixture review read failed")
    );
    assert!(
        error.data["handlingErrors"]
            .to_string()
            .contains("fixture cleanup failed")
    );
    let retained_error = serde_json::to_value(error).unwrap();
    assert!(report.checks.iter().any(|check| check.id == "destination"
        && matches!(
            check.state,
            CheckState::Settled {
                conclusion: CheckConclusion::Passed
            }
        )));
    let projected = crate::response::AppResponse::from_scoped_result(
        ErrorScope::named("preflight_accept"),
        sdable_core::session_context::OutputLocale::EnUs,
        Ok::<_, ErrorInput>(report),
    );
    let native_review = projected.completed().data["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|check| check["id"] == "review")
        .unwrap();
    assert_eq!(
        native_review["state"]["conclusion"]["error"],
        retained_error
    );
    assert!(fixture.read().eligible);
}
