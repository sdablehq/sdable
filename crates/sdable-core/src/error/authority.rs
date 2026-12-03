use super::{ErrorScope, ScopedError};
use crate::authority::AuthorityError;

impl From<AuthorityError> for ScopedError {
    fn from(error: AuthorityError) -> Self {
        let scope = match error.root_failure() {
            AuthorityError::StaleRevision { .. } => "changeStaleRevision",
            AuthorityError::EmptyChangeTitle => "changeTitleRequired",
            AuthorityError::ChangeNotFound(_) => "changeNotRegistered",
            AuthorityError::HistoryVersionChanged { .. } => "historyVersionChanged",
            AuthorityError::HistoryActionTypeConflict { .. } => "historyActionTypeConflict",
            AuthorityError::CleanupConflict { .. } => "changeCleanupConflict",
            AuthorityError::CleanupRequestNotFound(_) => "changeCleanupRequestNotFound",
            _ => "changeAuthorityRejected",
        };
        let mut failure = ErrorScope::named(scope).source(error.clone());
        if failure.context == serde_json::json!({}) {
            failure.context = match error.root_failure() {
                AuthorityError::StaleRevision { expected, actual } => {
                    serde_json::json!({"expected": expected, "actual": actual})
                }
                AuthorityError::HistoryVersionChanged { expected, actual } => {
                    serde_json::json!({"expected": expected, "actual": actual})
                }
                AuthorityError::HistoryActionTypeConflict {
                    execution_id,
                    expected,
                    actual,
                } => {
                    serde_json::json!({"executionId":execution_id,"expected":expected,"actual":actual})
                }
                AuthorityError::CleanupConflict {
                    request,
                    attempt,
                    diagnostic,
                } => {
                    serde_json::json!({"request": request, "attempt": attempt, "diagnostic": diagnostic})
                }
                AuthorityError::CleanupRequestNotFound(request_key) => {
                    serde_json::json!({"requestKey": request_key})
                }
                root => serde_json::json!({"variant": format!("{root:?}")}),
            };
        }
        failure
    }
}
