use super::*;
use sdable_core::error::ErrorScope;

pub(super) fn owned<T>(result: Result<T, ErrorInput>) -> Result<T, ErrorInput> {
    result.map_err(failure)
}

pub(super) fn failure(error: ErrorInput) -> ErrorInput {
    ErrorScope::named("previewResourceManagementFailed")
        .capture(error)
        .into()
}

pub fn prepare(scope: ResourceScope) -> Result<ResourceTicket, ErrorInput> {
    owned(super::prepare_raw(scope))
}

pub fn observe(ticket: &ResourceTicket) -> Result<ResourceView, ErrorInput> {
    owned(super::observe_raw(ticket))
}

pub(crate) fn scope_for_ticket(ticket: &ResourceTicket) -> Result<ResourceScope, ErrorInput> {
    owned(super::read(ticket).map(|record| record.scope))
}

pub(crate) fn validate_active(scope: &ResourceScope) -> Result<(), ErrorInput> {
    owned(super::read(&scope.ticket()).and_then(|record| {
        if record.scope != *scope || record.phase == ResourcePhase::Stopped {
            return Err("Preview resource is no longer active in this scope".into());
        }
        Ok(())
    }))
}

pub fn stop(ticket: &ResourceTicket, mode: CloseMode) -> Result<bool, ErrorInput> {
    owned(super::stop_raw(ticket, mode))
}

pub fn inspect(run_directory: &Path) -> Result<Option<ResourceView>, ErrorInput> {
    owned(super::inspect_raw(run_directory))
}

pub fn validate_current(run_directory: &Path) -> Result<(), ErrorInput> {
    owned(super::validate_current_raw(run_directory))
}

pub fn ticket_for_scope(scope: &ResourceScope) -> Result<ResourceTicket, ErrorInput> {
    owned(super::ticket_for_scope_raw(scope))
}

pub(crate) fn spawn_process(
    ticket: &ResourceTicket,
    command: &str,
    cwd: &Path,
    env: &[(String, String)],
    log_path: &Path,
) -> Result<ProcessIdentity, ErrorInput> {
    owned(super::spawn_process_raw(
        ticket, command, cwd, env, log_path,
    ))
}
