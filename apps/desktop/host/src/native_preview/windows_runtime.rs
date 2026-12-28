//! The Host owns the SDK transport. No reusable daemon endpoint is published.
use super::{
    capabilities,
    channel::NativeChannel,
    indicator::{NativeIndicator, WindowTarget, observed_target},
    windows_contract::WindowGrant,
};
use crate::resource_owner::ResourceScope;
use sdable_core::error::ErrorInput;
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{SystemTime, UNIX_EPOCH},
};

type Interrupt = Box<dyn Fn() -> std::io::Result<()> + Send + Sync>;
#[derive(Default, Clone)]
pub(super) struct Revoke(Arc<CancelState>);
#[derive(Default)]
struct CancelState {
    cancelled: AtomicBool,
    interrupt: Mutex<Option<Interrupt>>,
    failure: Mutex<Option<String>>,
    on_loss: Mutex<Option<Box<dyn FnOnce() + Send>>>,
}
impl Revoke {
    pub(super) fn cancel(&self) {
        self.0.cancelled.store(true, Ordering::Release);
        self.interrupt();
    }
    pub(super) fn on_loss(&self, release: Box<dyn FnOnce() + Send>) {
        *self.0.on_loss.lock().unwrap_or_else(|e| e.into_inner()) = Some(release);
    }
    pub(super) fn indicator_lost(&self) {
        if self.0.cancelled.swap(true, Ordering::AcqRel) {
            return;
        }
        self.interrupt();
        let release = self
            .0
            .on_loss
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take();
        if let Some(release) = release {
            release();
        }
    }
    fn interrupt(&self) {
        if let Some(stop) = self
            .0
            .interrupt
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
        {
            // Even if Job termination fails, never accept another result.
            if let Err(error) = stop() {
                *self.0.failure.lock().unwrap_or_else(|e| e.into_inner()) = Some(error.to_string());
            }
        }
    }
    pub(super) fn check(&self) -> Result<(), ErrorInput> {
        if self.0.cancelled.load(Ordering::Acquire) {
            if let Some(error) = self
                .0
                .failure
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .as_ref()
            {
                return Err(ErrorInput::message(format!(
                    "Preview control revoked but Job termination failed: {error}"
                )));
            }
            return Err("Windows Preview control revoked".into());
        }
        Ok(())
    }
}

pub(super) struct Runtime {
    driver: PathBuf,
    pid: u32,
    birth: u64,
    output: PathBuf,
    directory: tempfile::TempDir,
    owner: ResourceScope,
    scope: Value,
    grant: WindowGrant,
    revision: u64,
    revoke: Revoke,
}
impl Runtime {
    pub(super) fn start(
        driver: &Path,
        bundle: &Path,
        node: &Path,
        manifest: &Value,
        scope: &Value,
        resource: &ResourceScope,
        revoke: Revoke,
    ) -> Result<(Self, NativeChannel), ErrorInput> {
        revoke.check()?;
        let output = PathBuf::from(
            manifest["resources"]["files"]["write"][0]["dir"]
                .as_str()
                .ok_or("Missing capture directory")?,
        );
        let read_only = *manifest == capabilities::capture_manifest(scope, &output)?;
        if !read_only && *manifest != capabilities::manifest(scope, &output)? {
            return Err("Unexpected Windows grant".into());
        }
        let directory = tempfile::tempdir()?;
        let captures = directory.path().join("captures");
        std::fs::create_dir(&captures)?;
        let policy = directory.path().join("policy.json");
        // Only the Host publishes observations. The driver cannot modify retained evidence.
        let bounded = if read_only {
            capabilities::capture_manifest(scope, &captures)?
        } else {
            capabilities::manifest(scope, &captures)?
        };
        crate::file_publication::publish_artifact(&policy, &serde_json::to_vec(&bounded)?)?;
        let sdk = bundle.join("preview-tauri/node_modules/@trycua/cua-driver/dist/index.js");
        if !node.is_absolute() || !driver.is_absolute() || !sdk.is_absolute() || !sdk.is_file() {
            return Err("Incomplete Windows CUA installation".into());
        }
        let mut command = crate::resource_owner::protocol_command(node.as_os_str());
        command.env_clear().current_dir(bundle);
        for name in [
            "SystemRoot",
            "TEMP",
            "TMP",
            "USERPROFILE",
            "LOCALAPPDATA",
            "APPDATA",
        ] {
            if let Some(value) = std::env::var_os(name) {
                command.env(name, value);
            }
        }
        command.args([
            "--input-type=module",
            "--eval",
            include_str!("private-worker.mjs"),
        ]);
        let mut channel = NativeChannel::spawn(command, Some(resource))?;
        *revoke
            .0
            .interrupt
            .lock()
            .map_err(|_| "Windows cancellation lock poisoned")? =
            Some(Box::new(channel.activity_guard().interrupt_handle()));
        revoke.check()?;
        let nonce = uuid::Uuid::new_v4().to_string();
        let ready=channel.call(json!({"action":"connectPrivate","nonce":nonce,"sdk":sdk,"policy":policy,"binaryPath":driver}))?;
        if ready["nonce"] != nonce || ready["workerPid"] != channel.pid() {
            return Err("Private CUA worker identity mismatch".into());
        }
        let pid = ready["driverPid"]
            .as_u64()
            .and_then(|n| u32::try_from(n).ok())
            .ok_or("Missing private CUA driver")?;
        let birth = channel.activity_guard().verify_child_image(pid, driver)?;
        revoke.check()?;
        Ok((
            Self {
                driver: driver.into(),
                pid,
                birth,
                output,
                directory,
                owner: resource.clone(),
                scope: scope.clone(),
                grant: Default::default(),
                revision: 0,
                revoke,
            },
            channel,
        ))
    }
    #[cfg(test)]
    pub(super) fn test_capture(&self) -> PathBuf {
        self.directory.path().join("captures/denied.png")
    }

