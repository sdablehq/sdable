use super::*;

pub(super) fn record_prepared_runtime(
    metadata: &mut agents::AgentMetadataCache,
    adapter: &str,
    configuration: &agents::AgentConfiguration,
    identity: agents::AgentRuntimeIdentity,
) -> Result<bool, ErrorInput> {
    let initialized = metadata.record_initialized_runtime(adapter, configuration, identity)?;
    // Only a current generation which read the selected key and initialized can publish it.
    if configuration.uses_api_key(adapter) {
        super::super::agent_authentication::record_api_key_presence(
            metadata,
            adapter,
            agents::AgentAuthenticationPreparationState::Ready,
        );
        return Ok(true);
    }
    Ok(initialized)
}

pub(super) fn settle_preparation_metadata(
    metadata: &mut agents::AgentMetadataCache,
    adapter: &str,
    authentication: Option<String>,
    result: &PreparationResult,
) -> bool {
    match result {
        Ok(_) => {
            metadata.connection_warnings.remove(adapter);
        }
        Err(error) => {
            let diagnostic = SCOPE.capture(error.clone().into_error());
            if diagnostic.context["agentConnectionStage"].is_string() {
                metadata
                    .connection_warnings
                    .insert(adapter.to_string(), diagnostic);
            }
        }
    }
    match result {
        Err(AgentPreparationError::AuthenticationRequired(_)) => {
            metadata.require_authentication(adapter);
            if let Some(authentication_id) = authentication {
                metadata.record_authentication(
                    adapter,
                    agents::AgentAuthenticationOptionStatus {
                        authentication_id,
                        state: agents::AgentAuthenticationPreparationState::Missing,
                        account: None,
                        detail: None,
                        diagnostic: None,
                    },
                );
            }
            true
        }
        Err(_) => {
            if metadata.usable_entry(adapter).is_err() {
                metadata.invalidate_models(adapter);
            }
            false
        }
        Ok(_) => false,
    }
}
