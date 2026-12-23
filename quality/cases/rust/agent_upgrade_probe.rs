#![cfg(test)]

fn main() {
    if let Some(code) = sdable_desktop_lib::run_resource_owner() {
        std::process::exit(code);
    }
    if let Some(code) = sdable_desktop_lib::run_cleanup_worker() {
        std::process::exit(code);
    }
    sdable_desktop_lib::run_agent_upgrade();
}
