use crate::resource_owner::ResourceScope;
use sdable_core::error::ErrorInput;
use serde_json::Value;
#[cfg(test)]
use serde_json::json;
use std::{
    io::Read,
    process::{Child, Command},
    thread,
    time::Instant,
};
use std::{path::Path, process::Stdio, time::Duration};

pub(crate) struct Runtime {
    child: Option<Child>,
    activity: Option<crate::control_plane::process::ProcessActivityGuard>,
    directory: tempfile::TempDir,
    endpoint: std::path::PathBuf,
}
impl Drop for Runtime {
    fn drop(&mut self) {
        if let Some(child) = self.child.as_mut() {
            child.stdin.take();
        }
        if let (Some(mut child), Some(activity)) = (self.child.take(), self.activity.take()) {
            if !activity.is_closing() {
                let _ = crate::control_plane::process::wait_owned_child(
                    &mut child,
                    Duration::from_secs(2),
                );
            }
            crate::control_plane::process::retire_owned_child(child, activity);
        }
    }
}

fn with_runtime_instance<T>(
    driver: &Path,
    resource_scope: Option<&ResourceScope>,
    operation: impl FnOnce(&Runtime) -> Result<T, ErrorInput>,
) -> Result<T, ErrorInput> {
    let runtime = Runtime::launch(driver, None, resource_scope)?;
    operation(&runtime)
}

pub(crate) fn with_runtime<T>(
    driver: &Path,
    resource_scope: Option<&ResourceScope>,
    operation: impl FnOnce(&Path) -> Result<T, ErrorInput>,
) -> Result<T, ErrorInput> {
    with_runtime_instance(driver, resource_scope, |runtime| {
        operation(&runtime.socket())
    })
}

impl Runtime {
    #[cfg(test)]
    pub(crate) fn supervisor_pid(&self) -> u32 {
        self.child.as_ref().expect("owned native runtime").id()
    }

    pub(super) fn pid(&self) -> u32 {
        self.child.as_ref().expect("owned native runtime").id()
    }
    pub(crate) fn socket(&self) -> std::path::PathBuf {
        self.endpoint.clone()
    }
    #[cfg(feature = "native-acceptance-test-support")]
    pub(crate) fn start(driver: &Path) -> Result<Self, ErrorInput> {
        Self::launch(driver, None, None)
    }
    pub(crate) fn start_bounded(
        driver: &Path,
        manifest: &Value,
        resource_scope: Option<&ResourceScope>,
    ) -> Result<Self, ErrorInput> {
        Self::launch(driver, Some(manifest), resource_scope)
    }
    fn launch(
        driver: &Path,
        manifest: Option<&Value>,
        resource_scope: Option<&ResourceScope>,
    ) -> Result<Self, ErrorInput> {
        // Having a driver package does not establish window ownership or a
        // working private channel on another target.
        if !cfg!(all(target_os = "macos", target_arch = "aarch64")) {
            return Err("Native Preview control is unavailable on this platform".into());
        }
        Self::launch_private(driver, manifest, resource_scope)
    }

