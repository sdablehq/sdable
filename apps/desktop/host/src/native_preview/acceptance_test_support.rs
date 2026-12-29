use sdable_core::error::ErrorInput;
use std::{
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};
use tauri::Manager;

use super::acceptance_resources::{repository_root, repository_source, staged_driver};

pub(crate) fn start(app: &tauri::AppHandle) {
    if std::env::var("SDABLE_HOST_TASK_FAILURES_NATIVE").as_deref() == Ok("1") {
        if let Err(error) = start_host_task_failures(app) {
            crate::control_plane::task_supervisor::report(
                app,
                sdable_core::error::ErrorScope::named("hostTaskAdmissionFailed").capture(error),
            );
        }
        return;
    }
    if std::env::var("SDABLE_NATIVE_ACCEPTANCE").as_deref() != Ok("1") {
        return;
    }
    if std::env::var("SDABLE_EVIDENCE_REVIEW_NATIVE").as_deref() == Ok("1") {
        let identifier = app.config().identifier.clone();
        let app_data = app.path().app_data_dir();
        let permissions = super::read_permissions();
        submit_acceptance(app, "native_review_acceptance", move || {
            run_review(identifier, app_data, permissions)
        });
        return;
    }
    submit_acceptance(app, "native_sequence_acceptance", || {
        let root = repository_root();
        let report = root.join(".test-results/cua-native-host.log");
        let _ = std::fs::create_dir_all(report.parent().unwrap());
        let run = || -> Result<(), ErrorInput> {
            let node = std::env::var_os("SDABLE_NATIVE_ACCEPTANCE_NODE")
                .map(PathBuf::from)
                .filter(|path| path.is_absolute() && path.is_file())
                .ok_or("Acceptance requires an explicit absolute Node path")?;
            let driver = staged_driver();
            std::fs::write(&report, "Host-owned Cua native acceptance started\n")
                .map_err(ErrorInput::from)?;
            let scripts = [
                repository_source!(
                    "quality/cases/contracts/native-directory-sequence.vitest.test.ts"
                ),
                repository_source!(
                    "quality/cases/contracts/native-cua-official-loop.vitest.test.ts"
                ),
                repository_source!("quality/cases/contracts/native-cua-agent.vitest.test.ts"),
            ];
            let output = {
                let runtime = super::runtime::Runtime::start(&driver)?;
                let mut command = Command::new(&node);
                command
                    .arg(root.join("quality/node_modules/vitest/vitest.mjs"))
                    .args([
                        "run",
                        "--config",
                        "quality/vitest.config.ts",
                        "--no-file-parallelism",
                    ])
                    .args(scripts)
                    .current_dir(&root)
                    .env_remove("SDABLE_NATIVE_ACCEPTANCE")
                    .env("SDABLE_NATIVE_SEQUENCE_TEST", "1")
                    .env("SDABLE_NATIVE_CUA_SOCKET", runtime.socket())
                    .env("SDABLE_NATIVE_CUA_PID", runtime.pid().to_string());
                run_sequence_command_blocking(command)?
            };
            use std::io::Write;
            let mut file = std::fs::OpenOptions::new()
                .append(true)
                .open(&report)
                .map_err(ErrorInput::from)?;
            writeln!(file, "\nVitest native acceptance: {}", output.status)
                .map_err(ErrorInput::from)?;
            file.write_all(&output.stdout)
                .and_then(|_| file.write_all(&output.stderr))
                .map_err(ErrorInput::from)?;
            if !output.status.success() {
                return Err("Native acceptance failed; see cua-native-host.log".into());
            }
            Ok(())
        };
        let result = run();
        use std::io::Write;
        if let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&report)
        {
            let _ = writeln!(file, "\nResult: {result:?}");
        }
        result
    });
}

#[allow(
    clippy::disallowed_methods,
    reason = "Development acceptance runs on its independent synchronous thread and retains Cua ownership"
)]
fn run_sequence_command_blocking(command: Command) -> Result<std::process::Output, ErrorInput> {
    tauri::async_runtime::block_on(crate::control_plane::process::output_with_timeout_async(
        command,
        Duration::from_secs(360),
        "Native Cua acceptance",
    ))
}

fn submit_acceptance(
    app: &tauri::AppHandle,
    operation: &'static str,
    work: impl FnOnce() -> Result<(), ErrorInput> + Send + 'static,
) {
    let submitted = crate::control_plane::task_supervisor::supervisor(app).and_then(|owner| {
        let exit = app.state::<std::sync::Arc<crate::control_plane::exit::ExitCoordinator>>();
        exit.admit(|| {
            owner
                .try_submit_blocking(
                    operation,
                    crate::control_plane::task_supervisor::TaskLifetime::Work,
                    move || {
                        crate::control_plane::task_supervisor::TaskOutcome::from_scoped_result(
                            work().map_err(|error| {
                                sdable_core::error::ErrorScope::named("hostTaskSupervisionFailed")
                                    .capture(error)
                            }),
                        )
                    },
                    |outcome| async move { outcome.and_then(std::convert::identity) },
                )
                .map_err(|rejected| ErrorInput::from(rejected.error))
        })
        .map_err(|error| {
            sdable_core::error::ErrorScope::named("hostTaskAdmissionFailed").capture(error)
        })
    });
    if let Err(error) = submitted {
        crate::control_plane::task_supervisor::report(app, error);
    }
}

