use super::*;
use std::sync::Mutex;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LaunchSettings {
    pub disabled: bool,
    pub program: Option<PathBuf>,
    pub args: Vec<String>,
    pub env: BTreeMap<String, String>,
    pub restrict_environment: bool,
    pub profiles: BTreeMap<String, PathBuf>,
    pub selected_profile: Option<String>,
}

impl LaunchSettings {
    pub fn validate(&self, adapter: &str) -> Result<(), String> {
        if !matches!(adapter, "codex" | "claude" | "opencode")
            && self
                != &(Self {
                    disabled: self.disabled,
                    ..Self::default()
                })
        {
            return Err("This Agent does not accept CLI settings".into());
        }
        let valid_path =
            |path: &PathBuf| path.is_absolute() && path.to_str().is_some_and(|s| !s.contains('\0'));
        if self.program.as_ref().is_some_and(|p| !valid_path(p))
            || self
                .profiles
                .iter()
                .any(|(label, path)| label.trim().is_empty() || !valid_path(path))
            || self
                .selected_profile
                .as_ref()
                .is_some_and(|name| !self.profiles.contains_key(name))
        {
            return Err("Choose an absolute CLI path and a registered account directory".into());
        }
        for (key, value) in &self.env {
            let upper = key.to_ascii_uppercase();
            if !valid_name(key) || value.contains('\0') || reserved(&upper) {
                return Err("Invalid or reserved environment variable. Use the account and credential controls for authentication.".into());
            }
        }
        for arg in &self.args {
            let flag = arg.split('=').next().unwrap_or_default();
            if arg.contains('\0')
                || matches!(
                    flag,
                    "--" | "-m"
                        | "--model"
                        | "--permission-mode"
                        | "--dangerously-skip-permissions"
                        | "--dangerously-bypass-approvals-and-sandbox"
                        | "--yolo"
                        | "--full-auto"
                        | "-s"
                        | "--sandbox"
                        | "-a"
                        | "--ask-for-approval"
                        | "--api-key"
                        | "--token"
                        | "-c"
                        | "--config"
                        | "--settings"
                        | "--profile"
                        | "-p"
                        | "--resume"
                        | "--continue"
                )
            {
                return Err("Use Agent settings for model, credential and permission choices. Conflicting CLI arguments are not supported.".into());
            }
        }
        Ok(())
    }

    pub fn home(&self) -> Option<&Path> {
        self.profiles
            .get(self.selected_profile.as_ref()?)
            .map(PathBuf::as_path)
    }

    pub fn effective(&self) -> Self {
        let mut active = self.clone();
        active.profiles.clear();
        active.selected_profile = self.home().map(|path| path.display().to_string());
        active
    }
}

fn valid_name(key: &str) -> bool {
    !key.is_empty()
        && !key.starts_with(|c: char| c.is_ascii_digit())
        && key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn reserved(name: &str) -> bool {
    matches!(
        name,
        "HOME"
            | "CODEX_HOME"
            | "CLAUDE_CONFIG_DIR"
            | "CODEX_PATH"
            | "CLAUDE_CODE_EXECUTABLE"
            | "DEFAULT_AUTH_REQUEST"
            | "CODEX_CONFIG"
            | "INITIAL_AGENT_MODE"
            | "NODE_OPTIONS"
            | "ENV"
            | "BASH_ENV"
            | "IFS"
            | "SHELLOPTS"
    ) || [
        "SDABLE_",
        "DYLD_",
        "LD_",
        "XDG_",
        "OPENCODE_DB",
        "OPENCODE_AUTH",
        "OPENCODE_CONFIG",
    ]
    .iter()
    .any(|prefix| name.starts_with(prefix))
        || [
            "KEY",
            "TOKEN",
            "PASSWORD",
            "SECRET",
            "CREDENTIAL",
            "AUTHORIZATION",
        ]
        .iter()
        .any(|part| name.contains(part))
}

impl AgentConfiguration {
    pub fn enabled(&self, adapter: &str) -> bool {
        !self
            .launch_settings
            .get(adapter)
            .is_some_and(|settings| settings.disabled)
    }

    pub fn cli_settings(&self, adapter: &str, option: &str) -> LaunchSettings {
        let mut settings = self
            .launch_settings
            .get(adapter)
            .cloned()
            .unwrap_or_default();
        if option == CODEX_APP_RUNTIME {
            settings.program = None;
            settings.args.clear();
            settings.env.clear();
            settings.restrict_environment = false;
        }
        if self.uses_api_key(adapter) {
            settings.selected_profile = None;
        }
        settings
    }

    pub fn selected_cli(&self, adapter: &str) -> LaunchSettings {
        self.cli_settings(
            adapter,
            self.runtime_selection(adapter)
                .as_deref()
                .unwrap_or_default(),
        )
    }
}

// Managed connectors only accept a path. Give them and standalone callers the
// same immutable invocation. Keep the actual program in durable identity records.
#[derive(Default)]
pub struct CliLaunchers(Mutex<BTreeMap<String, Launcher>>);

struct Launcher {
    directory: tempfile::TempDir,
    account: BTreeMap<String, String>,
    removed: &'static [&'static str],
}

