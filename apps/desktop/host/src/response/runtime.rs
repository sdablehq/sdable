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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn process_cause_keeps_identity_payload_and_native_source() {
        let raw = json!({"name":"Error","message":"worker failed","causes":[{
            "name":"AppError","message":"typed","code":40001,
            "data":{"errorId":"typed-occurrence","context":{"expected":1,"actual":2},"sources":[{"message":"database denied"}]},
            "causes":[{"name":"Error","message":"database denied","code":"EACCES"}]
        }],"handlingErrors":[{"message":"cleanup failed"}]});
        let error = runtime_failure(
            ErrorScope::named("previewIntegrationProtocol"),
            "worker failed",
            &raw,
        );
        assert_eq!(error.code.get(), 40001);
        assert_eq!(error.error_id(), Some("typed-occurrence"));
        let data = error.diagnostic_data();
        assert_eq!(data["context"], json!({"expected":1,"actual":2}));
        assert_eq!(data["runtimeDiagnostics"], raw);
        assert_eq!(
            std::error::Error::source(&error).unwrap().to_string(),
            "database denied"
        );
    }
    #[test]
    fn unclassified_runtime_code_is_evidence_not_a_business_code() {
        let raw = json!({"errorId":"worker-occurrence","code":"ENOENT","message":"missing","causes":[{"message":"not found"}]});
        let scope = ErrorScope::named("storageMaintenance");
        let error = runtime_failure(scope, "missing", &raw);
        assert_eq!(error.code, scope.descriptor().code);
        assert_eq!(error.error_id(), Some("worker-occurrence"));
        assert_eq!(error.diagnostic_data()["runtimeDiagnostics"], raw);
    }

    #[test]
    fn historical_typed_runtime_failure_does_not_inherit_wrapper_identity() {
        let raw = json!({"errorId":"wrapper-occurrence","message":"wrapper","causes":[{
            "code":40001,"message":"historical typed failure","data":{"context":{"revision":1}}
        }]});
        let error = runtime_failure(
            ErrorScope::named("previewIntegrationProtocol"),
            "wrapper",
            &raw,
        );
        assert_eq!(error.code.get(), 40001);
        assert_eq!(error.error_id(), None);
        assert!(error.diagnostic_data().get("errorId").is_none());
    }
}
