use super::{AttemptServiceBinding, Progress, ProjectServiceDefinition};
use sdable_core::{
    action::{ActionStepStatus as Step, startup::service_key},
    runtime::{ServiceFailureKind, ServiceRuntimeState as State},
};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn dependency_failed(
    binding: &mut AttemptServiceBinding,
    diagnostics: &mut BTreeMap<String, serde_json::Value>,
) {
    binding.state = State::Failed;
    binding.failure_kind = Some(ServiceFailureKind::DependencyFailed);
    let reason = "Dependency failed before this service could start";
    binding.last_error = Some(reason.into());
    if binding.diagnostic.is_none() {
        binding.diagnostic = Some(
            diagnostics
                .entry(binding.service_id.to_string())
                .or_insert_with(|| {
                    let mut error = sdable_core::error::ErrorScope::named("previewServiceStartupFailed")
                        .message(reason);
                    error.context = serde_json::json!({
                        "serviceId": binding.service_id,
                        "attemptId": binding.attempt_id,
                        "service": binding,
                    });
                    serde_json::json!({"code": error.code, "data": error.diagnostic_data(), "message": error.technical_detail})
                })
                .clone(),
        );
    }
}

pub(super) fn services(
    definitions: &[ProjectServiceDefinition],
    bindings: &[AttemptServiceBinding],
    reported: &mut BTreeSet<String>,
    report: &mut impl FnMut(Progress),
) {
    for _ in definitions {
        for service in definitions {
            let key = service_key(service.id.as_str());
            let Some(binding) = bindings
                .iter()
                .find(|binding| binding.service_id == service.id)
            else {
                continue;
            };
            if reported.contains(&key) {
                continue;
            }
            if binding.state == State::Failed {
                report((
                    key.clone(),
                    Step::Failed,
                    binding.last_error.clone(),
                    binding
                        .diagnostic
                        .as_ref()
                        .and_then(crate::response::error_from_response),
                ));
                reported.insert(key);
                continue;
            }
            if !service.depends_on_service_ids.iter().all(|id| {
                reported.contains(&service_key(id.as_str()))
                    && bindings
                        .iter()
                        .any(|binding| &binding.service_id == id && binding.state == State::Ready)
            }) {
                continue;
            }
            if matches!(binding.state, State::Starting | State::Ready) {
                if reported.insert(format!("active:{key}")) {
                    report((key.clone(), Step::Active, None, None));
                }
                if binding.state == State::Ready {
                    report((key.clone(), Step::Completed, None, None));
                    reported.insert(key);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