fn process_started(pid: u32) -> Result<String, ErrorInput> {
    let output = Command::new("/bin/ps")
        .args(["-o", "lstart=", "-p", &pid.to_string()])
        .output()
        .map_err(ErrorInput::from)?;
    let started = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if !output.status.success() || started.is_empty() {
        return Err("Native process generation could not be observed".into());
    }
    Ok(started)
}

fn run_review(
    identifier: String,
    app_data: Result<PathBuf, tauri::Error>,
    permissions: Result<super::permissions::NativePermissions, ErrorInput>,
) -> Result<(), ErrorInput> {
    let root = repository_root();
    let resource = std::env::var_os("SDABLE_TEST_RESOURCE_DIR").map(PathBuf::from);
    let result = (|| -> Result<(), ErrorInput> {
        let directory = resource
            .as_ref()
            .filter(|path| path.is_absolute() && path.is_dir())
            .ok_or("Review acceptance requires its Catalog resource directory")?;
        let permissions = serde_json::to_value(permissions?).map_err(ErrorInput::from)?;
        let app_data = app_data.map_err(ErrorInput::source)?;
        crate::file_publication::publish_cache(&directory.join("review-controller.json"), &serde_json::json!({
            "identifier":identifier,"appData":app_data,"permissions":permissions,"pid":std::process::id(),
        })).map_err(ErrorInput::from)?;
        if !identifier
            .strip_prefix("com.sdable.desktop.reviewcontrol.")
            .is_some_and(|suffix| {
                suffix.len() == 32 && suffix.bytes().all(|byte| byte.is_ascii_hexdigit())
            })
            || app_data.file_name().and_then(|name| name.to_str()) != Some(identifier.as_str())
        {
            return Err("Review acceptance requires an isolated reviewcontrol Host; the ordinary Sdable App is refused".into());
        }
        if permissions["accessibility"] != true || permissions["screenRecording"] != true {
            return Err("Isolated Review control Host requires its actual Accessibility and Screen Recording grants; no permission prompt was sent".into());
        }
        let node = std::env::var_os("SDABLE_NATIVE_ACCEPTANCE_NODE")
            .map(PathBuf::from)
            .filter(|path| path.is_absolute() && path.is_file())
            .ok_or("Review acceptance requires an explicit Node executable")?;
        let runtime = super::runtime::Runtime::start(&staged_driver())?;
        let cua = serde_json::json!({"role":"cua","supervisorPid":runtime.pid(),"supervisorStartedAt":process_started(runtime.pid())?});
        crate::file_publication::publish_cache(
            &directory.join("native.json"),
            &serde_json::json!({"schemaVersion":1,"groups":[cua]}),
        )
        .map_err(ErrorInput::from)?;
        run_review_node_blocking(&root, directory, &node, &runtime, cua)
    })();
    if let Some(directory) = resource.filter(|path| path.is_absolute() && path.is_dir()) {
        let report = match &result {
            Ok(()) => serde_json::json!({"status":"passed"}),
            Err(error) => {
                serde_json::json!({"status":"failed","message":error.as_error().to_string()})
            }
        };
        let _ = crate::file_publication::publish_cache(
            &directory.join("review-controller-result.json"),
            &report,
        );
    }
    result
}

#[allow(
    clippy::disallowed_methods,
    reason = "Development Review acceptance thread owns its synchronous Cua runtime through process completion"
)]
fn run_review_node_blocking(
    root: &Path,
    directory: &Path,
    node: &Path,
    runtime: &super::runtime::Runtime,
    cua: serde_json::Value,
) -> Result<(), ErrorInput> {
    use std::io::Write;
    let mut command = Command::new("/bin/sh");
    command
        .args([
            "-c",
            crate::control_plane::process::REGISTERED_START_GATE,
            "sdable-review-gate",
        ])
        .arg(node)
        .arg(root.join(repository_source!(
            "quality/checks/verify-evidence-review-native.ts"
        )))
        .current_dir(root)
        .env_remove("SDABLE_NATIVE_ACCEPTANCE")
        .env("SDABLE_NATIVE_CUA_SOCKET", runtime.socket());
    let receipt = directory.join("native.json");
    let output = tauri::async_runtime::block_on(
        crate::control_plane::process::output_with_registered_start_async(
            command,
            move |pid| {
                crate::file_publication::publish_cache(&receipt, &serde_json::json!({
            "schemaVersion":1,"groups":[cua,{"role":"node","supervisorPid":pid,"supervisorStartedAt":process_started(pid)?}],
        })).map_err(ErrorInput::from)
            },
            Duration::from_secs(2400),
            "isolated native Review acceptance",
        ),
    )?;
    let mut log =
        std::fs::File::create(directory.join("review-native.log")).map_err(ErrorInput::from)?;
    log.write_all(&output.stdout)
        .and_then(|_| log.write_all(&output.stderr))
        .map_err(ErrorInput::from)?;
    if !output.status.success() {
        return Err("Native Review acceptance failed; see review-native.log".into());
    }
    Ok(())
}

