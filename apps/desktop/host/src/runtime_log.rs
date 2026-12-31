pub(crate) mod agent_timing;
pub(crate) mod operation_trace;
pub(crate) mod host_diagnostics;
pub(crate) mod storage_timing;

use std::{fs, path::Path};
mod drain;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

static READ: Meter = Meter::new();
static WRITE: Meter = Meter::new();
struct Meter {
    calls: AtomicU64,
    bytes: AtomicU64,
    micros: AtomicU64,
}
impl Meter {
    const fn new() -> Self {
        Self {
            calls: AtomicU64::new(0),
            bytes: AtomicU64::new(0),
            micros: AtomicU64::new(0),
        }
    }
    fn observe(&self, count: usize, start: std::time::Instant) {
        self.calls.fetch_add(1, Relaxed);
        self.bytes.fetch_add(count as u64, Relaxed);
        self.micros
            .fetch_add(start.elapsed().as_micros() as u64, Relaxed);
    }
    fn value(&self) -> serde_json::Value {
        serde_json::json!({"count":self.calls.load(Relaxed),"bytes":self.bytes.load(Relaxed),"micros":self.micros.load(Relaxed)})
    }
}
pub(crate) fn observed_bytes() -> serde_json::Value {
    serde_json::json!({"read":READ.value(),"write":WRITE.value()})
}
pub(crate) use drain::Drain;

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LogCursor {
    pub generation: String,
    pub offset: u64,
    pub anchor: Vec<u8>,
}
#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogBatch<E = crate::response::CommandError> {
    pub source: String,
    pub cursor: Option<LogCursor>,
    pub start: u64,
    pub content: String,
    pub discontinuity: bool,
    pub has_more: bool,
    pub error: Option<E>,
}

pub(crate) fn batch(path: &Path, source: &str, cursor: Option<&LogCursor>) -> LogBatch {
    batch_with_presence(path, source, cursor, false)
}

pub(crate) fn service_batch(path: &Path, source: &str, cursor: Option<&LogCursor>) -> LogBatch {
    batch_with_presence(path, source, cursor, true)
}

fn batch_with_presence(
    path: &Path,
    source: &str,
    cursor: Option<&LogCursor>,
    allow_unproduced: bool,
) -> LogBatch {
    let result = read_batch(path, source, cursor, allow_unproduced);
    result.unwrap_or_else(|error| failure_batch(path, source, cursor, error.into()))
}

pub(crate) fn failure_batch(
    path: &Path,
    source: &str,
    cursor: Option<&LogCursor>,
    error: sdable_core::error::ErrorInput,
) -> LogBatch {
    let mut failure =
        sdable_core::error::ErrorScope::named("read_attempt_service_logs").capture(error);
    failure.context["logSource"] = serde_json::json!({
        "source": source, "path": path, "cursor": cursor,
    });
    host_diagnostics::record(&mut failure);
    LogBatch {
        source: source.into(),
        cursor: cursor.cloned(),
        start: cursor.map_or(0, |c| c.offset),
        content: String::new(),
        discontinuity: false,
        has_more: false,
        error: Some(crate::response::CommandError::Failure(failure)),
    }
}

fn read_batch<E>(
    path: &Path,
    source: &str,
    cursor: Option<&LogCursor>,
    allow_unproduced: bool,
) -> std::io::Result<LogBatch<E>> {
    use std::io::{Read, Seek, SeekFrom};
    use std::os::unix::fs::MetadataExt;
    if cursor.is_some_and(|c| c.anchor.len() > 32 || c.generation.len() > 128) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "Invalid log cursor",
        ));
    }
    let mut file = match fs::File::open(path) {
        Ok(file) => file,
        Err(error)
            if allow_unproduced
                && error.kind() == std::io::ErrorKind::NotFound
                && cursor.is_none() =>
        {
            return Ok(LogBatch {
                source: source.into(),
                cursor: None,
                start: 0,
                content: String::new(),
                discontinuity: false,
                has_more: false,
                error: None,
            });
        }
        Err(error) => return Err(error),
    };
    let metadata = file.metadata()?;
    let generation = format!("{}:{}", metadata.dev(), metadata.ino());
    let size = metadata.len();
    let mut continuous = cursor.is_some_and(|c| c.generation == generation && c.offset <= size);
    if let Some(c) = cursor.filter(|_| continuous) {
        file.seek(SeekFrom::Start(
            c.offset.saturating_sub(c.anchor.len() as u64),
        ))?;
        let mut anchor = vec![0; c.anchor.len()];
        file.read_exact(&mut anchor)?;
        continuous = anchor == c.anchor;
    }
    const LIMIT: u64 = 64 * 1024;
    let start = if continuous {
        cursor.unwrap().offset
    } else {
        size.saturating_sub(LIMIT)
    };
    file.seek(SeekFrom::Start(start))?;
    let mut bytes = vec![0; (size - start).min(LIMIT) as usize];
    let started = std::time::Instant::now();
    let count = file.read(&mut bytes)?;
    READ.observe(count, started);
    bytes.truncate(count);
    if let Err(error) = std::str::from_utf8(&bytes) {
        if error.error_len().is_none() {
            bytes.truncate(error.valid_up_to());
        }
    }
    // The diagnostic display filters whole records. Leave a partial final
    // record for the next page instead of splitting it across two cursors.
    if source == "hostDiagnostics"
        && start + (bytes.len() as u64) < size
        && let Some(end) = bytes.iter().rposition(|byte| *byte == b'\n')
    {
        bytes.truncate(end + 1);
    }
    let offset = start + bytes.len() as u64;
    let anchor_len = offset.min(32) as usize;
    file.seek(SeekFrom::Start(offset - anchor_len as u64))?;
    let mut anchor = vec![0; anchor_len];
    file.read_exact(&mut anchor)?;
    Ok(LogBatch {
        source: source.into(),
        cursor: Some(LogCursor {
            generation,
            offset,
            anchor,
        }),
        start,
        content: String::from_utf8_lossy(&bytes).into_owned(),
        discontinuity: (!continuous && cursor.is_some())
            || cursor.is_none() && (start > 0 || path.with_extension("log.1").exists()),
        has_more: offset < size,
        error: None,
    })
}

#[cfg(test)]
mod cursor_tests;