    #[cfg(test)]
    pub(super) fn driver_generation(&self) -> (u32, u64) {
        (self.pid, self.birth)
    }

    fn check(
        &self,
        channel: &NativeChannel,
        scope: &Value,
        job: &process_supervisor::Group,
    ) -> Result<(), ErrorInput> {
        self.revoke.check()?;
        crate::resource_owner::validate_active(&self.owner)?;
        let target = WindowTarget::new(&scope["windowId"], &scope["pid"])?;
        if scope["supervisorPid"] != job.leader() {
            return Err("Unexpected Windows Preview supervisor".into());
        }
        job.member_image(job.leader())?;
        let (_, executable) = job.member_image(target.pid)?;
        if executable.canonicalize()?
            != Path::new(
                scope["executablePath"]
                    .as_str()
                    .ok_or("Missing native executable")?,
            )
            .canonicalize()?
        {
            return Err("Windows target executable changed".into());
        }
        if channel
            .activity_guard()
            .verify_child_image(self.pid, &self.driver)?
            != self.birth
            || capabilities::bind_window(scope.clone(), job)? != *scope
        {
            return Err("Windows preview generation changed".into());
        }
        Ok(())
    }
    fn capture_path(&self, args: &Value) -> Result<PathBuf, ErrorInput> {
        if !matches!(args["action"].as_str(), Some("screenshot" | "capture"))
            || args.get("inputMode").is_some_and(|v| v != "background")
        {
            return Err("Windows capture requires a background observation".into());
        }
        let path = Path::new(
            args["outputPath"]
                .as_str()
                .ok_or("Missing observation path")?,
        );
        let name = path
            .file_name()
            .and_then(|s| s.to_str())
            .ok_or("Missing observation filename")?;
        let stamp = name
            .strip_prefix("observation-")
            .and_then(|s| s.strip_suffix(".png"))
            .and_then(|s| s.parse::<u64>().ok())
            .ok_or("Invalid observation name")?;
        if name != format!("observation-{stamp}.png")
            || path
                .parent()
                .ok_or("Missing evidence root")?
                .canonicalize()?
                != self.output
            || path.try_exists()?
        {
            return Err("Invalid observation destination".into());
        }
        Ok(self.output.join(name))
    }

