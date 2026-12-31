use super::{AppError, ErrorScope};
use sdable_core::action::ErrorCode;
use serde_json::{Value, json};

pub(crate) fn runtime_failure(scope: ErrorScope, summary: &str, diagnostic: &Value) -> AppError {
    fn classified(value: &Value, depth: usize) -> Option<(ErrorCode, Value, String)> {
        if depth > 32 {
            return None;
        }
        if let (Some(code), Some(data)) = (value.get("code"), value.get("data")) {
            if let Ok(code) = serde_json::from_value::<ErrorCode>(code.clone()) {
                let detail = data
                    .get("technicalDetail")
                    .and_then(Value::as_str)
                    .or_else(|| value.get("message").and_then(Value::as_str))
                    .unwrap_or("Runtime failed");
                return Some((code, data.clone(), detail.into()));
            }
        }
        value
            .get("causes")
            .and_then(Value::as_array)?
            .iter()
            .find_map(|cause| classified(cause, depth + 1))
    }
    let (code, mut data, detail) = classified(diagnostic, 0).unwrap_or_else(|| {
        let supplied_id = diagnostic
            .get("errorId")
            .and_then(Value::as_str)
            .filter(|id| !id.is_empty());
        if let Some(error_id) = supplied_id {
            let descriptor = scope.descriptor();
            (
                descriptor.code,
                json!({
                    "errorId": error_id,
                    "context": {},
                    "handlingErrors": [],
                    "module": descriptor.domain,
                    "scenario": descriptor.scenario,
                    "scopes": [{"module": descriptor.domain, "scenario": descriptor.scenario}],
                    "sources": [],
                    "technicalDetail": summary,
                }),
                summary.into(),
            )
        } else {
            let error = scope.message(summary);
            (error.code, error.diagnostic_data(), summary.into())
        }
    });
    if !data.is_object() {
        data = json!({"upstreamData": data});
    }
    data["runtimeDiagnostics"] = diagnostic.clone();
    scope.propagate(AppError::from_diagnostics(code, data, detail))
}
