fn main() {
    #[cfg(windows)]
    if let Err(error) = sdable_desktop_lib::isolate_standard_pipes() {
        eprintln!("Cannot isolate desktop protocol pipes: {error}");
        std::process::exit(1);
    }
    #[cfg(all(debug_assertions, feature = "service-contract-test-support"))]
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--sdable-web-contract"))
    {
        std::process::exit(sdable_desktop_lib::run_web_contract());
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
