//! Local crash scenes. Process owners only publish facts to memory.
//! The observer owns disk I/O and never participates in business settlement.
use super::{STORE, safe_text};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::VecDeque,
    fs::{self, File},
    io::{self, Read, Write},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    sync::{
        OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    time::{SystemTime, UNIX_EPOCH},
};
use uuid::Uuid;

mod monitor;
#[cfg(target_os = "macos")]
mod native;
mod processes;
pub(crate) use monitor::{activity, observed, page, rendering_ended};
pub(crate) use processes::{agent_gap, child, generation, resource, service};

static LOCAL: OnceLock<Local> = OnceLock::new();
const LIMIT: usize = 24;

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Origin {
    run: String,
    token: String,
    host_pid: u32,
    started_ms: u64,
    build: String,
    platform: String,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Scene {
    id: String,
    origin: Origin,
    observed_ms: Option<u64>,
    source: String,
    status: String,
    pending: bool,
    facts: Value,
    recent: Vec<Value>,
}

#[derive(Default)]
struct History {
    reports: VecDeque<Scene>,
    recent: VecDeque<Value>,
    dirty: bool,
    gaps: Vec<String>,
}

impl History {
    fn gap(&mut self, reason: &str) {
        if self.gaps.len() < 8 && !self.gaps.iter().any(|gap| gap == reason) {
            self.gaps.push(reason.into());
        }
    }

    fn remember(&mut self, value: Value) {
        self.recent.push_back(value);
        if self.recent.len() > 12 {
            self.recent.pop_front();
        }
    }

    fn add(&mut self, report: Scene) {
        if self.reports.iter().any(|item| item.id == report.id) {
            return;
        }
        // Routine command results must not displace the entire incident history.
        if report.status == "nonzero" {
            let mut kept = 0;
            self.reports.retain(|item| {
                if item.status != "nonzero" {
                    return true;
                }
                kept += 1;
                kept < 4
            });
        }
        self.reports.push_front(report);
        self.reports.truncate(LIMIT);
        self.dirty = true;
    }
}

struct Local {
    root: PathBuf,
    origin: Origin,
    history: Mutex<History>,
    writer: Mutex<()>,
    stopping: AtomicBool,
    lease: Mutex<Option<File>>,
    worker: Mutex<Option<std::thread::JoinHandle<()>>>,
    #[cfg(target_os = "macos")]
    handler: Mutex<Option<crash_handler::CrashHandler>>,
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

fn read(path: &Path, limit: u64) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    let file = File::options()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)?;
    if !file.metadata()?.is_file() {
        return Err(io::Error::other("Invalid incident file"));
    }
    file.take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(io::Error::other("Incident file too large"));
    }
    Ok(bytes)
}

fn publish(root: &Path, name: &str, value: &impl Serialize) -> io::Result<()> {
    let mut file = tempfile::NamedTempFile::new_in(root)?;
    serde_json::to_writer(&mut file, value)?;
    file.flush()?;
    file.persist(root.join(name)).map_err(|error| error.error)?;
    Ok(())
}

impl Local {
    fn record(&self, source: &str, status: &str, facts: Value) -> String {
        let id = Uuid::new_v4().to_string();
        let mut history = self.history.lock();
        let recent = history.recent.iter().cloned().collect();
        history.add(Scene {
            id: id.clone(),
            origin: self.origin.clone(),
            observed_ms: Some(now()),
            source: source.into(),
            status: status.into(),
            pending: matches!(status, "abnormal" | "native"),
            facts,
            recent,
        });
        drop(history);
        if let Some(worker) = self.worker.lock().as_ref() {
            worker.thread().unpark();
        }
        id
    }

    fn flush(&self) -> io::Result<()> {
        let _writer = self.writer.lock();
        if self.lease.lock().is_none() {
            return Err(io::Error::other("Incident storage unavailable"));
        }
        let reports = {
            let mut history = self.history.lock();
            if !history.dirty {
                return Ok(());
            }
            history.dirty = false;
            history.reports.clone()
        };
        if let Err(error) = publish(&self.root, "reports.json", &reports) {
            let mut history = self.history.lock();
            history.dirty = true;
            history.gap("write");
            return Err(error);
        }
        Ok(())
    }

