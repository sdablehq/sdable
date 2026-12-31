//! Separate an ordinary trusted operation from a push approved for a known
//! set of hooks. Configuration and file contents are identity inputs.
use super::*;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

const PUSH: [&str; 2] = ["pre-push", "reference-transaction"];

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ConfiguredHook {
    pub command: String,
    pub events: Vec<String>,
    pub disabled: bool,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PushHooks {
    pub files: Vec<PathBuf>,
    pub configured: BTreeMap<String, ConfiguredHook>,
    pub digest: String,
}

impl Repository {
    /// None denotes an inconclusive probe. A file-only fallback cannot
    /// establish absence on a runtime supporting configured hooks.
    pub fn checkout_hook(&self, legacy: bool) -> Result<Option<bool>> {
        crate::query::checkout_hook(self.root(), legacy, |args| {
            self.output(Access::Read, args, None)
        })
        .map_err(crate::query::native_error)
    }
    pub(crate) fn settings(&self, pattern: &str) -> Result<Vec<(String, Option<String>)>> {
        let out = self.output(
            Access::Read,
            &["config", "--null", "--get-regexp", pattern],
            None,
        )?;
        if out.status.code() == Some(1) && out.stdout.is_empty() {
            return Ok(Vec::new());
        }
        if !out.status.success() {
            return Err(Failure::exit("config", out));
        }
        crate::refs::parse_settings(&out.stdout).map_err(invalid)
    }
    fn configured_hooks(&self) -> Result<BTreeMap<String, ConfiguredHook>> {
        let mut hooks = BTreeMap::<String, ConfiguredHook>::new();
        for (k, v) in self.settings(r"^hook\..+\.(event|command|enabled)$")? {
            let (name, key) = k
                .strip_prefix("hook.")
                .and_then(|s| s.rsplit_once('.'))
                .ok_or_else(|| invalid("invalid hook section"))?;
            let hook = hooks.entry(name.to_owned()).or_default();
            match key {
                "enabled" => {
                    hook.disabled = v.is_some_and(|s| {
                        matches!(
                            s.to_ascii_lowercase().as_str(),
                            "false" | "" | "0" | "no" | "off"
                        )
                    })
                }
                "command" => hook.command = v.unwrap_or_default(),
                "event" => match v.as_deref() {
                    None => return Err(invalid("ambiguous configured hook event")),
                    Some("") => hook.events.clear(),
                    Some(e) => hook.events.push(e.to_owned()),
                },
                _ => return Err(invalid("unknown hook setting")),
            }
        }
        Ok(hooks)
    }
    fn push_plan(
        &self,
        settings: &BTreeMap<String, ConfiguredHook>,
    ) -> Result<(PushHooks, BTreeMap<String, PathBuf>)> {
        let mut files = Vec::new();
        let mut scripts = BTreeMap::new();
        let mut hash = Sha256::new();
        for event in PUSH {
            if let Some(hook) = self.hook_file(event)?
                && hook.executable
            {
                let dir = hook
                    .path
                    .parent()
                    .ok_or_else(|| invalid("invalid hook location"))?;
                let mut paths = vec![hook.path.clone()];
                // A hooks shim may load the adjacent runner and the project script one level up.
                let runner = dir.join("h");
                if runner.try_exists()? {
                    paths.push(runner);
                    if let Some(parent) = dir.parent()
                        && parent.join(event).try_exists()?
                    {
                        paths.push(parent.join(event));
                    }
                }
                for path in paths {
                    if !fs::metadata(&path)?.is_file() {
                        return Err(invalid("invalid hook file"));
                    }
                    hash.update(path.as_os_str().as_encoded_bytes());
                    hash.update([0]);
                    hash.update(Sha256::digest(fs::read(&path)?));
                    files.push(path);
                }
                scripts.insert(event.to_owned(), hook.path);
            }
        }
        let mut configured = BTreeMap::new();
        for (name, h) in settings {
            if !h.disabled && h.events.iter().any(|event| PUSH.contains(&event.as_str())) {
                hash.update(format!("{name:?} {h:?}\n"));
                configured.insert(name.clone(), h.clone());
            }
        }
        Ok((
            PushHooks {
                files,
                configured,
                digest: format!("{:x}", hash.finalize()),
            },
            scripts,
        ))
    }
    pub fn push_hooks(&self) -> Result<PushHooks> {
        self.push_plan(&self.configured_hooks()?).map(|v| v.0)
    }
    pub fn push_approved(
        &self,
        plan: &crate::remote::Push<'_>,
        digest: &str,
    ) -> Result<crate::remote::Publication> {
        let mut restricted = self.restricted_checkout();
        restricted.push_digest = Some(digest.to_owned());
        restricted.push(plan)
    }
    pub(super) fn limit_hooks(
        &self,
        cmd: &mut Command,
        verb: &str,
    ) -> Result<Option<tempfile::TempDir>> {
        let settings = self.configured_hooks()?;
        let mut allow = BTreeMap::new();
        let mut directory = None;
        let approval = if verb == "push" {
            self.push_digest.as_ref()
        } else {
            None
        };
        if let Some(expected) = approval {
            let (plan, hooks) = self.push_plan(&settings)?;
            if plan.digest != *expected {
                return Err(invalid("push hook approval expired"));
            }
            allow = plan.configured;
            if !hooks.is_empty() {
                let temp = tempfile::tempdir()?;
                for (name, file) in hooks {
                    let file = file
                        .to_str()
                        .ok_or_else(|| invalid("unsupported hook path"))?;
                    #[cfg(windows)]
                    let file = file.replace('\\', "/");
                    let shim = temp.path().join(name);
                    fs::write(
                        &shim,
                        format!("#!/bin/sh\nexec '{}' \"$@\"\n", file.replace('\'', "'\\''")),
                    )?;
                    #[cfg(unix)]
                    {
                        use std::os::unix::fs::PermissionsExt;
                        fs::set_permissions(&shim, fs::Permissions::from_mode(0o700))?;
                    }
                }
                let mut key = OsString::from("core.hooksPath=");
                key.push(temp.path());
                cmd.arg("-c").arg(key);
                directory = Some(temp);
            }
        }
        for name in settings.keys() {
            if !allow.contains_key(name.as_str())
                && !(approval.is_some()
                    && PUSH.contains(&name.as_str())
                    && settings[name].events.is_empty())
            {
                cmd.arg("-c").arg(format!("hook.{name}.enabled=false"));
            }
        }
        for event in [
            "post-checkout",
            "post-merge",
            "post-rewrite",
            "post-index-change",
            "pre-auto-gc",
            "pre-push",
            "reference-transaction",
        ] {
            if approval.is_none() || !PUSH.contains(&event) {
                cmd.arg("-c").arg(format!("hook.{event}.enabled=false"));
            }
        }
        Ok(directory)
    }
}
