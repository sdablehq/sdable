#[cfg(feature = "native-acceptance-test-support")]
#[path = "native_preview/acceptance_test_support.rs"]
mod acceptance;
#[cfg(any(test, feature = "native-acceptance-test-support"))]
mod acceptance_resources;
mod approval;
pub(crate) mod capabilities;
pub(crate) mod channel;
#[cfg(windows)]
mod windows_consent;
pub(crate) use approval::{ConnectionApproval, confirm_connection};
mod indicator;
mod permissions;
mod runtime;
#[cfg(any(windows, test))]
mod windows_contract;
#[cfg(windows)]
mod windows_runtime;
#[cfg(all(windows, test))]
pub(crate) use runtime::verify_transport;
mod sessions;
#[cfg(feature = "native-acceptance-test-support")]
pub(crate) use acceptance::start as start_acceptance;
pub(crate) use permissions::{
    NativePermission, NativePermissions, read_permissions, request_permission,
};
pub(crate) use runtime::with_runtime;
pub(crate) use sessions::NativeSessions;

#[cfg(all(windows, test))]
#[path = "../../../../quality/cases/rust/desktop/windows_preview_contract_tests.rs"]
mod windows_preview_contracts;
