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
    let input =
        transport::credential_request(&mut cmd, source, remote.as_str()).ok_or_else(denied)?;
    let reply = read(op, cmd, Some(input), stop)?;
    basic(&reply)
}

pub(super) fn basic(bytes: &[u8]) -> ResultOf<HeaderValue> {
    let (user, password) = transport::credential_fields(bytes).ok_or_else(denied)?;
    if user.contains(':') {
        return Err(denied());
    }
    let encoded = STANDARD.encode(format!("{user}:{password}"));
    let mut header = HeaderValue::from_str(&format!("Basic {encoded}")).map_err(|_| denied())?;
    header.set_sensitive(true);
    Ok(header)
}

fn ssh_command(url: &Url, upload: bool) -> ResultOf<Command> {
    let host = url
        .host_str()
        .filter(|h| !h.starts_with('-'))
        .ok_or_else(denied)?;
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
    });
    transport::ssh_authentication(&mut cmd, url.path(), upload).ok_or_else(denied)?;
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
