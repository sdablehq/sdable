#![cfg(test)]
use super::*;
use crate::error::{ErrorScope, ScopedError};
use crate::node_runtime::TestCommandExecutor;
use std::{fs, time::Duration};

#[cfg(unix)]
#[test]
fn explicit_path_cached_version_and_fresh_probe_are_independent_of_running_commands() {
    use std::io::Write;
    use std::process::Stdio;

    let (_first, mut configuration) =
        fixture("if [ \"$1\" = --version ]; then echo v20.1.0; else read line; node --version; fi");
    let first = configuration.execution_command().unwrap().to_owned();
    let cached = detect_node_runtime(&TestCommandExecutor, &configuration).unwrap();
    configuration.record_discovered(&cached);
    let basis = node_execution_basis(&configuration.execution_status().unwrap()).unwrap();
    let mut command = Command::new(&basis.command);
    basis.configure_command(&mut command).unwrap();
    let mut running = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();

    let (_second, next) = fixture("echo v24.2.0");
    let second = next.execution_command().unwrap().to_owned();
    configuration.add_and_select(second.clone());
    let bytes = serde_json::to_vec(&configuration).unwrap();
    let mut configuration: NodeRuntimeConfiguration = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(configuration.execution_status().unwrap().version, None);
    let fresh = detect_node_runtime(&TestCommandExecutor, &configuration).unwrap();
    assert_eq!(fresh.version.as_deref(), Some("v24.2.0"));
    assert_eq!(configuration.discovered.as_ref().unwrap().command, first);
    assert_eq!(serde_json::to_vec(&configuration).unwrap(), bytes);
    configuration.record_discovered(&fresh);
    assert_eq!(configuration.selected_command(), Some(second.as_path()));
    assert_eq!(
        configuration.execution_status().unwrap().version,
        fresh.version
    );
    assert_eq!(basis.command, first);
    writeln!(running.stdin.take().unwrap(), "resume").unwrap();
    let output = running.wait_with_output().unwrap();
    assert!(output.status.success());
    assert_eq!(output.stdout, b"v20.1.0\n");
}

#[cfg(unix)]
fn fixture(body: &str) -> (tempfile::TempDir, NodeRuntimeConfiguration) {
    use std::os::unix::fs::PermissionsExt;
    let directory = tempfile::tempdir().unwrap();
    let node = directory.path().join("node");
    fs::write(&node, format!("#!/bin/sh\n{body}\n")).unwrap();
    fs::set_permissions(&node, fs::Permissions::from_mode(0o755)).unwrap();
    let mut configuration = NodeRuntimeConfiguration::default();
    configuration.select(Some(node));
    (directory, configuration)
}

fn diagnostic(error: &ErrorInput) -> serde_json::Value {
    error
        .find_source::<ScopedError>()
        .unwrap()
        .diagnostic_data()
}

#[cfg(unix)]
#[test]
fn strict_check_distinguishes_observed_and_invalid_versions_and_retries() {
    let (_directory, configuration) = fixture("printf 'v20.18.9\\n'");
    let node = configuration.selected_command().unwrap();
    let old = detect_node_runtime(&TestCommandExecutor, &configuration).unwrap();
    assert!(old.available);
    assert!(old.supported);
    assert_eq!(old.version.as_deref(), Some("v20.18.9"));
    for value in [
        "",
        "garbage",
        "v20.19.0garbage",
        "v20.19.0.1",
        "+20.19.0",
        "20.19.0-",
        "20.19.0+",
    ] {
        fs::write(node, format!("#!/bin/sh\nprintf '{value}\\n'\n")).unwrap();
        let failure = detect_node_runtime(&TestCommandExecutor, &configuration).unwrap_err();
        let data = diagnostic(&failure);
        assert_eq!(data["context"]["runtimeProbe"]["stage"], "parse");
        assert_eq!(data["context"]["runtimeProbe"]["exitCode"], 0);
        assert_eq!(
            data["context"]["runtimeProbe"]["stdout"],
            format!("{value}\n")
        );
        assert!(probe_node_command(&TestCommandExecutor, node, "selected").is_none());
    }
    fs::write(node, "#!/bin/sh\nprintf 'v22.20.0\\n'\n").unwrap();
    assert!(
        detect_node_runtime(&TestCommandExecutor, &configuration)
            .unwrap()
            .supported
    );
}

#[cfg(unix)]
#[test]
fn exit_failure_retains_both_streams_status_deadline_and_identity_through_consumers() {
    let (_directory, configuration) =
        fixture("printf partial; printf 'actual reason' >&2; exit 17");
    let failure = detect_node_runtime(&TestCommandExecutor, &configuration).unwrap_err();
    let data = diagnostic(&failure);
    let probe = &data["context"]["runtimeProbe"];
    assert_eq!(probe["stage"], "exit");
    assert_eq!(probe["stdout"], "partial");
    assert_eq!(probe["stderr"], "actual reason");
    assert_eq!(probe["exitCode"], 17);
    assert_eq!(probe["timeoutMs"], 2000);
    assert!(!probe["exitStatus"].as_str().unwrap().is_empty());
    let propagated = ErrorScope::named("agentTurnFailed").capture(failure);
    assert_eq!(propagated.error_id(), data["errorId"].as_str());
    assert_eq!(propagated.code.get(), 90810);
    assert_eq!(propagated.diagnostic_data()["context"], data["context"]);
}

