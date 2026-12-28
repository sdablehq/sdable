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
    mut command: Command,
    input: Option<Vec<u8>>,
    stop: Arc<AtomicBool>,
) -> ResultOf<Vec<u8>> {
    let observer = Arc::new(SecretReply {
        stop,
        bytes: Mutex::new(Vec::new()),
    });
    observer.check().map_err(execution::owner_failure)?;
    command
        .current_dir("/")
        .env("PATH", "/usr/bin:/bin")
        .env("LANG", "C");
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

// Query only an installed Apple helper after an exact HTTPS batch challenge.
// No shell, global Git configuration, project helpers, writes or prompts via Git.
pub(super) fn https(op: &Operation, remote: &Url, stop: Arc<AtomicBool>) -> ResultOf<HeaderValue> {
    let helper=[
        "/Library/Developer/CommandLineTools/usr/libexec/git-core/git-credential-osxkeychain",
        "/Applications/Xcode.app/Contents/Developer/usr/libexec/git-core/git-credential-osxkeychain",
    ].into_iter().find(|path|Path::new(path).is_file()).ok_or_else(denied)?;
    let host = remote
        .as_str()
        .strip_prefix("https://")
        .ok_or_else(denied)?;
    let authority = host.split('/').next().ok_or_else(denied)?;
    let lookup = |path: &str| {
        let input = format!("protocol=https\nhost={authority}\npath={path}\n\n");
        let mut command = Command::new(helper);
        command.env_clear().arg("get");
        read(op, command, Some(input.into_bytes()), stop.clone())
    };
    let reply = lookup(remote.path().trim_start_matches('/'))?;
    if reply.is_empty() && github_host_login(remote) {
        // Git normally stores one login for github.com. Explicitly select the
        // empty path, never a wildcard, and never replace a repository login.
        return basic(&lookup("")?);
    }
    basic(&reply)
}

fn github_host_login(remote: &Url) -> bool {
    if remote.scheme() != "https"
        || remote.host_str() != Some("github.com")
        || remote.port().is_some()
        || !remote.username().is_empty()
        || remote.password().is_some()
        || remote.query().is_some()
        || remote.fragment().is_some()
    {
        return false;
    }
    let mut parts = remote.path().trim_end_matches('/').split('/').skip(1);
    let valid = |part: &str| {
        !part.is_empty()
            && part
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    };
    parts.next().is_some_and(valid) && parts.next().is_some_and(valid) && parts.next().is_none()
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
        "-F",
        "/dev/null",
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
    cmd.arg(format!("git@{host}")).args([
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

#[test]
fn host_login_is_limited_to_canonical_github_repositories() {
    for address in [
        "https://github.com/org/repo.git",
        "https://github.com/org/a.b-c_1/",
    ] {
        assert!(github_host_login(&Url::parse(address).unwrap()));
    }
    for address in [
        "https://github.com.evil.invalid/org/repo",
        "https://github.com:444/org/repo",
        "https://user@github.com/org/repo",
        "https://github.com/org/repo/info",
        "https://github.com/org/repo?a",
        "https://github.com/org/repo%2Fother",
        "https://github.com/org",
        "http://github.com/org/repo",
    ] {
        assert!(!github_host_login(&Url::parse(address).unwrap()));
    }
}