    fn restore(&self) -> io::Result<()> {
        match read(&self.root.join("reports.json"), 2 * 1024 * 1024)
            .and_then(|data| Ok(serde_json::from_slice::<VecDeque<Scene>>(&data)?))
        {
            Ok(mut reports) => {
                reports.truncate(LIMIT);
                self.history.lock().reports = reports;
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => (),
            Err(_) => self.history.lock().gap("history"),
        }
        // Single-instance desktop setup runs only after Tauri's instance gate.
        let active = self.root.join("active.json");
        let previous = read(&active, 8192).and_then(|bytes| {
            let origin: Origin = serde_json::from_slice(&bytes)?;
            let token = Uuid::parse_str(&origin.token).map_err(io::Error::other)?;
            Ok((origin, token))
        });
        let (previous, token) = match previous {
            Ok(pair) => pair,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(_) => {
                self.history.lock().gap("pairing");
                // Preserve one unreadable marker. Never guess which raw
                // capture it was referring to, or reuse it on later launches.
                fs::rename(active, self.root.join("unpaired.json"))?;
                return Ok(());
            }
        };
        let path = self.root.join(format!("{token}.fault"));
        let bytes = read(&path, 4096);
        #[cfg(target_os = "macos")]
        let capture = bytes.as_ref().ok().and_then(|b| native::decode(b));
        #[cfg(not(target_os = "macos"))]
        let capture: Option<(u64, Value)> = None;
        let (status, observed_ms, mut facts) = match capture {
            Some((time, facts)) => ("native", Some(time), facts),
            None => (
                "unconfirmed",
                None,
                json!({"normalCloseObserved":false,
                "capture":if bytes.is_ok_and(|data|data.is_empty()) {"absent"} else {"unavailable"}}),
            ),
        };
        let recent = previous_activity(&previous, &mut facts);
        self.history.lock().add(Scene {
            id: previous.run.clone(),
            origin: previous,
            observed_ms,
            source: "host".into(),
            status: status.into(),
            pending: status == "native",
            facts,
            recent,
        });
        self.flush()?;
        fs::remove_file(active)?;
        if let Err(e) = fs::remove_file(path)
            && e.kind() != io::ErrorKind::NotFound
        {
            self.history.lock().gap("retention");
        }
        Ok(())
    }
}

// Only use the original host's exact run. Never copy raw errors, command
// arguments, user payloads or project paths into a crash report.
fn previous_activity(origin: &Origin, facts: &mut Value) -> Vec<Value> {
    let mut result = Vec::new();
    let batch = super::read(None);
    let mut incomplete =
        batch.error.is_some() || batch.discontinuity || batch.has_more || batch.start > 0;
    for line in batch.content.lines().rev() {
        let Ok(event) = serde_json::from_str::<Value>(line) else {
            incomplete = true;
            continue;
        };
        if event["diagnosticRun"] != origin.run {
            continue;
        }
        result.push(
            json!({"kind":event["kind"],"observedMs":event["timestampUnixMs"],
            "errorId":event["data"]["errorId"],"thread":event["threadId"],
            "line":event["location"]["line"]}),
        );
        if result.len() == 12 {
            break;
        }
    }
    facts["activityIncomplete"] = json!(incomplete);
    result.reverse();
    result
}

pub(crate) fn install<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> io::Result<()> {
    let diagnostics = STORE
        .get()
        .ok_or_else(|| io::Error::other("Host diagnostics unavailable"))?;
    let root = diagnostics.path.with_file_name("incidents");
    let local = Local {
        root,
        origin: Origin {
            token: Uuid::new_v4().to_string(),
            run: diagnostics
                .diagnostic_run
                .clone()
                .ok_or_else(|| io::Error::other("Missing launch identity"))?,
            host_pid: std::process::id(),
            started_ms: now(),
            build: diagnostics.build_identity.clone(),
            platform: format!("{} {}", std::env::consts::OS, std::env::consts::ARCH),
        },
        history: Mutex::default(),
        writer: Mutex::default(),
        lease: Mutex::default(),
        stopping: AtomicBool::new(false),
        worker: Mutex::default(),
        #[cfg(target_os = "macos")]
        handler: Mutex::default(),
    };
    LOCAL
        .set(local)
        .map_err(|_| io::Error::other("Incident observer already installed"))?;
    let local = local_store()?;
    let capture = (|| -> io::Result<()> {
        fs::create_dir_all(&local.root)?;
        let lease = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW)
            .open(local.root.join("observer.lock"))?;
        lease.try_lock().map_err(io::Error::other)?;
        *local.lease.lock() = Some(lease);
        local.restore()?;
        let path = local.root.join(format!("{}.fault", local.origin.token));
        let file = File::options()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(path)?;
        publish(&local.root, "active.json", &local.origin)?;
        #[cfg(target_os = "macos")]
        {
            *local.handler.lock() = Some(native::attach(file)?);
        }
        Ok(())
    })();
    if capture.is_err() {
        local.history.lock().gap("capture");
    }
    monitor::start(app, local)?;
    capture
}

