use crate::agents;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ExecutionPath {
    Acp,
    OfficialSdk,
}

pub(super) fn execution_path(adapter: &str) -> ExecutionPath {
    agents::integration_definition(adapter)
        .and_then(|definition| definition.connection_protocol)
        .map(|protocol| match protocol.kind {
            agents::AgentConnectionProtocolKind::Acp => ExecutionPath::Acp,
            agents::AgentConnectionProtocolKind::OfficialSdk => ExecutionPath::OfficialSdk,
        })
        .unwrap_or(ExecutionPath::Acp)
}
