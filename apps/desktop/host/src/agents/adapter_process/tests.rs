#![cfg(test)]
#![cfg(unix)]
use super::*;
use std::fs;

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "Isolated synchronous process-close fixture owns its subprocess and drives cleanup from its test root"
)]
fn initialize_error_during_exit_retires_probe_without_force() {
    if std::env::var_os("SDABLE_ISOLATED_PROBE_CLOSE_TEST").is_none() {
        let output = Command::new(std::env::current_exe().unwrap())
            .args([
                "initialize_error_during_exit_retires_probe_without_force",
                "--test-threads=1",
                "--nocapture",
            ])
            .env("SDABLE_ISOLATED_PROBE_CLOSE_TEST", "1")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{} {}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        return;
    }
    let root = tempfile::tempdir().unwrap();
    let marker = root.path().join("ready");
    let respond = root.path().join("respond");
    let marker_for_worker = marker.clone();
    let respond_for_worker = respond.clone();
    let worker = thread::spawn(move || {
        run_initialized_json_rpc_probe_blocking(
            Path::new("/bin/sh"),
            &[
                "-c",
                "trap '' TERM; IFS= read -r initialize; echo $$ > \"$1\"; while [ ! -f \"$2\" ]; do sleep 0.02; done; printf '%s\\n' '{\"id\":1,\"error\":{\"message\":\"fixture initialize failure\"}}'; while :; do sleep 0.05; done",
                "fixture",
                marker_for_worker.to_str().unwrap(),
                respond_for_worker.to_str().unwrap(),
            ],
            "{\"id\":1,\"method\":\"initialize\"}\n",
            "",
            2,
            None,
            ModelDiscoveryBudget::default(),
        )
    });
    let deadline = Instant::now() + Duration::from_secs(3);
    let pid: u32 = loop {
        if let Ok(value) = fs::read_to_string(&marker) {
            if let Ok(pid) = value.trim().parse() {
                break pid;
            }
        }
        assert!(Instant::now() < deadline);
        thread::sleep(Duration::from_millis(5));
    };
    crate::control_plane::process::begin_exit().unwrap();
    fs::write(respond, b"go").unwrap();
    let error = worker.join().unwrap().unwrap_err();
    assert!(
        error
            .as_error()
            .to_string()
            .contains("fixture initialize failure")
    );
    assert_eq!(
        error.find_source::<RpcResponseError>().unwrap().error["message"],
        "fixture initialize failure"
    );
    assert_eq!(
        unsafe { libc::kill(pid as i32, 0) },
        0,
        "protocol failure cannot implicitly force normal close"
    );
    assert!(
        crate::control_plane::process::active_process_ids()
            .unwrap()
            .contains(&pid)
    );
    assert!(
        tauri::async_runtime::block_on(crate::control_plane::process::force_close(
            Duration::from_secs(3)
        ))
        .unwrap()
        .is_empty()
    );
    assert_ne!(unsafe { libc::kill(pid as i32, 0) }, 0);
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "Standalone synchronous fixture drives the production async finite Agent probe in an async runtime"
)]
fn async_agent_probe_failure_and_explicit_retry_preserve_process_owner() {
    tauri::async_runtime::block_on(async {
        let error = run_probe(Path::new("/missing/sdable-async-probe-fixture"), &[], None)
            .await
            .unwrap_err();
        assert!(
            error
                .as_error()
                .to_string()
                .contains("could not start Agent probe"),
            "{error}",
            error = error.as_error()
        );
        let output = run_probe(
            Path::new("/bin/sh"),
            &["-c", "printf 'fixture-ready'"],
            None,
        )
        .await
        .unwrap();
        assert!(output.status.success());
        assert_eq!(output.stdout, b"fixture-ready");
    });
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "The isolated synchronous fixture owns its probe and awaits the original reader receipt and physical process cleanup."
)]
fn probe_reader_failure_keeps_one_identity_through_response_and_retirement() {
    if std::env::var_os("SDABLE_ISOLATED_PROBE_READER_TEST").is_none() {
        let output = Command::new(std::env::current_exe().unwrap())
            .args([
                "probe_reader_failure_keeps_one_identity_through_response_and_retirement",
                "--test-threads=1",
                "--nocapture",
            ])
            .env("SDABLE_ISOLATED_PROBE_READER_TEST", "1")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{} {}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        return;
    }
    let mut command = Command::new("/bin/sh");
    command
        .args(["-c", "printf '\\377\\n'; while :; do sleep 0.05; done"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .stdin(Stdio::piped());
    let mut owner = RegisteredProbe::spawn(&mut command).unwrap();
    let pid = owner.id();
    let lines = owner.lines().unwrap();
    let response = lines
        .recv_timeout(Duration::from_secs(3))
        .unwrap()
        .unwrap_err();
    let observed = tauri::async_runtime::block_on(owner.readers.last_mut().unwrap()).unwrap_err();
    let scope = sdable_core::error::ErrorScope::named("processTaskFailed");
    let response = scope.capture(response);
    let observed = scope.capture(observed);
    assert_eq!(response.error_id(), observed.error_id());
    drop(owner);
    assert!(tauri::async_runtime::block_on(
        crate::control_plane::process::wait_for_idle(Duration::from_secs(3))
    ));
    assert_ne!(unsafe { libc::kill(pid as i32, 0) }, 0);
}

#[test]
fn cli_failure_redacts_plaintext_and_json_through_response_without_losing_diagnostics() {
    use sdable_core::{error::ErrorScope, session_context::OutputLocale};
    use std::os::unix::process::ExitStatusExt;
    let stdout = format!(
        "DESCRIPTION\n{}\nunknown argument: --fixture\n",
        "help text\n".repeat(10_000)
    );
    let cases = [
        "Authorization: Bearer fixture-secret\napi_key=fixture-api-secret\nunknown argument: --fixture".to_string(),
        serde_json::json!({
            "authorization": "Bearer fixture-secret",
            "nested": {"api_key": "fixture-api-secret"},
            "message": "unknown argument: --fixture",
        }).to_string(),
    ];
    for stderr in cases {
        let output = Output {
            status: std::process::ExitStatus::from_raw(7 << 8),
            stdout: stdout.as_bytes().to_vec(),
            stderr: stderr.into_bytes(),
        };
        let error = ErrorScope::named("refresh_agent_models").capture(probe_command_failure(
            "modelCatalog",
            &output,
            Duration::from_secs(30),
        ));
        let diagnostics = error.diagnostic_data();
        let error_id = diagnostics["errorId"].clone();
        let response = crate::response::AppResponse::from_scoped_result::<(), _>(
            ErrorScope::named("refresh_agent_models"),
            OutputLocale::ZhCn,
            Err(error.clone()),
        );
        let projected = serde_json::to_value(response).unwrap();
        for visible in [
            error.technical_detail.clone(),
            error.context.to_string(),
            projected.to_string(),
        ] {
            assert!(!visible.contains("fixture-secret"), "credential leaked");
            assert!(!visible.contains("fixture-api-secret"), "API key leaked");
            assert!(visible.contains("unknown argument"));
        }
        assert!(error.technical_detail.contains("DESCRIPTION"));
        assert!(error.technical_detail.contains("[earlier output omitted]"));
        assert_eq!(error.context["exitCode"], 7);
        assert_eq!(error.context["timeoutMs"], 30_000);
        assert_eq!(error.context["stdoutTruncated"], true);
        assert_eq!(projected["data"]["errorId"], error_id);
        assert_eq!(projected["data"]["context"], error.context);
        assert_eq!(
            projected["code"],
            ErrorScope::named("internalCommandFailed")
                .descriptor()
                .code
                .get()
        );
    }
}

#[test]
#[cfg(target_os = "macos")]
fn keychain_only_reports_absence_for_not_found_and_never_echoes_rejected_content() {
    assert_eq!(keychain_result(Some(44), b"").unwrap(), None);
    assert_eq!(
        keychain_result(Some(0), b" fixture \n").unwrap().as_deref(),
        Some(" fixture ")
    );
    for code in [None, Some(1), Some(128)] {
        let failure = keychain_result(code, b"fixture").unwrap_err();
        assert!(!format!("{failure:?}").contains("fixture"));
    }
    for invalid in [
        b"".as_slice(),
        b"\n",
        b"fixture\nother\n",
        b"fixture\0",
        b"fixture\xff",
    ] {
        assert!(
            !format!("{:?}", keychain_result(Some(0), invalid).unwrap_err()).contains("fixture")
        );
    }
}
