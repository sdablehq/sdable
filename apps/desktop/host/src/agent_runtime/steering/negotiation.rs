use super::SteeringUnavailable;
use crate::agent_connectors::ConnectorLaunchMaterial;
use crate::agent_runtime::providers::{AcpProviderId, provider_definition};
use serde_json::Value;

pub(in crate::agent_runtime) fn negotiated_steering(
    provider: AcpProviderId,
    adapter: &str,
    result: &Value,
    installed: Option<&ConnectorLaunchMaterial>,
) -> Result<(), SteeringUnavailable> {
    if result.pointer("/_meta/steering/supported") != Some(&Value::Bool(true)) {
        return Err(SteeringUnavailable::NotDeclared);
    }
    if let Some(package) = crate::agent_connectors::npm_directory::managed_package(adapter) {
        let installed = installed.ok_or(SteeringUnavailable::MaterialUnknown)?;
        if package != installed.package.as_str()
            || result.pointer("/agentInfo/name").and_then(Value::as_str)
                != Some(installed.package.as_str())
            || result.pointer("/agentInfo/version").and_then(Value::as_str)
                != Some(installed.version.as_str())
        {
            return Err(SteeringUnavailable::IdentityMismatch);
        }
    }
    validate_steering_transport(provider, adapter, result)
}

pub(in crate::agent_runtime) fn validate_steering_transport(
    provider: AcpProviderId,
    adapter: &str,
    result: &Value,
) -> Result<(), SteeringUnavailable> {
    if result.pointer("/_meta/steering/supported") != Some(&Value::Bool(true)) {
        return Err(SteeringUnavailable::NotDeclared);
    }
    if let Some(package) = crate::agent_connectors::npm_directory::managed_package(adapter)
        && result.pointer("/agentInfo/name").and_then(Value::as_str) != Some(package)
    {
        return Err(SteeringUnavailable::IdentityMismatch);
    }
    provider_definition(provider)
        .local
        .verify_steering_declaration(result)
}

#[cfg(test)]
mod tests;
