use sdable_core::{
    checks::*,
    error::{ErrorInput, ErrorScope},
};
pub(crate) fn settled(
    id: impl Into<String>,
    title: impl Into<String>,
    conclusion: CheckConclusion,
) -> CheckItem {
    CheckItem {
        id: id.into(),
        title: title.into(),
        state: CheckState::Settled { conclusion },
    }
}
pub(crate) fn condition(
    id: impl Into<String>,
    title: impl Into<String>,
    passed: bool,
    code: &str,
    message: &str,
) -> CheckItem {
    settled(
        id,
        title,
        if passed {
            CheckConclusion::Passed
        } else {
            CheckConclusion::Blocked {
                reason: CheckReason::new(code, message),
            }
        },
    )
}
pub(crate) fn failed(
    id: impl Into<String>,
    title: impl Into<String>,
    scope: &'static str,
    error: ErrorInput,
) -> CheckItem {
    let error = crate::response::transport_error(ErrorScope::named(scope), error);
    settled(
        id,
        title,
        CheckConclusion::Failed {
            error: CheckFailure::from(&error),
        },
    )
}
pub(crate) fn not_run(
    id: impl Into<String>,
    title: impl Into<String>,
    dependencies: &[&str],
) -> CheckItem {
    CheckItem {
        id: id.into(),
        title: title.into(),
        state: CheckState::NotRun {
            reason: CheckReason::new("notChecked", "This observation has not been checked"),
            dependencies: dependencies.iter().map(|id| (*id).into()).collect(),
        },
    }
}
pub(crate) fn diagnostic(
    id: impl Into<String>,
    title: impl Into<String>,
    value: &serde_json::Value,
) -> Option<CheckItem> {
    serde_json::from_value::<CheckFailure>(value.clone())
        .ok()
        .map(|error| settled(id, title, CheckConclusion::Failed { error }))
}
