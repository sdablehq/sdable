#![cfg(test)]
use super::{
    configure_managed_agent_command, minimizes_instead_of_closing, restores_main_window_on_reopen,
};

#[test]
fn only_the_main_product_window_minimizes_on_close_request() {
    assert!(minimizes_instead_of_closing("main"));
    assert!(!minimizes_instead_of_closing("preview"));
}

#[test]
fn dock_reopen_restores_a_main_window_when_none_is_visible() {
    assert!(restores_main_window_on_reopen(false));
    assert!(!restores_main_window_on_reopen(true));
}

#[test]
fn managed_agent_processes_are_explicitly_non_interactive() {
    let mut command = std::process::Command::new("agent");
    configure_managed_agent_command(&mut command);
    assert!(
        command
            .get_envs()
            .any(|(key, value)| key == "CI" && value == Some(std::ffi::OsStr::new("true")))
    );
}