impl CliLaunchers {
    pub fn apply_account(
        &self,
        path: &Path,
        env: &mut BTreeMap<String, std::ffi::OsString>,
        removed: &mut BTreeSet<String>,
    ) -> Result<(), ErrorInput> {
        let entries = self.0.lock().map_err(|_| "Agent launcher lock poisoned")?;
        if let Some(entry) = entries
            .values()
            .find(|e| e.directory.path().join("cli") == path)
        {
            env.extend(
                entry
                    .account
                    .iter()
                    .map(|(key, value)| (key.clone(), value.into())),
            );
            removed.extend(entry.removed.iter().map(|name| name.to_string()));
        }
        Ok(())
    }

    pub fn command(
        &self,
        adapter: &str,
        settings: &LaunchSettings,
        program: &Path,
        key_auth: bool,
    ) -> Result<PathBuf, ErrorInput> {
        let mut account = BTreeMap::new();
        let mut removed: &'static [&'static str] = match (adapter, key_auth) {
            ("codex", false) => &["CODEX_API_KEY", "OPENAI_API_KEY", "DEFAULT_AUTH_REQUEST"],
            ("claude", false) => &[
                "ANTHROPIC_API_KEY",
                "ANTHROPIC_AUTH_TOKEN",
                "CLAUDE_CODE_OAUTH_TOKEN",
            ],
            ("claude", true) => &["ANTHROPIC_AUTH_TOKEN", "CLAUDE_CODE_OAUTH_TOKEN"],
            ("codex", true) => &["OPENAI_API_KEY"],
            _ => &[],
        };
        // Evaluate the allowlist in the invoking process. Terminal may have
        // exported variables the desktop process has never seen. Never pass
        // credentials through argv, even when filtering the environment.
        let mut script = String::from("#!/bin/bash -p\nset -e\n");
        if settings.restrict_environment {
            let required = match adapter {
                "codex" => {
                    "CODEX_HOME|CODEX_CONFIG|DEFAULT_AUTH_REQUEST|CODEX_API_KEY|SDABLE_ACP_ENDPOINT|SDABLE_ACP_TOKEN"
                }
                "claude" => {
                    "CLAUDE_CONFIG_DIR|ANTHROPIC_API_KEY|SDABLE_ACP_ENDPOINT|SDABLE_ACP_TOKEN"
                }
                "opencode" => "XDG_DATA_HOME|XDG_CONFIG_HOME|XDG_STATE_HOME",
                _ => return Err("Unsupported Agent environment".into()),
            };
            script.push_str(&format!(
                r#"while IFS= read -r name; do
    case "$name" in
        HOME|PATH|USER|LOGNAME|SHELL|LANG|LC_ALL|LC_CTYPE|TMPDIR|TERM|{required}) ;;
        *) export -n "$name" 2>/dev/null || : ;;
    esac
done < <(compgen -e)
"#
            ));
        }
        if let Some(home) = settings.home() {
            let dir = home.to_string_lossy().into_owned();
            match adapter {
                "codex" => {
                    account.insert("CODEX_HOME".into(), dir);
                }
                "claude" => {
                    account.insert("CLAUDE_CONFIG_DIR".into(), dir);
                }
                "opencode" => {
                    removed = &[
                        "OPENCODE_DB",
                        "OPENCODE_AUTH_CONTENT",
                        "OPENCODE_CONFIG",
                        "OPENCODE_CONFIG_CONTENT",
                        "OPENCODE_CONFIG_DIR",
                    ];
                    account.insert("XDG_DATA_HOME".into(), dir);
                    account.insert(
                        "XDG_STATE_HOME".into(),
                        home.join("state").display().to_string(),
                    );
                }
                _ => return Err("Unknown CLI account owner".into()),
            }
        }
        let mut env = settings.env.clone();
        env.extend(account.clone());
        for key in removed {
            script.push_str(&format!("unset {key}\n"));
        }
        if removed.is_empty()
            && env.is_empty()
            && settings.args.is_empty()
            && !settings.restrict_environment
        {
            return Ok(program.to_owned());
        }
        let quote = |s: &str| format!("'{}'", s.replace('\'', "'\\''"));
        for (key, value) in env {
            script.push_str(&format!("export {key}={}\n", quote(&value)));
        }
        script.push_str("exec ");
        script.push_str(&quote(program.to_str().ok_or("Invalid CLI path")?));
        for argument in &settings.args {
            script.push(' ');
            script.push_str(&quote(argument));
        }
        script.push_str(" \"$@\"\n");
        let mut entries = self.0.lock().map_err(|_| "Agent launcher lock poisoned")?;
        if let Some(directory) = entries.get(&script) {
            return Ok(directory.directory.path().join("cli"));
        }
        let directory = tempfile::Builder::new()
            .prefix("sdable-agent-")
            .tempdir()
            .map_err(ErrorInput::source)?;
        let command = directory.path().join("cli");
        fs::write(&command, script.as_bytes()).map_err(ErrorInput::source)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&command, fs::Permissions::from_mode(0o700))
                .map_err(ErrorInput::source)?;
        }
        entries.insert(
            script,
            Launcher {
                directory,
                account,
                removed,
            },
        );
        Ok(command)
    }
}
