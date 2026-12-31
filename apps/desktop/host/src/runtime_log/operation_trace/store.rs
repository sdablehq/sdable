use super::*;
use std::{
    collections::{HashMap, VecDeque},
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::Mutex,
};

pub(super) const NAME: &str = "operations.ndjson";
pub(super) const MAX_FILE: u64 = 8 * 1024 * 1024;
const MAX_PENDING: usize = 512;

#[derive(Default)]
struct Pending {
    queue: VecDeque<Row>,
    recent: HashMap<(String, bool), VecDeque<Row>>,
    lost: u64,
    total: u64,
    active: bool,
    degraded: bool,
}

pub(super) struct Store {
    pub(super) root: PathBuf,
    pub(super) run: String,
    pub(super) build: String,
    pub(super) enabled: bool,
    pub(super) limit: u64,
    schedule: Schedule,
    pending: Mutex<Pending>,
    writer: Mutex<()>,
}

impl Store {
    pub(super) fn new(root: PathBuf, run: String, build: String, schedule: Schedule) -> Self {
        let limit = std::env::var("SDABLE_TRACE_MIB")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(2)
            .clamp(1, 8)
            * 1024
            * 1024;
        Self {
            root,
            run,
            build,
            schedule,
            limit,
            enabled: std::env::var_os("SDABLE_TRACE").as_deref() != Some(std::ffi::OsStr::new("0")),
            pending: Mutex::default(),
            writer: Mutex::default(),
        }
    }

    pub(super) fn push(&'static self, mut row: Row) {
        {
            let Ok(mut p) = self.pending.lock() else {
                return;
            };
            if p.queue.len() >= MAX_PENDING {
                p.lost += 1;
                p.total += 1;
                // Reserve the recent evidence even when the file queue is full.
                if let Some(index) = p.queue.iter().position(|e| !e.important()) {
                    p.queue.remove(index);
                } else {
                    p.queue.pop_front();
                }
            }
            if p.lost > 0 {
                row.dropped = Some(row.dropped.unwrap_or_default() + std::mem::take(&mut p.lost));
            }
            // Source is one of the fixed producer labels, never a payload field.
            let ring = p
                .recent
                .entry((row.source.clone(), row.important()))
                .or_default();
            if ring.len() >= 64 {
                ring.pop_front();
            }
            ring.push_back(row.clone());
            p.queue.push_back(row);
            if p.active {
                return;
            }
            p.active = true;
        }
        let submitted = (self.schedule)(
            || {
                if let Some(store) = STORE.get() {
                    store.drain();
                }
            },
            || {
                if let Some(store) = STORE.get() {
                    store.unavailable();
                }
            },
        );
        if !submitted {
            self.unavailable();
        }
    }

    fn unavailable(&self) {
        if let Ok(mut p) = self.pending.lock() {
            p.active = false;
            p.degraded = true;
        }
    }

    fn drain(&self) {
        loop {
            self.flush();
            let Ok(mut p) = self.pending.lock() else {
                return;
            };
            if p.queue.is_empty() {
                p.active = false;
                return;
            }
        }
    }

    pub(super) fn flush(&self) {
        let Ok(_writer) = self.writer.lock() else {
            return;
        };
        let Ok(mut p) = self.pending.lock() else {
            return;
        };
        let mut batch = std::mem::take(&mut p.queue);
        drop(p);
        if batch.is_empty() {
            return;
        }
        let result = append(&self.root, self.limit, &mut batch);
        if let Ok(mut p) = self.pending.lock() {
            p.degraded = result.is_err();
            p.total += batch.len() as u64;
            p.lost += batch.len() as u64;
        }
    }

    pub(super) fn read(&self) -> io::Result<report::Input> {
        self.flush();
        let _writer = self
            .writer
            .lock()
            .map_err(|_| io::Error::other("Trace writer unavailable"))?;
        let mut input = report::files(&self.root.join(NAME));
        let p = self
            .pending
            .lock()
            .map_err(|_| io::Error::other("Trace queue unavailable"))?;
        input.degraded = p.degraded;
        input.dropped = p.total;
        input.rows.extend(p.recent.values().flatten().cloned());
        Ok(input)
    }
}

#[cfg(unix)]
pub(super) fn private(options: &mut OpenOptions) {
    use std::os::unix::fs::OpenOptionsExt;
    options.custom_flags(libc::O_NOFOLLOW).mode(0o600);
}
#[cfg(not(unix))]
pub(super) fn private(_: &mut OpenOptions) {}

fn open(path: &Path) -> io::Result<fs::File> {
    let mut options = OpenOptions::new();
    private(&mut options);
    let file = options.append(true).create(true).open(path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.set_permissions(fs::Permissions::from_mode(0o600))?;
    }
    Ok(file)
}

fn append(root: &Path, limit: u64, batch: &mut VecDeque<Row>) -> io::Result<()> {
    let path = root.join(NAME);
    let mut file = open(&path)?;
    let mut size = file.metadata()?.len();
    while let Some(row) = batch.front() {
        let mut line = serde_json::to_vec(row)?;
        line.push(b'\n');
        if size + line.len() as u64 > limit {
            drop(file);
            fs::rename(&path, path.with_extension("ndjson.1"))?;
            file = open(&path)?;
            size = 0;
        }
        file.write_all(&line)?;
        size += line.len() as u64;
        batch.pop_front();
    }
    Ok(())
}
