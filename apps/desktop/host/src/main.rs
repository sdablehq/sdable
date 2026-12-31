fn main() {
    if let Some(code) = sdable_desktop_lib::run_diagnostic_summary() {
        std::process::exit(code);
    }
    if let Some(code) = sdable_desktop_lib::run_cleanup_worker() {
        std::process::exit(code);
    }
    if let Some(code) = sdable_desktop_lib::run_resource_owner() {
        std::process::exit(code);
    }
    if let Some(code) = sdable_desktop_lib::run_storage_manifest() {
        std::process::exit(code);
    }
    if let Some(code) = sdable_desktop_lib::run_workspace_worker() {
        std::process::exit(code);
    }
    sdable_desktop_lib::run()
}