fn start_host_task_failures(app: &tauri::AppHandle) -> Result<(), ErrorInput> {
    let identifier = app.config().identifier.clone();
    let suffix = identifier
        .strip_prefix("com.sdable.desktop.hosttaskstest.")
        .filter(|suffix| suffix.len() == 32 && suffix.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .ok_or("Host task acceptance requires a random isolated hosttaskstest App")?;
    if std::env::var("SDABLE_HOST_TASK_NATIVE_IDENTIFIER").as_deref() != Ok(identifier.as_str()) {
        return Err("Host task acceptance identifier differs from the actual App".into());
    }
    let directory = std::env::var_os("SDABLE_HOST_TASK_NATIVE_RESOURCE_DIR")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute() && path.is_dir())
        .ok_or("Host task acceptance requires its isolated resource directory")?;
    let directory = directory.canonicalize()?;
    if directory.file_name().and_then(|name| name.to_str())
        != Some(format!("host-task-failures-{suffix}").as_str())
    {
        return Err(
            "Host task acceptance resources do not match this isolated App identity".into(),
        );
    }
    let executable = std::env::current_exe()?.canonicalize()?;
    let expected = std::env::var_os("SDABLE_HOST_TASK_NATIVE_EXECUTABLE")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute() && path.is_file())
        .ok_or("Host task acceptance requires its exact packaged executable")?
        .canonicalize()?;
    let temporary = directory
        .parent()
        .ok_or("Isolated resource directory has no parent")?;
    if executable != expected
        || !executable.starts_with(temporary)
        || !executable.components().any(|part| {
            part.as_os_str()
                .to_str()
                .is_some_and(|part| part.ends_with(".app"))
        })
    {
        return Err(
            "Host task acceptance refuses an executable outside its isolated packaged App".into(),
        );
    }
    let app_data = app.path().app_data_dir().map_err(ErrorInput::source)?;
    if app_data.file_name().and_then(|name| name.to_str()) != Some(identifier.as_str()) {
        return Err("Host task acceptance refuses non-isolated AppData".into());
    }
    let generation =
        std::env::var("SDABLE_HOST_TASK_NATIVE_GENERATION").map_err(ErrorInput::source)?;
    if generation != "first" && generation != "restart" {
        return Err("Unknown isolated Host acceptance generation".into());
    }
    crate::file_publication::publish_cache(
        &directory.join(format!("identity-{generation}.json")),
        &serde_json::json!({"identifier":identifier,"appData":app_data,"executable":executable,
            "pid":std::process::id(),"startedAt":process_started(std::process::id())?,"generation":generation}),
    )?;
    if generation == "first" {
        let resource = directory.clone();
        submit_acceptance(app, "native_host_task_failure_acceptance", move || {
            if !wait_host_acceptance_marker(
                &resource.join("inject-first"),
                Some(&resource.join("exit-first")),
            )? {
                return Ok(());
            }
            crate::file_publication::publish_cache(
                &resource.join("worker-entered.json"),
                &serde_json::json!({"pid":std::process::id(),"generation":"first"}),
            )?;
            panic!("isolated Host background failure acceptance");
        });
    }
    if generation == "first" {
        let resource = directory.clone();
        submit_acceptance(app, "native_diagnostic_io_acceptance", move || {
            if !wait_host_acceptance_marker(
                &resource.join("inject-first"),
                Some(&resource.join("exit-first")),
            )? {
                return Ok(());
            }
            let source = std::fs::File::open(resource.join("missing-native-diagnostic-resource"))
                .expect_err("isolated resource must not exist");
            let mut error =
                sdable_core::error::ErrorScope::named("agentTransportFailed").source(source);
            error.context = serde_json::json!({"operation":"native_diagnostic_io_acceptance",
                "connection":"isolated-native-io", "instanceId":format!("native:{}",std::process::id()),
                "observationId":"native-io-observation", "phase":"ResourceVerification"});
            Err(error.into())
        });
    }
    let exit_app = app.clone();
    submit_acceptance(app, "native_host_task_exit_acceptance", move || {
        wait_host_acceptance_marker(&directory.join(format!("exit-{generation}")), None)?;
        exit_app.exit(0);
        Ok(())
    });
    Ok(())
}

fn wait_host_acceptance_marker(marker: &Path, cancel: Option<&Path>) -> Result<bool, ErrorInput> {
    let deadline = std::time::Instant::now() + Duration::from_secs(600);
    while std::time::Instant::now() < deadline {
        if marker.is_file() {
            return Ok(true);
        }
        if cancel.is_some_and(Path::is_file) {
            return Ok(false);
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    Err("Isolated Host acceptance marker did not arrive within its budget".into())
}
