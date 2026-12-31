//! Local observations only. A reply is not a business receipt.

use sdable_core::error::ScopedError;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    sync::{Arc, OnceLock},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use uuid::Uuid;

mod report;
mod store;
mod summary;
pub(crate) use report::{Report, read};
pub(crate) use summary::offline;

static STORE: OnceLock<store::Store> = OnceLock::new();

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

pub(crate) type Schedule = Box<dyn Fn(fn(), fn()) -> bool + Send + Sync>;
pub(crate) fn install(schedule: Schedule) {
    let Some((root, run, build)) = super::host_diagnostics::trace_origin() else {
        return;
    };
    let _ = STORE.set(store::Store::new(root, run, build, schedule));
    event("host", "startup", "installed", "observed", 0);
}

pub(crate) fn shutdown() {
    event("host", "shutdown", "exit", "observed", 0);
    if let Some(store) = STORE.get() {
        store.flush();
    }
}

pub(crate) fn directory() -> std::io::Result<std::path::PathBuf> {
    STORE
        .get()
        .map(|store| store.root.clone())
        .ok_or_else(|| std::io::Error::other("Local trace unavailable"))
}

fn active() -> bool {
    STORE.get().is_some_and(|store| store.enabled)
}

// Only small structural labels can enter a record. No arguments, message text,
// response bodies, credentials, project paths or protocol content.
fn label(name: &str) -> String {
    if name.len() <= 100
        && name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_./- ".contains(&c))
    {
        name.to_owned()
    } else {
        "other".into()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Row {
    run: String,
    trace: String,
    span: String,
    source: String,
    operation: String,
    stage: String,
    outcome: String,
    at: u64,
    duration_us: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    unattributed_us: Option<u64>,
    #[serde(default)]
    expected_wait: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    link: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    page: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    fault: Option<Fault>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    count: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    request: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    channel: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    dropped: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Fault {
    code: u64,
    id: Option<String>,
    causes: usize,
    #[serde(default)]
    source_codes: Vec<(Option<u64>, Option<i64>)>,
    handling: Vec<Fault>,
    omitted: usize,
}

fn uuid(text: &str) -> Option<String> {
    Uuid::parse_str(text).ok().map(|id| id.to_string())
}

impl Fault {
    pub(crate) fn from_data(code: u64, data: &Value, budget: &mut usize) -> Self {
        let children = data["handlingErrors"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default();
        let mut handling = Vec::new();
        for child in children {
            if *budget == 0 {
                break;
            }
            *budget -= 1;
            if let Some(code) = child["code"].as_u64() {
                handling.push(Self::from_data(code, &child["data"], budget));
            }
        }
        Self {
            code,
            id: data["errorId"].as_str().and_then(uuid),
            causes: data["sources"].as_array().map_or(0, Vec::len),
            source_codes: data["sources"]
                .as_array()
                .into_iter()
                .flatten()
                .take(16)
                .map(|cause| (cause["code"].as_u64(), cause["rawOsError"].as_i64()))
                .collect(),
            omitted: children.len() - handling.len(),
            handling,
        }
    }
}

impl Row {
    fn new(source: &str, operation: &str, stage: &str, outcome: &str, duration_us: u64) -> Self {
        let span = Uuid::new_v4().to_string();
        Self {
            trace: span.clone(),
            span,
            source: source.into(),
            operation: label(operation),
            stage: label(stage),
            outcome: label(outcome),
            at: now(),
            duration_us,
            ..Self::default()
        }
    }
    fn save(mut self) {
        if let Some(store) = STORE.get().filter(|s| s.enabled) {
            self.run.clone_from(&store.run);
            store.push(self);
        }
    }
    fn important(&self) -> bool {
        self.fault.is_some()
            || matches!(
                self.outcome.as_str(),
                "failed" | "unconfirmed" | "interrupted" | "delayed" | "unknown"
            )
            || self.stage == "large.send"
            || self.dropped.is_some()
    }
}

pub(crate) struct Operation {
    start: Instant,
    root: Row,
    dispatch: OnceLock<Instant>,
    // Bounded monotonic ranges. None means coverage could not be measured.
    intervals: std::sync::Mutex<Option<Vec<(u64, u64)>>>,
}

impl Operation {
    pub(crate) fn begin(name: &str, link: Option<&str>, main: bool) -> Option<Arc<Self>> {
        if !active()
            || matches!(
                name,
                "read_operation_trace"
                    | "record_page_trace"
                    | "reveal_operation_trace"
                    | "read_host_diagnostics"
                    | "get_startup_diagnostics"
            )
        {
            return None;
        }
        let name = if name
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_')
        {
            name
        } else {
            "other"
        };
        let mut root = Row::new(
            if main { "host" } else { "secondary" },
            name,
            "request",
            "observed",
            0,
        );
        root.link = link.and_then(uuid);
        let op = Arc::new(Self {
            start: Instant::now(),
            root,
            dispatch: OnceLock::new(),
            intervals: std::sync::Mutex::new(Some(Vec::new())),
        });
        op.root.clone().save();
        Some(op)
    }

    fn row(&self, stage: &str, outcome: &str, elapsed: Duration) -> Row {
        let mut row = Row::new(
            &self.root.source,
            &self.root.operation,
            stage,
            outcome,
            elapsed.as_micros() as u64,
        );
        row.trace.clone_from(&self.root.trace);
        row
    }

    fn measure(&self, stage: &str, outcome: &str, start: Instant, end: Instant) {
        let mut row = self.row(stage, outcome, end.duration_since(start));
        if stage == "worker.execute" {
            row.expected_wait =
                WORKER.with(|slot| slot.borrow().as_ref().is_some_and(|w| w.expected_wait));
        }
        if let Ok(mut ranges) = self.intervals.lock()
            && let Some(list) = ranges.as_mut()
        {
            if list.len() < 512 {
                list.push((
                    start.saturating_duration_since(self.start).as_micros() as u64,
                    end.saturating_duration_since(self.start).as_micros() as u64,
                ));
            } else {
                *ranges = None;
            }
        }
        row.save();
    }

    // Only use phases whose endpoints we observed on this clock. The outer
    // execute envelope includes the child workers and is not itself a phase.
    fn completion(&self, outcome: &str) -> Row {
        let mut row = self.row("reply", outcome, self.start.elapsed());
        if let Ok(mut ranges) = self.intervals.lock()
            && let Some(mut list) = ranges.take()
        {
            list.sort_unstable();
            let mut covered = 0;
            let mut cursor = 0;
            for (start, end) in list {
                let end = end.min(row.duration_us);
                covered += end.saturating_sub(cursor.max(start));
                cursor = cursor.max(end);
            }
            row.unattributed_us = Some(row.duration_us.saturating_sub(covered));
        }
        row
    }

    pub(crate) fn dispatch(&self) {
        let end = Instant::now();
        let _ = self.dispatch.set(end);
        self.measure("dispatch", "observed", self.start, end);
    }

    pub(crate) fn executed(&self) {
        self.row(
            "execute",
            "returned",
            self.dispatch.get().unwrap_or(&self.start).elapsed(),
        )
        .save();
    }

    pub(crate) fn reply(&self, outcome: &str, fault: Option<Fault>) {
        let mut row = self.completion(outcome);
        row.fault = fault;
        row.save();
    }

    pub(crate) fn finish(&self, outcome: &str, failure: Option<&ScopedError>) {
        let mut row = self.completion(outcome);
        if let Some(error) = failure {
            row.fault = Some(Fault::from_data(
                error.code.get().into(),
                &error.diagnostic_data(),
                &mut 12,
            ));
        }
        row.save();
    }
}

// An operation may await several independent workers. Only the one
// carrying an open-ended protocol call inherits its wait classification.
struct Worker {
    operation: Arc<Operation>,
    expected_wait: bool,
}
thread_local! { static WORKER: std::cell::RefCell<Option<Worker>> = const { std::cell::RefCell::new(None) }; }
fn current() -> Option<Arc<Operation>> {
    WORKER
        .with(|v| v.borrow().as_ref().map(|w| w.operation.clone()))
        .or_else(crate::response::native::operation)
}

pub(crate) fn blocking<T>(work: impl FnOnce() -> T) -> impl FnOnce() -> T {
    let parent = current();
    let queued = Instant::now();
    move || {
        struct Reset(Option<Worker>);
        impl Drop for Reset {
            fn drop(&mut self) {
                WORKER.with(|v| v.replace(self.0.take()));
            }
        }
        let worker = parent.clone().map(|operation| Worker {
            operation,
            expected_wait: false,
        });
        let _reset = Reset(WORKER.with(|v| v.replace(worker)));
        if let Some(op) = &parent {
            op.measure("worker.wait", "observed", queued, Instant::now());
        }
        let start = Instant::now();
        let result = work();
        if let Some(op) = parent {
            op.measure("worker.execute", "returned", start, Instant::now());
        }
        result
    }
}

fn observed(source: &str, name: &str, stage: &str, outcome: &str, us: u64) -> Row {
    let mut row = Row::new(source, name, stage, outcome, us);
    if let Some(op) = current() {
        row.trace.clone_from(&op.root.trace);
    }
    row
}

pub(crate) fn event(source: &str, name: &str, stage: &str, outcome: &str, us: u64) {
    if active() {
        observed(source, name, stage, outcome, us).save();
    }
}

pub(crate) fn failure(error: &ScopedError) {
    if !active() {
        return;
    }
    let mut row = observed("host", "diagnostic", "observation", "failed", 0);
    row.fault = Some(Fault::from_data(
        error.code.get().into(),
        &error.diagnostic_data(),
        &mut 12,
    ));
    row.save();
}

pub(crate) fn history(count: usize, earlier: bool, more: bool, elapsed: Duration) {
    if !active()
        || std::env::var_os("SDABLE_HISTORY_TIMING").as_deref() != Some(std::ffi::OsStr::new("1"))
    {
        return;
    }
    let mut row = observed(
        "storage",
        "history",
        if earlier { "earlier" } else { "latest" },
        if more { "more" } else { "end" },
        elapsed.as_micros() as u64,
    );
    row.count = Some(count as u64);
    row.save();
}

// The owner lives exactly as long as one ACP connection. A reused protocol
// request number on the next connection cannot complete this request.
#[derive(Default)]
pub(crate) struct Protocol {
    channel: Option<String>,
    requests: std::collections::BTreeMap<i64, (String, Instant, String)>,
}

impl Protocol {
    pub(crate) fn sending(&mut self, id: i64, method: &str, frame: &Value) {
        if !active() {
            return;
        }
        let method = match method {
            "initialize"
            | "authenticate"
            | "session/new"
            | "session/load"
            | "session/resume"
            | "_sdable/read-history"
            | "_session/steering"
            | "_session/steering/commit"
            | "session/prompt"
            | "session/cancel"
            | "session/set_mode"
            | "session/set_model"
            | "session/set_config_option" => method,
            _ => "other",
        };
        let mut row = observed("agent", method, "sending", "observed", 0);
        row.channel = Some(
            self.channel
                .get_or_insert_with(|| Uuid::new_v4().to_string())
                .clone(),
        );
        row.request = Some(id);
        row.expected_wait = matches!(method, "_session/steering" | "session/prompt");
        if row.expected_wait {
            WORKER.with(|slot| {
                if let Some(worker) = slot.borrow_mut().as_mut() {
                    worker.expected_wait = true;
                }
            });
        }
        row.count = frame
            .pointer("/params/prompt")
            .and_then(Value::as_array)
            .map(|v| v.len() as u64);
        if self.requests.len() >= 256 {
            self.requests.pop_first();
            row.dropped = Some(1);
        }
        self.requests
            .insert(id, (row.trace.clone(), Instant::now(), method.into()));
        row.save();
    }

    pub(crate) fn response(&mut self, id: i64, frame: &Value) {
        if !active() {
            return;
        }
        let request = self.requests.remove(&id);
        let outcome = if frame.get("error").is_some() {
            "failed"
        } else if frame.pointer("/result/stopReason").and_then(Value::as_str) == Some("cancelled") {
            "interrupted"
        } else if frame.get("result").is_some() {
            "returned"
        } else {
            "unknown"
        };
        let mut row = Row::new("agent", "unmatched", "response", outcome, 0);
        if let Some((trace, start, method)) = request {
            row.trace = trace;
            row.duration_us = start.elapsed().as_micros() as u64;
            row.expected_wait = matches!(method.as_str(), "_session/steering" | "session/prompt");
            row.operation = method;
        }
        row.channel = self.channel.clone();
        row.request = Some(id);
        row.save();
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PageEvent {
    page: String,
    link: Option<String>,
    phase: String,
    duration_us: u64,
    count: Option<u64>,
    at: u64,
}

pub(crate) fn page(events: Vec<PageEvent>) {
    if !active() {
        return;
    }
    for event in events.into_iter().take(64) {
        let Some(page) = uuid(&event.page) else {
            continue;
        };
        let outcome = match event.phase.as_str() {
            "received" | "ready" => "observed",
            "rejected" | "error" | "rejection" | "bootError" => "failed",
            "unconfirmed" => "unconfirmed",
            "delay" => "delayed",
            "refused" => "refused",
            _ => continue,
        };
        let mut row = Row::new("page", "page", &event.phase, outcome, event.duration_us);
        row.link = event.link.as_deref().and_then(uuid);
        row.page = Some(page);
        row.count = event.count;
        row.at = event.at;
        row.save();
    }
}

// The existing serializer supplies the actual buffer before the first write.
// Do not rescan or retain the payload.
pub(crate) struct WireWrite<'a, W> {
    writer: &'a mut W,
    first: bool,
    id: Option<i64>,
    channel: Option<String>,
    trace: Option<String>,
}

impl<'a, W> WireWrite<'a, W> {
    pub(crate) fn new(writer: &'a mut W, frame: &Value, protocol: &Protocol) -> Self {
        let id = frame.get("id").and_then(Value::as_i64);
        let trace = frame
            .get("method")
            .and(id)
            .and_then(|id| protocol.requests.get(&id))
            .map(|(trace, _, _)| trace.clone());
        Self {
            writer,
            first: true,
            id,
            channel: protocol.channel.clone(),
            trace,
        }
    }
}
impl<W: std::io::Write> std::io::Write for WireWrite<'_, W> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        if self.first && active() {
            self.first = false;
            let large = buf.len() >= 4 * 1024 * 1024;
            let mut row = observed(
                "agent",
                "wire",
                if large { "large.send" } else { "send.bytes" },
                "observed",
                0,
            );
            row.count = Some(buf.len() as u64);
            row.request = self.id;
            row.channel = self.channel.clone();
            if let Some(trace) = &self.trace {
                row.trace.clone_from(trace);
            }
            row.save();
            if large && let Some(store) = STORE.get() {
                store.flush();
            }
        }
        self.writer.write(buf)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.writer.flush()
    }
}
