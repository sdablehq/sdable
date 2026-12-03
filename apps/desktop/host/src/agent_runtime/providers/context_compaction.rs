use sdable_core::session::SessionActivityKind;
use serde_json::Value;

pub(super) fn activity_kind(update: &Value) -> Option<SessionActivityKind> {
    (update
        .pointer("/_meta/contextCompaction/version")
        .and_then(Value::as_u64)
        == Some(1))
    .then_some(SessionActivityKind::ContextCompaction)
}