fn local_store() -> io::Result<&'static Local> {
    LOCAL
        .get()
        .ok_or_else(|| io::Error::other("Incident observer unavailable"))
}

pub(crate) fn shutdown() {
    let Some(local) = LOCAL.get() else { return };
    local.stopping.store(true, Ordering::Release);
    let worker = local.worker.lock().take();
    if let Some(worker) = worker {
        worker.thread().unpark();
        let _ = worker.join();
    }
    let _ = local.flush();
    #[cfg(target_os = "macos")]
    drop(local.handler.lock().take());
    let active = local.root.join("active.json");
    if read(&active, 8192)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Origin>(&bytes).ok())
        .is_some_and(|origin| origin.run == local.origin.run)
        && fs::remove_file(active).is_ok()
    {
        let _ = fs::remove_file(local.root.join(format!("{}.fault", local.origin.token)));
    }
}

// Free text is never stored. Withhold a sensitive note as a unit so
// multi-line keys, escaped paths and truncated credentials cannot leak tails.
fn copy_note(note: &str) -> String {
    static PRIVATE: std::sync::LazyLock<Result<regex::Regex, regex::Error>> =
        std::sync::LazyLock::new(|| {
            regex::Regex::new(concat!(
                r"(?i)-----BEGIN|github_pat_|gh[pousr]_|glpat-|sk-|xox[baprse]-|xapp-|",
                r"(?:AKIA|ASIA)[A-Z0-9]{16}|AIza[A-Z0-9_-]{35}|bearer\s|",
                r"[/\\]|%USERPROFILE%|%APPDATA%|%LOCALAPPDATA%|%HOMEPATH%|",
                r"password|token|secret|api[_-]?key|private[_-]?key|authorization|cookie"
            ))
        });
    match &*PRIVATE {
        Ok(pattern) if note.len() <= 2000 && !pattern.is_match(note) => safe_text(note),
        _ => "[redacted]".into(),
    }
}

pub(crate) fn reports(
    dismiss: Option<String>,
    copy: Option<String>,
    notes: Option<String>,
) -> io::Result<Value> {
    let local = local_store()?;
    if let Some(id) = dismiss {
        if let Some(item) = local
            .history
            .lock()
            .reports
            .iter_mut()
            .find(|item| item.id == id)
        {
            item.pending = false;
        }
        local.history.lock().dirty = true;
        local.flush()?;
    }
    let (reports, gaps) = {
        let history = local.history.lock();
        (history.reports.clone(), history.gaps.clone())
    };
    if let Some(id) = copy {
        let report = reports.iter().find(|item| item.id == id);
        let mut projection = json!({"report":report, "captured":report.is_some(),"notes":copy_note(notes.as_deref().unwrap_or_default())});
        super::sanitize_text(&mut projection);
        return Ok(json!(serde_json::to_string_pretty(&projection)?));
    }
    let mut result = json!({"run":local.origin.run,"reports":reports,"gaps":gaps});
    for report in result["reports"].as_array_mut().into_iter().flatten() {
        super::sanitize_text(report);
    }
    Ok(result)
}