    fn launch_private(
        driver: &Path,
        manifest: Option<&Value>,
        resource_scope: Option<&ResourceScope>,
    ) -> Result<Self, ErrorInput> {
        if !driver.is_file() {
            return Err("Install CUA in Settings before using native control".into());
        }
        #[cfg(not(windows))]
        let directory = tempfile::Builder::new()
            .prefix("sd-cua-")
            .tempdir_in("/tmp")
            .map_err(ErrorInput::from)?;
        #[cfg(not(windows))]
        let socket = directory.path().join("driver.sock");
        #[cfg(windows)]
        let directory = tempfile::Builder::new().prefix("sd-cua-").tempdir()?;
        #[cfg(windows)]
        let socket = std::path::PathBuf::from(format!(
            r"\\.\pipe\sdable-cua-{}",
            uuid::Uuid::new_v4().simple()
        ));
        let diagnostics =
            std::fs::File::create(directory.path().join("driver.log")).map_err(ErrorInput::from)?;
        let mut command = match resource_scope {
            Some(_) => crate::resource_owner::protocol_command(driver.as_os_str()),
            None => Command::new(driver),
        };
        command
            .args([
                "serve",
                "--embedded",
                "--parent-liveness-stdio",
                "--host-bundle-id",
                "com.sdable.desktop",
                "--socket",
            ])
            .arg(&socket)
            .env("CUA_DRIVER_EMBEDDED", "1")
            .env("CUA_DRIVER_HOST_BUNDLE_ID", "com.sdable.desktop")
            .env("CUA_DRIVER_RS_TELEMETRY_ENABLED", "false")
            .env_remove("CUA_DRIVER_PERMISSION_MODE")
            .env_remove("CUA_DRIVER_DANGEROUSLY_BYPASS_APPROVALS")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(diagnostics);
        for key in [
            "CUA_DRIVER_CAPABILITY_MANIFEST_FILE",
            "CUA_DRIVER_CAPABILITY_MANIFEST_APPROVED",
            "CUA_DRIVER_SESSION_POLICY_FILE",
            "CUA_DRIVER_SESSION_POLICY_APPROVED",
        ] {
            command.env_remove(key);
        }
        #[cfg(windows)]
        command.env(
            "CUA_DRIVER_EMBEDDED_HOST_PID",
            std::process::id().to_string(),
        );
        if let Some(manifest) = manifest {
            let path = directory.path().join("capabilities.json");
            crate::file_publication::publish_artifact(
                &path,
                &serde_json::to_vec(manifest).map_err(ErrorInput::from)?,
            )?;
            command
                .args(["--permission-mode", "bounded", "--capability-manifest"])
                .arg(path)
                .arg("--approve-capability-manifest");
        }
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            command.process_group(0);
        }
        let spawned = match resource_scope {
            Some(scope) => crate::resource_owner::spawn_protocol(&mut command, scope),
            None => crate::control_plane::process::spawn_protocol_owned(&mut command),
        };
        let (child, activity) = spawned.map_err(|e| {
            let detail = format!("Could not start Host Cua runtime: {e}", e = e.as_error());
            e.context(detail)
        })?;
        let mut runtime = Runtime {
            child: Some(child),
            activity: Some(activity),
            directory,
            endpoint: socket.clone(),
        };
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            if let Some(status) = runtime
                .child
                .as_mut()
                .expect("owned native runtime")
                .try_wait()
                .map_err(ErrorInput::from)?
            {
                let mut details = String::new();
                let _ = std::fs::File::open(runtime.directory.path().join("driver.log"))
                    .map(|file| file.take(8192).read_to_string(&mut details));
                return Err(sdable_core::error::ErrorInput::message(format!(
                    "Host Cua runtime exited {status}: {details}"
                )));
            }
            #[cfg(unix)]
            if std::os::unix::net::UnixStream::connect(&socket).is_ok() {
                break;
            }
            #[cfg(windows)]
            if let Some(mut pipe) = process_supervisor::connect_private_pipe(
                &socket,
                runtime.child.as_mut().expect("owned native runtime"),
            )? {
                super::windows_contract::confirm_host(
                    &mut pipe,
                    deadline,
                    process_supervisor::read_available,
                )?;
                break;
            }
            if Instant::now() >= deadline {
                return Err("Host Cua runtime startup timed out".into());
            }
            thread::sleep(Duration::from_millis(25));
        }
        Ok(runtime)
    }

    pub(super) fn notify_close(&mut self) {
        self.child
            .as_mut()
            .expect("owned native runtime")
            .stdin
            .take();
    }

    pub(super) fn begin_close(&self) -> Result<(), ErrorInput> {
        self.activity
            .as_ref()
            .ok_or("Native runtime registration unavailable")?
            .begin_close()
    }

    pub(super) fn wait_for_exit(&mut self, timeout: Duration) -> Result<bool, ErrorInput> {
        crate::control_plane::process::wait_owned_child(
            self.child
                .as_mut()
                .ok_or("Native runtime child unavailable")?,
            timeout,
        )
    }

    pub(super) fn force_for_exit(&mut self, timeout: Duration) -> Result<bool, ErrorInput> {
        crate::control_plane::process::force_owned_child(
            self.child
                .as_mut()
                .ok_or("Native runtime child unavailable")?,
            timeout,
        )
    }
}

#[cfg(all(test, unix))]
#[path = "../../../../../quality/cases/rust/desktop/native_preview/runtime/tests.rs"]
mod tests;

#[cfg(all(test, unix))]
mod policy_tests;

// Only the explicit acceptance test may exercise Windows transport while input
// and production startup remain disabled. No desktop or file grants are made.
#[cfg(all(windows, test))]
pub(crate) fn verify_transport(driver: &Path) -> Result<(), ErrorInput> {
    let manifest = json!({"version":3,"expires_after":"2m","idle_timeout":"1m",
        "allow":{"tools":["health_report"]},
        "resources":{"desktop":{"display":false}}});
    let mut runtime = Runtime::launch_private(driver, Some(&manifest), None)?;
    super::channel::verify_worker(&runtime)?;
    if runtime
        .child
        .as_mut()
        .ok_or("Missing CUA child")?
        .try_wait()?
        .is_some()
    {
        return Err("Embedded CUA exited before Host shutdown".into());
    }
    runtime.notify_close();
    if !runtime.wait_for_exit(Duration::from_secs(5))? {
        return Err("Embedded CUA did not exit when its lifetime channel closed".into());
    }
    if !runtime
        .child
        .as_mut()
        .ok_or("Missing CUA child")?
        .try_wait()?
        .is_some_and(|exit| exit.success())
    {
        return Err("Embedded CUA shutdown failed".into());
    }
    Ok(())
}
