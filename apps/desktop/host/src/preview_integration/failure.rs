use sdable_core::error::{ErrorInput, ErrorScope, ScopedError};

#[derive(Clone, Copy)]
pub(super) enum IntegrationFailure {
    Workspace,
    PlannerUnavailable,
    PlannerFailed,
    Protocol,
    UnsafePath,
    StaleMaterial,
}

impl IntegrationFailure {
    fn scope(self) -> ErrorScope {
        ErrorScope::named(match self {
            Self::Workspace => "previewIntegrationWorkspace",
            Self::PlannerUnavailable => "previewIntegrationPlannerUnavailable",
            Self::PlannerFailed => "previewIntegrationPlannerFailed",
            Self::Protocol => "previewIntegrationProtocol",
            Self::UnsafePath => "previewIntegrationUnsafePath",
            Self::StaleMaterial => "previewIntegrationStaleMaterial",
        })
    }

    pub(super) fn message(self, detail: impl Into<String>) -> ScopedError {
        self.scope().message(detail)
    }

    pub(super) fn source(self, source: impl Into<ErrorInput>) -> ScopedError {
        self.scope().capture(source)
    }
}
