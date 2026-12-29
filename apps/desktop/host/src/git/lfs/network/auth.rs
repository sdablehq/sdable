use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use sdable_core::command_execution::CommandObserver;
use std::sync::Mutex;

struct SecretReply {
    stop: Arc<AtomicBool>,
    bytes: Mutex<Vec<u8>>,
}

impl CommandObserver for SecretReply {
    fn check(&self) -> Result<(), ErrorInput> {
        if self.stop.load(Ordering::Acquire) {
            return Err(ErrorInput::message("Transfer cancelled"));
        }
        Ok(())
    }
    fn observe(&self, part: &[u8]) -> Result<(), ErrorInput> {
        self.check()?;
        let mut out = self
            .bytes
            .lock()
            .map_err(|_| ErrorInput::message("Credential helper stopped"))?;
        if out.len().saturating_add(part.len()) > 64 * 1024 {
            return Err(ErrorInput::message("Invalid authentication reply"));
        }
        out.extend_from_slice(part);
        Ok(())
    }
}

fn read(
    op: &Operation,
    command: Command,
    input: Option<Vec<u8>>,
    stop: Arc<AtomicBool>,
) -> ResultOf<Vec<u8>> {
    let observer = Arc::new(SecretReply {
        stop,
        bytes: Mutex::new(Vec::new()),
    });
    observer.check().map_err(execution::owner_failure)?;
    let remaining = op
        .deadline
        .checked_duration_since(Instant::now())
        .ok_or(GitMaterialError::TimedOut("authentication"))?;
    let output = op
        .executor
        .output_observed(
            command,
            input,
            remaining.min(Duration::from_secs(30)),
            Box::new(()),
            observer.clone(),
        )
        .map_err(|_| denied())?;
    if !output.status.success() {
        return Err(denied());
    }
    observer.observe(&output.stdout).map_err(|_| denied())?;
    let mut bytes = observer.bytes.lock().map_err(|_| denied())?;
    Ok(std::mem::take(&mut *bytes))
}

// Git chooses the helper chain and credential.useHttpPath in this checkout.
pub(super) fn https(
    op: &Operation,
    source: &Path,
    remote: &Url,
    stop: Arc<AtomicBool>,
) -> ResultOf<HeaderValue> {
    let runtime = op.runtime()?;
    let mut cmd = Command::new(runtime.program());
    runtime.bind(&mut cmd);
    for key in [
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_CONFIG_COUNT",
        "GIT_CONFIG_PARAMETERS",
        "GIT_COMMON_DIR",
    ] {
        cmd.env_remove(key);
    }
    cmd.current_dir(source)
        .env("GIT_TERMINAL_PROMPT", "0")
        .args(["credential", "fill"]);
    let reply = read(
        op,
        cmd,
        Some(format!("url={remote}\n\n").into_bytes()),
        stop,
    )?;
    basic(&reply)
}

pub(super) fn basic(bytes: &[u8]) -> ResultOf<HeaderValue> {
    let fields = std::str::from_utf8(bytes).map_err(|_| denied())?;
    let value = |prefix: &str| {
        fields
            .lines()
            .find_map(|l| l.strip_prefix(prefix))
            .filter(|s| !s.is_empty())
            .ok_or_else(denied)
    };
    let user = value("username=")?;
    if user.contains(':') {
        return Err(denied());
    }
    let encoded = STANDARD.encode(format!("{user}:{}", value("password=")?));
    let mut header = HeaderValue::from_str(&format!("Basic {encoded}")).map_err(|_| denied())?;
    header.set_sensitive(true);
    Ok(header)
}

fn ssh_command(url: &Url, upload: bool) -> ResultOf<Command> {
    let path = url.path().trim_start_matches('/');
    let host = url.host_str().ok_or_else(denied)?;
    if host.starts_with('-')
        || path.is_empty()
        || path.starts_with('-')
        || !path
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-/".contains(&b))
    {
        return Err(denied());
    }
    let mut cmd = Command::new("/usr/bin/ssh");
    cmd.env_clear().args([
        "-T",
        "-o",
        "BatchMode=yes",
        "-o",
        "StrictHostKeyChecking=yes",
        "-o",
        "ForwardAgent=no",
        "-o",
        "ConnectTimeout=15",
    ]);
    if let Some(sock) = std::env::var_os("SSH_AUTH_SOCK") {
        cmd.env("SSH_AUTH_SOCK", sock);
    }
    if let Some(port) = url.port() {
        cmd.arg("-p").arg(port.to_string());
    }
    cmd.arg(if url.username().is_empty() {
        host.to_owned()
    } else {
        format!("{}@{host}", url.username())
    })
    .args([
        "git-lfs-authenticate",
        path,
        if upload { "upload" } else { "download" },
    ]);
    Ok(cmd)
}

pub(super) fn ssh(
    op: &Operation,
    url: &Url,
    upload: bool,
    stop: Arc<AtomicBool>,
) -> ResultOf<Value> {
    let reply = read(op, ssh_command(url, upload)?, None, stop)?;
    serde_json::from_slice(&reply).map_err(|_| denied())
}

#[test]
fn credentials_are_scoped_and_ssh_does_not_launch_a_shell() {
    let header = basic(b"username=fixture\npassword=not-a-secret\n").unwrap();
    assert!(header.is_sensitive());
    assert!(basic(b"password=bad\n").is_err());
    let remote = Url::parse("ssh://git@example.invalid:2222/team/project.git").unwrap();
    let command = ssh_command(&remote, false).unwrap();
    assert_eq!(command.get_program(), "/usr/bin/ssh");
    let args = command
        .get_args()
        .map(|v| v.to_str().unwrap())
        .collect::<Vec<_>>();
    assert!(args.ends_with(&[
        "git@example.invalid",
        "git-lfs-authenticate",
        "team/project.git",
        "download"
    ]));
    assert!(args.contains(&"StrictHostKeyChecking=yes"));
    assert!(ssh_command(&Url::parse("ssh://git@example.invalid/-bad").unwrap(), true).is_err());
    assert_eq!(
        batch_origin(&remote).unwrap().as_str(),
        "https://example.invalid/team/project.git/info/lfs"
    );
}
