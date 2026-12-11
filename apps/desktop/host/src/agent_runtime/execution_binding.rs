use crate::agents;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ExecutionPath {
    Acp,
    OfficialSdk,
}

pub(crate) fn execution_path(adapter: &str) -> ExecutionPath {
    agents::integration_definition(adapter)
        .and_then(|definition| definition.connection_protocol)
        .map(|protocol| match protocol.kind {
            agents::AgentConnectionProtocolKind::Acp => ExecutionPath::Acp,
            agents::AgentConnectionProtocolKind::OfficialSdk => ExecutionPath::OfficialSdk,
        })
        .unwrap_or(ExecutionPath::Acp)
}

pub(crate) fn adapter_uses_official_sdk(adapter: &str) -> bool {
    execution_path(adapter) == ExecutionPath::OfficialSdk
}
