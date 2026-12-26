mod cli;
#[cfg(windows)]
pub(crate) use cli::relay::LaunchRelay;
#[cfg(windows)]
pub use process_supervisor::isolate_standard_pipes;
mod process;
#[cfg(windows)]
pub(crate) use process::active_job;
mod storage;

pub(crate) use storage::{format_manifest, inspect_storage};

pub(crate) use cli::PROTOCOL_VERSION;
pub use cli::run_if_requested;
pub use process::{
    CloseMode, ProcessIdentity, ProcessMember, ResourceContext, ResourcePhase, ResourceScope,
    ResourceTicket, inspect, observe, prepare, stop, ticket_for_scope,
};
pub(crate) use process::{
    ResourceObservations, SettledRunTarget, cleanup_unpublished_scope, close_helpers,
    group_members_in, observations_for_attempt, observe_run_settled, owned_group_members,
    process_identity, protocol_command, run_settled, scope_for_ticket, scopes_for_attempt,
    scopes_for_attempt_outcomes, scopes_for_project, settled_run_target, spawn_protocol,
    validate_active,
};
#[cfg(test)]
pub(crate) use process::{spawn_process, stop_owned_group, validate_current};