#[test]
fn missing_selected_program_preserves_native_cause_and_unknown_facts() {
    let directory = tempfile::tempdir().unwrap();
    let node = directory.path().join("missing-node");
    let mut configuration = NodeRuntimeConfiguration::default();
    configuration.select(Some(node.clone()));
    let failure = detect_node_runtime(&TestCommandExecutor, &configuration).unwrap_err();
    assert_eq!(
        failure.find_source::<std::io::Error>().unwrap().kind(),
        std::io::ErrorKind::NotFound
    );
    let data = diagnostic(&failure);
    let probe = &data["context"]["runtimeProbe"];
    assert_eq!(probe["stage"], "spawn");
    assert_eq!(probe["command"], node.to_string_lossy().as_ref());
    assert!(probe["exitStatus"].is_null());
    assert!(probe["stdout"].is_null());
    assert!(
        data["sources"]
            .as_array()
            .unwrap()
            .iter()
            .any(|source| source["rawOsError"].is_number())
    );
}

#[cfg(unix)]
#[test]
fn node_timeout_keeps_partial_output_and_two_second_deadline() {
    let (_directory, configuration) =
        fixture("printf partial; printf waiting >&2; exec /bin/sleep 5");
    let started = std::time::Instant::now();
    let failure = detect_node_runtime(&TestCommandExecutor, &configuration).unwrap_err();
    let elapsed = started.elapsed();
    let data = diagnostic(&failure);
    let probe = &data["context"]["runtimeProbe"];
    assert_eq!(probe["stage"], "timeout");
    assert_eq!(probe["timeoutMs"], 2000);
    assert_eq!(probe["stdout"], "partial");
    assert_eq!(probe["stderr"], "waiting");
    assert!(probe["exitCode"].is_null());
    assert!(elapsed >= Duration::from_secs(2));
    assert!(elapsed < Duration::from_secs(4));
}

#[test]
fn delegated_probe_retains_source_occurrence_and_original_context() {
    let mut original = ErrorScope::named("agentTurnFailed").message("owner failure");
    original.context = serde_json::json!({"owner": "scratch"});
    let id = original.error_id().unwrap().to_string();
    struct Failed(crate::error::ScopedError);
    impl CommandExecutor for Failed {
        fn output(
            &self,
            _: Command,
            _: Option<Vec<u8>>,
            _: Duration,
            _: Box<dyn Send>,
        ) -> Result<std::process::Output, ErrorInput> {
            Err(self.0.clone().into())
        }
    }
    let executor = Failed(original);
    let mut configuration = NodeRuntimeConfiguration::default();
    configuration.select(Some(PathBuf::from("owned-node")));
    let failure = detect_node_runtime(&executor, &configuration).unwrap_err();
    let data = diagnostic(&failure);
    assert_eq!(data["errorId"], id);
    assert_eq!(data["context"]["owner"], "scratch");
    assert_eq!(data["context"]["runtimeProbe"]["stage"], "execute");
}

#[test]
fn valid_node_prerelease_and_build_identifiers_remain_recognized() {
    assert_eq!(
        parse_node_version("v24.0.0-nightly20251001+build.1"),
        Some((24, 0, 0))
    );
    assert_eq!(
        parse_stable_node_version("v24.0.0+build.1"),
        Some((24, 0, 0))
    );
    assert_eq!(
        parse_stable_node_version("v24.0.0-nightly20251001+build.1"),
        None
    );
    for invalid in ["20.19.0foo", "20.19.0-01", "20.19.0+x+y", "020.19.0"] {
        assert_eq!(parse_node_version(invalid), None, "{invalid}");
    }
}

#[cfg(unix)]
#[test]
fn candidate_path_alias_reuses_the_observed_node_version() {
    let (directory, configuration) =
        fixture("printf 'version\\n' >> \"$0.calls\"; printf v22.20.0");
    let observed = detect_node_runtime(&TestCommandExecutor, &configuration).unwrap();
    let alias = directory.path().join("node-alias");
    std::os::unix::fs::symlink(configuration.selected_command().unwrap(), &alias).unwrap();
    let candidate =
        probe_node_candidate(&TestCommandExecutor, &alias, "added", Some(&observed)).unwrap();
    assert_eq!(candidate.command.as_deref(), alias.to_str());
    assert_eq!(candidate.version, observed.version);
    assert_eq!(candidate.source.as_deref(), Some("added"));
    assert_eq!(
        std::fs::read_to_string(directory.path().join("node.calls")).unwrap(),
        "version\n"
    );
    assert!(!directory.path().join("node-alias.calls").exists());
}

#[test]
fn configured_path_and_discovered_entry_execute_without_a_version_gate() {
    let selected = std::env::current_exe().unwrap();
    let mut configuration = NodeRuntimeConfiguration::default();
    configuration.select(Some(selected));
    assert_eq!(
        node_execution_basis(&configuration.execution_status().unwrap())
            .unwrap()
            .version,
        ""
    );
    let mut status = unchecked_node_status(configuration.selected_command());
    status.available = true;
    status.supported = true;
    status.version = Some("v24.0.0".into());
    configuration.record_discovered(&status);
    let bytes = serde_json::to_vec(&configuration).unwrap();
    let reopened: NodeRuntimeConfiguration = serde_json::from_slice(&bytes).unwrap();
    let confirmed = reopened.execution_status().unwrap();
    assert!(node_execution_basis(&confirmed).is_some());
    let other = std::env::current_exe()
        .unwrap()
        .with_file_name(node_runtime_probe::node_binary_name());
    configuration.select(Some(other.clone()));
    assert_eq!(
        configuration.execution_status().unwrap().command.as_deref(),
        other.to_str()
    );
}
