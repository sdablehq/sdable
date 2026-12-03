use crate::agent_connectors::ConnectorLaunchMaterial;
use crate::agents::AgentSteeringIntegration;
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::agent_runtime) enum SteeringUnavailable {
    NotDeclared,
    MaterialUnknown,
    IdentityMismatch,
    ContractUnsupported,
    IdleNotHostOwned,
    IntegrationUnverified,
}

impl std::fmt::Display for SteeringUnavailable {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        output.write_str(match self {
            Self::NotDeclared => "The ACP peer did not declare Steering support",
            Self::MaterialUnknown => "The launched Connector artifact identity is unknown",
            Self::IdentityMismatch => "ACP agentInfo differs from the launched Connector artifact",
            Self::ContractUnsupported => {
                "The ACP peer does not expose a supported Steering transport contract"
            }
            Self::IdleNotHostOwned => "The ACP peer did not declare host-owned idle behavior",
            Self::IntegrationUnverified => "The integration has no verified safe idle contract",
        })
    }
}

impl std::error::Error for SteeringUnavailable {}

pub(in crate::agent_runtime) fn negotiated_steering(
    adapter: &str,
    result: &Value,
    installed: Option<&ConnectorLaunchMaterial>,
) -> Result<(), SteeringUnavailable> {
    if result.pointer("/_meta/steering/supported") != Some(&Value::Bool(true)) {
        return Err(SteeringUnavailable::NotDeclared);
    }
    let installed = installed.ok_or(SteeringUnavailable::MaterialUnknown)?;
    if crate::agent_connectors::npm_directory::managed_package(adapter)
        != Some(installed.package.as_str())
        || result.pointer("/agentInfo/name").and_then(Value::as_str)
            != Some(installed.package.as_str())
        || result.pointer("/agentInfo/version").and_then(Value::as_str)
            != Some(installed.version.as_str())
    {
        return Err(SteeringUnavailable::IdentityMismatch);
    }
    validate_steering_transport(adapter, result)
}

pub(in crate::agent_runtime) fn validate_steering_transport(
    adapter: &str,
    result: &Value,
) -> Result<(), SteeringUnavailable> {
    if result.pointer("/_meta/steering/supported") != Some(&Value::Bool(true)) {
        return Err(SteeringUnavailable::NotDeclared);
    }
    if crate::agent_connectors::npm_directory::managed_package(adapter)
        != result.pointer("/agentInfo/name").and_then(Value::as_str)
    {
        return Err(SteeringUnavailable::IdentityMismatch);
    }
    let definition = crate::agents::integration_definition(adapter)
        .ok_or(SteeringUnavailable::IntegrationUnverified)?;
    match definition.steering {
        AgentSteeringIntegration::NativeBoundary => {
            if result
                .pointer("/_meta/steering/contractVersion")
                .and_then(Value::as_u64)
                != Some(1)
                || result
                    .pointer("/_meta/steering/boundary")
                    .and_then(Value::as_str)
                    != Some("nativeHook")
                || result.pointer("/_meta/steering/hostCommit") != Some(&Value::Bool(true))
            {
                return Err(SteeringUnavailable::ContractUnsupported);
            }
            if result.pointer("/_meta/steering/hostOwnedIdle") != Some(&Value::Bool(true)) {
                return Err(SteeringUnavailable::IdleNotHostOwned);
            }
            Ok(())
        }
        AgentSteeringIntegration::Unverified => Err(SteeringUnavailable::IntegrationUnverified),
    }
}

#[cfg(test)]
mod tests;
