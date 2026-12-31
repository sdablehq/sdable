//! Native Git runtime. Grants belong to the embedding application. Write
//! authorizes native project hooks/filters. Network also authorizes transport.
//! A caller must grant only trusted projects write access.
use std::{
    collections::HashMap,
    ffi::{OsStr, OsString},
    fs,
    io::{self, Read, Seek, Write},
    path::{Component, Path, PathBuf},
    process::{Command, Output},
    sync::{
        Arc, LazyLock, Mutex, Weak,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

mod admission;
mod hooks;
pub use admission::{Budget, Priority};
pub use hooks::{ConfiguredHook, PushHooks};
pub type Result<T> = std::result::Result<T, Failure>;

#[derive(Debug, thiserror::Error)]
pub enum Failure {
    #[error("{0}")]
    Invalid(String),
    #[error("Operation not authorized: {0:?}")]
    Denied(Access),
    #[error("Stable checkout and registration identities are unavailable on this platform")]
    IdentityUnavailable,
    #[error("{stage} failed. Inspect {} before retrying. {cause}", .observation.target.path.display())]
    Worktree {
        stage: &'static str,
        observation: Box<crate::recovery::WorktreeObservation>,
        #[source]
        cause: Box<Failure>,
    },
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error(transparent)]
    Utf8(#[from] std::str::Utf8Error),
    #[error(transparent)]
    Text(#[from] std::string::FromUtf8Error),
    #[error("Git {verb} failed ({status:?}): {detail}")]
    Git {
        verb: String,
        status: Option<i32>,
        detail: String,
    },
    #[error("Git operation interrupted: {reason}. Inspect effects before retrying")]
    Interrupted {
        reason: &'static str,
        dispatched: bool,
    },
    #[error("{stage} failed, effects may be partial: {cause}")]
    Partial {
        stage: String,
        #[source]
        cause: Box<Failure>,
        head: Option<String>,
    },
}
impl Failure {
    pub(crate) fn exit(verb: &str, out: Output) -> Self {
        Self::Git {
            verb: verb.into(),
            status: out.status.code(),
            detail: String::from_utf8_lossy(&out.stderr).trim().to_owned(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Access {
    Read,
    Write,
    Network,
}

#[derive(Clone)]
pub struct Runtime {
    pub program: PathBuf,
    pub budget: Arc<Budget>,
    pub priority: Priority,
    pub timeout: Duration,
    pub output_limit: u64,
    pub cancelled: Arc<AtomicBool>,
    pub askpass: Option<PathBuf>,
    pub exec_path: Option<PathBuf>,
    pub templates: Option<PathBuf>,
    pub progress: Option<Arc<dyn Fn(&[u8]) + Sync + Send>>,
}
impl Runtime {
    pub fn new(program: impl Into<PathBuf>) -> Self {
        Self {
            program: program.into(),
            budget: Arc::new(Budget::new(8, 2)),
            priority: Priority::Normal,
            timeout: Duration::from_secs(120),
            output_limit: 64 * 1024 * 1024,
            cancelled: Arc::default(),
            askpass: None,
            exec_path: None,
            templates: None,
            progress: None,
        }
    }
    pub(crate) fn bind(&self, c: &mut Command, access: Access) -> Result<()> {
        if let Some(path) = &self.exec_path {
            c.env("GIT_EXEC_PATH", path);
            let env = std::env::var_os("PATH").unwrap_or_default();
            let dirs = self
                .program
                .parent()
                .into_iter()
                .map(Path::to_owned)
                .chain([path.clone()])
                .chain(std::env::split_paths(&env));
            c.env(
                "PATH",
                std::env::join_paths(dirs).map_err(|e| Failure::Invalid(e.to_string()))?,
            );
        }
        if let Some(path) = &self.templates {
            c.env("GIT_TEMPLATE_DIR", path);
        }
        c.env_remove("GIT_ASKPASS").env_remove("SSH_ASKPASS");
        if access != Access::Read
            && let Some(path) = &self.askpass
        {
            c.env("GIT_ASKPASS", path).env("SSH_ASKPASS", path);
        }
        if access != Access::Network {
            c.env("GIT_ALLOW_PROTOCOL", "")
                .env("GIT_LFS_SKIP_SMUDGE", "1");
        }
        Ok(())
    }

    pub fn version(&self) -> Result<String> {
        let mut cmd = Command::new(&self.program);
        cmd.arg("--version");
        let out = self.execute(cmd, None)?;
        if !out.status.success() {
            return Err(Failure::exit("version", out));
        }
        Ok(String::from_utf8(out.stdout)?.trim().to_owned())
    }

    fn stop(&self, start: Instant) -> Option<&'static str> {
        if self.cancelled.load(Ordering::Acquire) {
            Some("cancelled")
        } else if start.elapsed() >= self.timeout {
            Some("timeout")
        } else {
            None
        }
    }

    // Private files decouple the lifetime of the pipes from background hook children.
    pub(crate) fn execute(&self, mut cmd: Command, input: Option<&[u8]>) -> Result<Output> {
        let start = Instant::now();
        let _slot = self.budget.admit(self, start)?;
        if let Some(reason) = self.stop(start) {
            return Err(Failure::Interrupted {
                reason,
                dispatched: false,
            });
        }
        let mut stdout = tempfile::tempfile()?;
        let mut stderr = tempfile::tempfile()?;
        let mut stdin = tempfile::tempfile()?;
        if let Some(bytes) = input {
            stdin.write_all(bytes)?;
            stdin.rewind()?;
        }
        cmd.stdin(stdin)
            .stdout(stdout.try_clone()?)
            .stderr(stderr.try_clone()?);
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            cmd.process_group(0);
        }
        let mut child = cmd.spawn()?;
        let mut offset = 0;
        let status = loop {
            if let Ok(Some(status)) = child.try_wait() {
                break status;
            }
            let size = stdout
                .metadata()
                .and_then(|m| stderr.metadata().map(|e| (m.len(), e.len())));
            let mut stop = self.stop(start);
            match size {
                Ok((a, b)) if a.saturating_add(b) > self.output_limit => {
                    stop = Some("output limit")
                }
                Err(_) => stop = Some("output unavailable"),
                Ok((_, len)) => {
                    #[cfg(unix)]
                    if len > offset
                        && let Some(observer) = &self.progress
                    {
                        use std::os::unix::fs::FileExt;
                        let mut buf = [0; 8192];
                        if let Ok(n) = stderr.read_at(&mut buf, offset) {
                            offset += n as u64;
                            observer(&buf[..n]);
                        }
                    }
                }
            }
            if let Some(reason) = stop {
                #[cfg(unix)]
                if let Ok(pid) = i32::try_from(child.id()) {
                    // SAFETY: this unreaped child leads its own process group.
                    unsafe {
                        libc::kill(-pid, libc::SIGKILL);
                    }
                }
                let _ = child.kill();
                child.wait()?;
                return Err(Failure::Interrupted {
                    reason,
                    dispatched: true,
                });
            }
            thread::sleep(Duration::from_millis(4));
        };
        let read = |file: &mut fs::File| -> Result<Vec<u8>> {
            file.rewind()?;
            let mut bytes = Vec::new();
            file.take(self.output_limit.saturating_add(1))
                .read_to_end(&mut bytes)?;
            if bytes.len() as u64 > self.output_limit {
                return Err(Failure::Interrupted {
                    reason: "output limit",
                    dispatched: true,
                });
            }
            Ok(bytes)
        };
        let stderr = read(&mut stderr)?;
        if let Some(observer) = &self.progress
            && let Some(rest) = stderr.get(offset as usize..)
            && !rest.is_empty()
        {
            observer(rest);
        }
        Ok(Output {
            status,
            stdout: read(&mut stdout)?,
            stderr,
        })
    }

    pub fn open(&self, path: &Path, access: Access) -> Result<Repository> {
        let path = path.canonicalize()?;
        let mut repo = Repository {
            runtime: self.clone(),
            root: path.clone(),
            git_dir: path.clone(),
            common: path,
            access,
            env: Vec::new(),
            gate: Arc::default(),
            bare: false,
            restricted: false,
            push_digest: None,
        };
        repo.bare = repo.text(Access::Read, &["rev-parse", "--is-bare-repository"])? == "true";
        repo.common = repo.path_value("--git-common-dir")?;
        repo.git_dir = repo.path_value("--absolute-git-dir")?;
        repo.root = if repo.bare {
            repo.git_dir.clone()
        } else {
            repo.path_value("--show-toplevel")?
        };
        let mut map = GATES
            .lock()
            .map_err(|_| invalid("coordination unavailable"))?;
        map.retain(|_, gate| gate.strong_count() != 0);
        if let Some(gate) = map.get(&repo.common).and_then(Weak::upgrade) {
            repo.gate = gate;
        } else {
            map.insert(repo.common.clone(), Arc::downgrade(&repo.gate));
        }
        Ok(repo)
    }
}

#[derive(Default)]
struct Gate {
    held: AtomicBool,
    generation: AtomicU64,
    waiting: AtomicU64,
    queue: Mutex<std::collections::VecDeque<u64>>,
    sequence: AtomicU64,
}
static GATES: LazyLock<Mutex<HashMap<PathBuf, Weak<Gate>>>> = LazyLock::new(Default::default);
struct Guard(Arc<Gate>);
impl Drop for Guard {
    fn drop(&mut self) {
        self.0.generation.fetch_add(1, Ordering::AcqRel);
        self.0.held.store(false, Ordering::Release);
    }
}

#[derive(Clone)]
pub struct Repository {
    runtime: Runtime,
    root: PathBuf,
    git_dir: PathBuf,
    common: PathBuf,
    access: Access,
    env: Vec<(OsString, OsString)>,
    gate: Arc<Gate>,
    bare: bool,
    restricted: bool,
    push_digest: Option<String>,
}
pub(crate) fn invalid(s: &str) -> Failure {
    Failure::Invalid(s.into())
}
pub(crate) fn argument(s: &str) -> Result<()> {
    if s.is_empty() || s.starts_with('-') || s.contains('\0') {
        return Err(invalid("invalid Git argument"));
    }
    Ok(())
}
pub(crate) fn relative(s: &str) -> Result<()> {
    if s.is_empty()
        || s.contains('\0')
        || Path::new(s)
            .components()
            .any(|c| !matches!(c,Component::Normal(name) if !name.eq_ignore_ascii_case(".git")))
    {
        return Err(invalid("expected a repository-relative path"));
    }
    Ok(())
}
impl Repository {
    pub fn root(&self) -> &Path {
        &self.root
    }
    pub fn is_bare(&self) -> bool {
        self.bare
    }
    pub fn common(&self) -> &Path {
        &self.common
    }
    pub fn git_dir(&self) -> &Path {
        &self.git_dir
    }
    pub fn generation(&self) -> u64 {
        self.gate.generation.load(Ordering::Acquire)
    }
    pub fn busy(&self) -> bool {
        self.gate.held.load(Ordering::Acquire)
    }
    pub fn queued(&self) -> u64 {
        self.gate.waiting.load(Ordering::Acquire)
    }
    pub fn barrier(&self) -> Result<u64> {
        drop(self.acquire()?);
        Ok(self.generation())
    }

    pub(crate) fn lock(&self) -> Result<impl Drop + use<>> {
        self.require(Access::Write)?;
        let guard = self.acquire()?;
        if self.path_value("--git-common-dir")? != self.common
            || self.path_value("--absolute-git-dir")? != self.git_dir
            || (!self.bare && self.path_value("--show-toplevel")? != self.root)
        {
            return Err(invalid("repository binding changed"));
        }
        Ok(guard)
    }
    pub(crate) fn require(&self, access: Access) -> Result<()> {
        if access > self.access {
            return Err(Failure::Denied(access));
        }
        Ok(())
    }
    pub(crate) fn at(&self, path: &Path) -> Result<Self> {
        let mut repo = self.runtime.open(path, self.access)?;
        repo.restricted = self.restricted;
        Ok(repo)
    }
    pub(crate) fn restricted_checkout(&self) -> Self {
        let mut repo = self.clone();
        repo.restricted = true;
        repo
    }
    pub(crate) fn runtime_clone(&self, url: &str, path: &Path) -> Result<Self> {
        self.require(Access::Network)?;
        self.runtime.clone_into(url, path, &Default::default())
    }
    pub(crate) fn with_env(&self, key: &str, value: &OsStr) -> Self {
        let mut r = self.clone();
        r.env.push((key.into(), value.into()));
        r
    }
    pub(crate) fn with_index(&self, path: &Path) -> Self {
        self.with_env("GIT_INDEX_FILE", path.as_os_str())
    }
    fn path_value(&self, flag: &str) -> Result<PathBuf> {
        let p = self.text(Access::Read, &["rev-parse", "--path-format=absolute", flag])?;
        if !Path::new(&p).is_absolute() {
            return Err(invalid("invalid repository path"));
        }
        Ok(Path::new(&p).canonicalize()?)
    }
    pub(crate) fn text(&self, access: Access, args: &[&str]) -> Result<String> {
        Ok(String::from_utf8(self.run(access, args, None)?)?
            .trim_end_matches(['\n', '\r'])
            .to_owned())
    }
    pub(crate) fn run(
        &self,
        access: Access,
        args: &[&str],
        input: Option<&[u8]>,
    ) -> Result<Vec<u8>> {
        let out = self.output(access, args, input)?;
        if !out.status.success() {
            return Err(Failure::exit(args.first().copied().unwrap_or("git"), out));
        }
        Ok(out.stdout)
    }
    pub(crate) fn output(
        &self,
        access: Access,
        args: &[&str],
        input: Option<&[u8]>,
    ) -> Result<Output> {
        self.require(access)?;
        let mut cmd = Command::new(&self.runtime.program);
        cmd.env_remove("GIT_CONFIG");
        let verb = crate::command::prepare(&mut cmd, &self.root, args, access != Access::Read);
        self.runtime.bind(
            &mut cmd,
            if access == Access::Read {
                access
            } else {
                self.access
            },
        )?;
        for (k, v) in &self.env {
            cmd.env(k, v);
        }
        if verb != "check-ignore" {
            cmd.arg("--literal-pathspecs");
        }
        if self.restricted {
            cmd.env("GIT_LFS_SKIP_SMUDGE", "1")
                .args(["-c", "core.fsmonitor=false"]);
        }
        let mut hook_directory = None;
        if (access == Access::Read || self.restricted) && verb != "config" {
            if verb != "rev-parse"
                && !(access == Access::Read && args.starts_with(&["hook", "list"]))
            {
                cmd.args(["-c", "core.hooksPath=/dev/null"]);
                if self.restricted
                    || matches!(
                        verb,
                        "status"
                            | "diff"
                            | "show"
                            | "log"
                            | "blame"
                            | "ls-files"
                            | "update-index"
                            | "read-tree"
                    )
                {
                    hook_directory = self.limit_hooks(&mut cmd, verb)?;
                }
            }
            cmd.args([
                "--no-optional-locks",
                "-c",
                "submodule.recurse=false",
                "-c",
                "log.showSignature=false",
                "-c",
                "diff.external=",
                "-c",
                "gc.auto=0",
                "-c",
                "maintenance.auto=false",
            ]);
            if self.restricted
                || matches!(
                    verb,
                    "diff"
                        | "diff-index"
                        | "diff-files"
                        | "status"
                        | "blame"
                        | "hash-object"
                        | "log"
                        | "show"
                )
            {
                for (key, _) in self.settings(crate::lfs::filters::FILTERS)? {
                    let v = if key.ends_with(".required") {
                        "false"
                    } else {
                        ""
                    };
                    cmd.arg("-c").arg(format!("{key}={v}"));
                }
            }
        }
        if access == Access::Read
            && matches!(
                verb,
                "log" | "diff" | "show" | "blame" | "diff-tree" | "diff-files" | "diff-index"
            )
        {
            if let Some((i, _)) = args.iter().enumerate().find(|(_, arg)| **arg == verb) {
                let i = i + usize::from(args.get(i + 1) == Some(&"--no-index"));
                cmd.args(&args[..=i]).arg("--no-textconv");
                if verb != "blame" {
                    cmd.arg("--no-ext-diff");
                }
                cmd.args(&args[i + 1..]);
            }
        } else {
            cmd.args(args);
        }
        let result = self.runtime.execute(cmd, input);
        drop(hook_directory);
        result
    }
    pub fn resolve(&self, revision: &str) -> Result<String> {
        argument(revision)?;
        crate::query::resolve_checked(&self.runner(), self.root(), revision, true)
            .map_err(crate::query::native_error)
    }
    pub fn head(&self) -> Result<Option<String>> {
        let out = self.output(
            Access::Read,
            &["rev-parse", "--verify", "--quiet", "HEAD^{commit}"],
            None,
        )?;
        match out.status.code() {
            Some(0) => {
                let oid = String::from_utf8(out.stdout)?.trim().to_owned();
                if !crate::valid_oid(&oid) {
                    return Err(invalid("invalid HEAD"));
                }
                Ok(Some(oid))
            }
            Some(1) => {
                self.run(Access::Read, &["symbolic-ref", "HEAD"], None)?;
                Ok(None)
            }
            _ => Err(Failure::exit("rev-parse", out)),
        }
    }
    pub(crate) fn runner(&self) -> impl crate::Git<Error = Failure> + '_ {
        Reader(self)
    }
}
struct Reader<'a>(&'a Repository);
impl crate::Git for Reader<'_> {
    type Error = Failure;
    fn run(&self, cwd: &Path, args: &[&str]) -> Result<Vec<u8>> {
        if cwd != self.0.root() {
            return Err(invalid("unexpected working directory"));
        }
        self.0.run(Access::Read, args, None)
    }
}