    pub(super) fn call(
        &mut self,
        channel: &mut NativeChannel,
        indicator: &mut Option<NativeIndicator>,
        bundle: &Path,
        change: &str,
        job: &process_supervisor::Group,
        instance: &str,
        request: Value,
    ) -> Result<Value, ErrorInput> {
        let scope = &self.scope;
        self.check(channel, scope, job)?;
        let args = &request["arguments"];
        let target = WindowTarget::new(&scope["windowId"], &scope["pid"])?;
        let capture = request["action"] == "computer";
        let destination = if capture {
            self.grant = WindowGrant::default();
            Some(self.capture_path(args)?)
        } else {
            self.grant.admit(
                &request,
                scope,
                indicator.as_ref().map(NativeIndicator::target),
            )?;
            None
        };
        match indicator {
            Some(active) => active.observe(target)?,
            None => {
                *indicator = Some(NativeIndicator::start(
                    &bundle.join("preview-tauri/preview-agent-indicator.exe"),
                    target,
                    change,
                    [self.pid, channel.pid()],
                    Some(&self.owner),
                    self.revoke.clone(),
                )?)
            }
        }
        let active = indicator.as_mut().expect("started");
        let file = self
            .directory
            .path()
            .join("captures")
            .join(format!("{}.png", uuid::Uuid::new_v4()));
        let operation = if capture {
            json!({"action":"call","name":"get_window_state","args":{"pid":target.pid,"window_id":target.window_id,"max_depth":12,"max_elements":1000,"include_screenshot":true,"screenshot_out_file":file}})
        } else {
            let mut params = args["arguments"].clone();
            params["pid"] = json!(target.pid);
            json!({"action":"call","name":args["name"],"args":params})
        };
        self.check(channel, scope, job)?;
        active.ensure_alive()?;
        let raw = channel.call(operation)?;
        self.check(channel, scope, job)?;
        active.ensure_alive()?;
        if raw["isError"] == true {
            return Err("Private CUA operation failed; reconnect and observe".into());
        }
        let value = if let Some(path) = destination {
            let metadata = file.symlink_metadata()?;
            if !metadata.is_file() || metadata.len() > 32 * 1024 * 1024 {
                return Err("Invalid CUA observation file".into());
            }
            let data = std::fs::read(&file)?;
            std::fs::remove_file(&file)?;
            let mut decoder = image::ImageReader::with_format(
                std::io::Cursor::new(&data),
                image::ImageFormat::Png,
            );
            let mut limits = image::Limits::default();
            limits.max_image_width = Some(16384);
            limits.max_image_height = Some(16384);
            limits.max_alloc = Some(128 * 1024 * 1024);
            decoder.limits(limits);
            let image = decoder.decode().map_err(|_| "Invalid CUA PNG")?;
            let mut observation = scope.clone();
            observation["instanceKey"] = json!(instance);
            observation["observedAtMs"] = json!(
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map_err(|_| "Invalid system clock")?
                    .as_millis() as u64
            );
            self.revision += 1;
            let mut state = json!({"outputDirectory":path.parent()});
            for key in [
                "pid",
                "window_id",
                "elements",
                "tree_markdown",
                "snapshot_id",
                "elements_complete",
                "background_input",
                "degraded",
                "degraded_reason",
                "escalation",
            ] {
                if let Some(value) = raw["structuredContent"].get(key) {
                    state[key] = value.clone();
                }
            }
            let result = json!({"targetObservation":observation,"url":format!("tauri://pid/{}/window/{}",target.pid,target.window_id),"outputPath":args["outputPath"],"revision":self.revision,"imageWidth":image.width(),"imageHeight":image.height(),"nativeState":state});
            observed_target(&request, &result, scope, instance)?;
            self.grant.remember(target, &raw)?;
            self.check(channel, scope, job)?;
            let mut published = tempfile::NamedTempFile::new_in(&self.output)?;
            std::io::Write::write_all(&mut published, &data)?;
            published.persist_noclobber(path).map_err(|e| e.error)?;
            result
        } else {
            if let Some(observed) = observed_target(&request, &raw, scope, instance)? {
                self.grant.remember(observed, &raw)?;
            }
            raw
        };
        active.ensure_alive()?;
        self.check(channel, scope, job)?;
        Ok(value)
    }
}
