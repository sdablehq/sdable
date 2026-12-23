use super::*;

pub(super) fn adapter_provider(adapter: &str) -> Option<AcpProviderId> {
    match adapter {
        "codex" => Some(AcpProviderId::Codex),
        "claude" => Some(AcpProviderId::Claude),
        "opencode" => Some(AcpProviderId::OpenCode),
        _ => None,
    }
}

pub(crate) fn adapter_uses_node_runtime(adapter: &str) -> bool {
    let provider = match adapter {
        "cursor" => Some(AcpProviderId::Cursor),
        _ => adapter_provider(adapter),
    };
    provider.is_some_and(|provider| provider_definition(provider).local.uses_node_runtime())
}

pub(crate) fn supports_durable_correction(adapter: &str, custom: bool) -> bool {
    let provider = if custom {
        Some(AcpProviderId::Custom)
    } else {
        adapter_provider(adapter)
    };
    provider.is_some_and(|provider| {
        provider_definition(provider)
            .local
            .supports_durable_correction()
    })
}

#[cfg(test)]
mod tests;
