mod authority;
mod project;
pub use crate::diagnostics::{
    DiagnosticLoss, DiagnosticSourceSnapshot, ErrorDescriptor, ErrorInput, OperationRejection,
    ScopedError, diagnostic_contract,
};
pub use crate::error_catalog::{ErrorScope, catalog};
use crate::{
    action::ActionStoreError, managed_storage::StorageError, project_storage::ProjectStorageError,
    runtime::RuntimeStoreError, session::SessionError,
};

impl From<crate::authority::AuthorityError> for ErrorInput {
    fn from(value: crate::authority::AuthorityError) -> Self {
        Self::from(ScopedError::from(value))
    }
}
impl From<crate::RegistryError> for ErrorInput {
    fn from(value: crate::RegistryError) -> Self {
        Self::from(ScopedError::from(value))
    }
}
macro_rules! source_inputs {
    ($($kind:ty),+ $(,)?) => { $(impl From<$kind> for ErrorInput {
        fn from(value: $kind) -> Self { Self::source(value) }
    })+ };
}
source_inputs!(
    StorageError,
    ProjectStorageError,
    SessionError,
    RuntimeStoreError,
    ActionStoreError
);

#[macro_export]
macro_rules! module_failure {
    ($visibility:vis $name:ident, $scope:literal) => {
        #[must_use = "propagate this occurrence or handle it explicitly"]
        #[derive(Debug, Clone)]
        $visibility struct $name(pub $crate::error::ScopedError);
        impl $name {
            #[allow(dead_code)]
            $visibility fn message(detail: impl Into<String>) -> Self {
                Self($crate::error::ErrorScope::named($scope).message(detail))
            }
            #[allow(dead_code)]
            $visibility fn source(error: impl std::error::Error + Send + Sync + 'static) -> Self {
                Self($crate::error::ErrorScope::named($scope).source(error))
            }
        }
        impl From<$crate::error::ErrorInput> for $name {
            fn from(error: $crate::error::ErrorInput) -> Self { Self($crate::error::ErrorScope::named($scope).capture(error)) }
        }
        impl From<$name> for $crate::error::ScopedError {
            fn from(error: $name) -> Self { error.0 }
        }
        impl From<&'static str> for $name {
            fn from(message: &'static str) -> Self { Self::message(message) }
        }
        impl From<$crate::error::ScopedError> for $name {
            fn from(error: $crate::error::ScopedError) -> Self { Self($crate::error::ErrorScope::named($scope).propagate(error)) }
        }
        impl From<$crate::authority::AuthorityError> for $name {
            fn from(error: $crate::authority::AuthorityError) -> Self { Self::from($crate::error::ScopedError::from(error)) }
        }
        impl From<$name> for $crate::error::ErrorInput {
            fn from(error: $name) -> Self { Self::from(error.0) }
        }
        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { self.0.fmt(f) }
        }
        impl std::error::Error for $name {
            fn source(&self) -> Option<&(dyn std::error::Error + 'static)> { Some(&self.0) }
        }
    };
}
