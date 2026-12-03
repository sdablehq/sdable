#![cfg(test)]
use crate::{
    command_execution::CommandExecutor,
    error::{ErrorInput, ErrorScope, ScopedError},
};
use sha2::{Digest, Sha256};
use std::{
    path::PathBuf,
    process::{Command, Output},
    sync::Mutex,
    time::Duration,
};

#[cfg(unix)]
#[test]
fn selected_command_failure_keeps_source_identity_without_fallback() {
    struct FailedSelection {
        failure: ScopedError,
        attempted: Mutex<Vec<(PathBuf, Vec<std::ffi::OsString>)>>,
    }
    impl CommandExecutor for FailedSelection {
        fn output(
            &self,
            command: Command,
            _: Option<Vec<u8>>,
            _: Duration,
            _: Box<dyn Send>,
        ) -> Result<Output, ErrorInput> {
            self.attempted.lock().unwrap().push((
                PathBuf::from(command.get_program()),
                command.get_args().map(ToOwned::to_owned).collect(),
            ));
            Err(self.failure.clone().into())
        }
    }
    let folder = tempfile::tempdir().unwrap();
    let selected = folder.path().join("missing-node");
    let cli = folder.path().join("openspec/package/bin/openspec.js");
    std::fs::create_dir_all(cli.parent().unwrap()).unwrap();
    std::fs::write(&cli, "// packaged CLI placeholder").unwrap();
    std::fs::create_dir_all(folder.path().join("openspec/node_modules")).unwrap();
    std::fs::create_dir_all(folder.path().join("openspec/package")).unwrap();
    let package_json =
        r#"{"name":"@fission-ai/openspec","version":"2.1.1","engines":{"node":">=22.20.0"}}"#;
    std::fs::write(
        folder.path().join("openspec/package/package.json"),
        package_json,
    )
    .unwrap();
    let runtime_tree_digest = crate::openspec::digest_runtime_tree(
        &folder.path().join("openspec/package"),
        &folder.path().join("openspec/node_modules"),
    )
    .unwrap();
    std::fs::write(
        folder.path().join("openspec/openspec-bundle.json"),
        format!(
            r#"{{"package":"@fission-ai/openspec","version":"2.1.1","node":">=22.20.0","workflowProfile":"core","integrity":"sha512-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA","cliEntry":"openspec/package/bin/openspec.js","cliDigest":"sha256:{:x}","packageDigest":"sha256:{:x}","runtimeTreeDigest":"{}"}}"#,
            Sha256::digest(b"// packaged CLI placeholder"),
            Sha256::digest(package_json.as_bytes()),
            runtime_tree_digest
        ),
    )
    .unwrap();
    let original = ErrorScope::named("processTaskFailed")
        .source(std::io::Error::from(std::io::ErrorKind::NotFound));
    let expected = original.error_id().unwrap().to_owned();
    let executor = FailedSelection {
        failure: original,
        attempted: Mutex::new(Vec::new()),
    };
    let gateway = crate::openspec::gateway::OpenSpecGateway::for_resource(
        folder.path(),
        Some(&selected),
    )
    .unwrap();
    let failure = crate::openspec::change_operations::validate_change_gateway_mode(
        &executor,
        folder.path(),
        &gateway,
        "selected-command",
        true,
    )
    .unwrap_err();
    let forwarded = ErrorScope::named("defineChangeFailed").capture(ErrorInput::source(failure));
    assert_eq!(forwarded.error_id(), Some(expected.as_str()));
    assert_eq!(
        ErrorInput::from(forwarded)
            .find_source::<std::io::Error>()
            .unwrap()
            .kind(),
        std::io::ErrorKind::NotFound
    );
    let attempted = executor.attempted.lock().unwrap();
    assert!(!attempted.is_empty());
    assert!(attempted.iter().all(|(program, _)| program == &selected));
}
