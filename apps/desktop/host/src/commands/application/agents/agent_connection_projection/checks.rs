use super::*;
use sdable_core::checks::{CheckConclusion as C, CheckItem, CheckReason, CheckState as S};
use sdable_core::error::ErrorInput;

fn blocked(code: &str, message: &str) -> S {
    S::Settled {
        conclusion: C::Blocked {
            reason: CheckReason::new(code, message),
        },
    }
}
fn pending(code: &str, message: &str, dependencies: &[&str]) -> S {
    S::NotRun {
        reason: CheckReason::new(code, message),
        dependencies: dependencies.iter().map(|id| (*id).into()).collect(),
    }
}
fn passed() -> S {
    S::Settled {
        conclusion: C::Passed,
    }
}
fn failure(error: &ErrorInput) -> S {
    crate::check_projection::failed("", "", "get_agent_catalog", error.clone()).state
}
fn diagnostic(value: &crate::response::AppResponse) -> S {
    crate::check_projection::diagnostic("", "", &serde_json::json!(value))
        .map(|item| item.state)
        .unwrap_or_else(|| {
            pending(
                "readNotAdmitted",
                "The application is closing; this read was not admitted",
                &[],
            )
        })
}
fn detail<'a>(value: &'a Option<String>, fallback: &'a str) -> &'a str {
    value.as_deref().unwrap_or(fallback)
}

pub(super) fn project(
    layers: &AgentConnectionLayers,
    observation: &super::super::agent_availability::AgentAvailabilityObservation,
    authentication_error: Option<&ErrorInput>,
    attempt: Option<&crate::agent_runtime::AgentConnectionAttemptState>,
) -> Vec<CheckItem> {
    let checking = observation.checking_source(&layers.adapter, &layers.runtime_selection);
    let node = if let Some(error) = &observation.node.diagnostic {
        failure(error)
    } else if checking {
        pending(
            "runtimeUnobserved",
            "Machine facts have not been observed",
            &[],
        )
    } else if observation.node.ready {
        passed()
    } else {
        blocked(
            "nodeUnavailable",
            detail(
                &layers.node.detail,
                "The required Node runtime is unavailable",
            ),
        )
    };
    let selected = layers
        .availability
        .options
        .iter()
        .find(|option| option.id == layers.runtime_selection);
    let availability = if checking {
        pending(
            "runtimeUnobserved",
            "The selected runtime has not been observed",
            &[],
        )
    } else if let Some(error) = selected.and_then(|option| option.diagnostic.as_ref()) {
        diagnostic(error)
    } else if selected.is_some_and(|option| option.available) {
        passed()
    } else {
        blocked(
            "runtimeUnavailable",
            detail(
                &layers.availability.detail,
                "The selected runtime is unavailable",
            ),
        )
    };
    let install = if let Some(error) = &layers.install.diagnostic {
        diagnostic(error)
    } else {
        match layers.install.state.as_str() {
            "notRequired" => S::Settled {
                conclusion: C::NotApplicable {
                    reason: CheckReason::new(
                        "notRequired",
                        "This Agent does not require a managed connector",
                    ),
                },
            },
            "ready" | "updateAvailable" => passed(),
            "repairRequired" => blocked(
                "connectorRepair",
                detail(&layers.install.detail, "The connector needs repair"),
            ),
            _ => blocked(
                "connectorMissing",
                detail(&layers.install.detail, "The connector is not installed"),
            ),
        }
    };
    let selected_auth = layers
        .authentication
        .options
        .iter()
        .find(|option| option.authentication_id == layers.authentication_selection);
    let authentication = if let Some(error) = authentication_error {
        failure(error)
    } else if let Some(error) = selected_auth.and_then(|option| option.diagnostic.as_ref()) {
        failure(error)
    } else {
        match layers.authentication.state.as_str() {
            "ready" => passed(),
            "missing" => blocked(
                "authenticationMissing",
                detail(
                    &layers.authentication.detail,
                    "Authentication is not prepared",
                ),
            ),
            "error" => pending(
                "authenticationDiagnosticUnavailable",
                detail(
                    &layers.authentication.detail,
                    "The historical authentication diagnostic was not retained",
                ),
                &[],
            ),
            _ => pending(
                "authenticationUnobserved",
                "Authentication has not been observed",
                &[],
            ),
        }
    };
    let dependencies = [
        ("node", &node),
        ("availability", &availability),
        ("install", &install),
        ("authentication", &authentication),
    ]
    .into_iter()
    .filter_map(|(id, state)| {
        (!matches!(
            state,
            S::Settled {
                conclusion: C::Passed | C::NotApplicable { .. }
            }
        ))
        .then_some(id)
    })
    .collect::<Vec<_>>();
    let connection = match attempt {
        Some(crate::agent_runtime::AgentConnectionAttemptState::Failed(error))
            if layers.connection.state != "connected" =>
        {
            failure(error)
        }
        _ if layers.connection.state == "connected" => passed(),
        Some(crate::agent_runtime::AgentConnectionAttemptState::Connecting) => S::Running,
        _ => pending(
            "connectionRequired",
            "No live connection has been established",
            &dependencies,
        ),
    };
    let capability = if layers.capability.state == "ready" {
        passed()
    } else {
        pending(
            "capabilityUnconfirmed",
            detail(
                &layers.capability.detail,
                "Conversation capabilities have not been confirmed",
            ),
            &["connection"],
        )
    };
    [
        ("node", "Node runtime", node),
        ("availability", "Agent runtime", availability),
        ("install", "Connector installation", install),
        ("authentication", "Authentication", authentication),
        ("connection", "Live connection", connection),
        ("capability", "Conversation capabilities", capability),
    ]
    .into_iter()
    .map(|(id, title, state)| CheckItem {
        id: id.into(),
        title: title.into(),
        state,
    })
    .collect()
}
