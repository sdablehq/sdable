#![cfg(test)]
#![allow(
    clippy::disallowed_methods,
    reason = "Finite fixtures invoke the produced Service command and prepare a real Git repository."
)]
use super::*;

#[test]
fn non_git_service_keeps_original_directory_and_literal_arguments() {
    let root = tempfile::tempdir().unwrap();
    let registry = PreviewBundleRegistry::new(root.path().join("bundles"), None, String::new());
    let command = tauri::async_runtime::block_on(registry.service_command(
        &crate::service_bundle::tests::node_executable(),
        &[
            "-e".into(),
            "process.stdout.write(process.argv[1])".into(),
            "literal; not interpreted".into(),
        ],
        Some(root.path()),
        false,
    ));
    let mut command = command.unwrap();
    assert_eq!(command.get_current_dir(), None);
    let output = command.output().unwrap();
    assert!(output.status.success());
    assert_eq!(output.stdout, b"literal; not interpreted");
}

#[test]
fn git_service_and_release_build_commands_without_an_agent_configuration() {
    let root = tempfile::tempdir().unwrap();
    assert!(
        Command::new("git")
            .args(["init", "-b", "main"])
            .arg(root.path())
            .output()
            .unwrap()
            .status
            .success()
    );
    let registry = PreviewBundleRegistry::new(root.path().join("bundles"), None, String::new());
    for cleanup in [false, true] {
        let mut command = tauri::async_runtime::block_on(registry.service_command(
            &crate::service_bundle::tests::node_executable(),
            &[
                "-e".into(),
                "process.stdout.write(process.argv[1])".into(),
                "original-service-command".into(),
            ],
            Some(root.path()),
            cleanup,
        ))
        .unwrap();
        let output = command.output().unwrap();
        assert!(output.status.success());
        assert_eq!(output.stdout, b"original-service-command");
    }
}
