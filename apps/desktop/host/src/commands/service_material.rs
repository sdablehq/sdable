use super::*;
use sdable_core::error::ErrorInput;

pub(super) async fn validate_bundle_configuration_with_node(
    bundles: &crate::preview_bundle::PreviewBundleRegistry,
    node: &std::path::Path,
    configuration: &mut sdable_core::runtime::ProjectServiceConfiguration,
) -> Result<(), ErrorInput> {
    let result = crate::service_bundle::call(
        bundles,
        node,
        &configuration.bundle,
        serde_json::json!({"protocolVersion":1,"action":"validate","configuration":configuration.configuration,"dependencyIds":configuration.depends_on_service_ids}),
        std::time::Duration::from_secs(30),
    ).await?;
    configuration.presentation =
        serde_json::from_value(result["presentation"].clone()).map_err(ErrorInput::from)?;
    configuration.timeout_seconds =
        serde_json::from_value(result["timeoutSeconds"].clone()).map_err(ErrorInput::from)?;
    Ok(())
}

pub(super) async fn resolve_current_service(
    state: &RegistryState,
    service: &sdable_core::runtime::ProjectServiceDefinition,
) -> Result<sdable_core::runtime::ProjectServiceDefinition, ErrorInput> {
    let node = super::execution_readiness::node_execution_basis_async(state)
        .await?
        .command;
    resolve_current_service_with_node(state.preview_providers.bundles(), service, &node).await
}

pub(super) async fn resolve_current_service_with_node(
    bundles: &crate::preview_bundle::PreviewBundleRegistry,
    service: &sdable_core::runtime::ProjectServiceDefinition,
    node: &std::path::Path,
) -> Result<sdable_core::runtime::ProjectServiceDefinition, ErrorInput> {
    let _bundle_guard = bundles.service_guard(false)?;
    let mut resolved = service.clone();
    let id = crate::preview_bundle::PreviewBundleId::parse(&service.bundle.id)?;
    resolved.bundle = bundles.service_reference(id)?;
    validate_bundle_configuration_with_node(bundles, node, &mut resolved.configuration).await?;
    Ok(resolved)
}

#[cfg(test)]
mod tests;
