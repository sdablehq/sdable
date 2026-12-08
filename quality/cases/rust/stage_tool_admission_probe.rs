#![cfg(test)]

fn main() {
    if let Some(code) = sdable_desktop_lib::run_resource_owner() {
        std::process::exit(code);
    }
    if let Some(code) = sdable_desktop_lib::run_cleanup_worker() {
        std::process::exit(code);
    }
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--ready-handoff")) {
        sdable_desktop_lib::definition_command_probe::run_ready_handoff_probe();
    } else {
        sdable_desktop_lib::definition_command_probe::run_stage_tool_admission();
    }
}
