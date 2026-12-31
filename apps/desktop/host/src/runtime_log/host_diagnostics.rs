use super::LogCursor;
pub(crate) type DiagnosticLogBatch = super::LogBatch<String>;
type LogBatch = DiagnosticLogBatch;
use sdable_core::error::{ErrorInput, ErrorScope, ScopedError};
use serde_json::{Value, json};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Seek, SeekFrom, Write},
    path::PathBuf,
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicU64, Ordering},
    },
    time::{SystemTime, UNIX_EPOCH},
};

pub(crate) mod crashes;
mod disclosure;
mod view;
pub(crate) use view::{read_for_display, startup_diagnostics};

const FILE_LIMIT: u64 = 2 * 1024 * 1024;
const RECORD_LIMIT: usize = 16 * 1024;
const TEXT_LIMIT: usize = 2048;
static STORE: OnceLock<Diagnostics> = OnceLock::new();

struct Writer {
    file: File,
    bytes: u64,
}
struct Diagnostics {
    path: PathBuf,
    build_identity: String,
    diagnostic_run: Option<String>,
    writer: Mutex<Writer>,
    omitted: AtomicU64,
}

pub(crate) fn install(root: PathBuf, build_identity: &str) -> Result<(), ErrorInput> {
    if STORE.get().is_some() {
        return Err("Host diagnostics already installed".into());
    }
    let diagnostics = Diagnostics::open(root, build_identity)?;
    STORE
        .set(diagnostics)
        .map_err(|_| ErrorInput::from("Host diagnostics already installed"))?;
    std::panic::set_hook(Box::new(|info| {
        if let Some(store) = STORE.get() {
            let payload = info
                .payload()
                .downcast_ref::<&str>()
                .copied()
                .or_else(|| info.payload().downcast_ref::<String>().map(String::as_str))
                .unwrap_or("non-string panic payload");
            let location = info.location().map(|location| {
                json!({
                    "file":location.file(), "line":location.line(), "column":location.column(),
                })
            });
            store.raw_panic(payload, location);
        }
    }));
    Ok(())
}

pub(super) fn trace_origin() -> Option<(PathBuf, String, String)> {
    let store = STORE.get()?;
    Some((
        store.path.parent()?.to_path_buf(),
        store.diagnostic_run.clone()?,
        store.build_identity.clone(),
    ))
}

pub(crate) fn record(error: &mut ScopedError) {
    record_in(STORE.get(), error);
}

pub(crate) fn record_component(error: &mut ScopedError, component: &'static str) {
    record_with_component(STORE.get(), error, Some(component));
}

pub(crate) fn record_observation(kind: &str, data: Value) {
    if let Some(store) = STORE.get() {
        let _ = store.observation(kind, data);
    }
}

fn record_in(store: Option<&Diagnostics>, error: &mut ScopedError) {
    record_with_component(store, error, None);
}

fn record_with_component(
    store: Option<&Diagnostics>,
    error: &mut ScopedError,
    component: Option<&str>,
) {
    let result = store
        .ok_or_else(|| io::Error::other("Host diagnostics are not installed"))
        .and_then(|store| store.record(error, component));
    if let Err(failure) = result {
        error.handling_failed(
            ErrorScope::named("errorHandlingFailed")
                .message(format!("Host local diagnostic was not saved: {failure}")),
        );
    }
}

pub(crate) fn read(cursor: Option<&LogCursor>) -> LogBatch {
    match STORE.get() {
        Some(store) => store.read(cursor),
        None => LogBatch {
            source: "hostDiagnostics".into(),
            cursor: cursor.cloned(),
            start: cursor.map_or(0, |cursor| cursor.offset),
            content: String::new(),
            discontinuity: false,
            has_more: false,
            error: Some("Host diagnostics are not installed".into()),
        },
    }
}

impl Diagnostics {
    fn open(root: PathBuf, build_identity: &str) -> io::Result<Self> {
        fs::create_dir_all(&root)?;
        let path = root.join("host-diagnostics.log");
        let (file, bytes) = open_active(&path)?;
        Ok(Self {
            path,
            build_identity: safe_text(build_identity),
            diagnostic_run: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .ok()
                .map(|time| format!("{}:{}", std::process::id(), time.as_nanos())),
            writer: Mutex::new(Writer { file, bytes }),
            omitted: AtomicU64::new(0),
        })
    }

    fn envelope(&self, kind: &str) -> Value {
        let thread = std::thread::current();
        json!({"kind":kind, "timestampUnixMs":SystemTime::now().duration_since(UNIX_EPOCH)
                .map(|duration| duration.as_millis()).ok(),
            "buildIdentity":self.build_identity, "processId":std::process::id(),
            "diagnosticRun":self.diagnostic_run, "threadId":format!("{:?}", thread.id()),
            "threadName":thread.name().map(safe_text),
            "runtimeTaskId":tokio::task::try_id().map(|id| id.to_string())})
    }

    fn record(&self, error: &ScopedError, component: Option<&str>) -> io::Result<()> {
        let kind = if crate::commands::agent_preparation::is_connection_error(error) {
            "agentConnectionObservation"
        } else if component == Some("agentWarmup") {
            "agentWarmupObservation"
        } else if crate::agents::is_expected_session_access_block(&error.clone().into()) {
            "sessionAccessObservation"
        } else {
            "structuredFailure"
        };
        if kind == "structuredFailure" {
            super::operation_trace::failure(error);
        }
        let mut record = self.envelope(kind);
        record["code"] = json!(error.code.get());
        if let Some(component) = component {
            record["component"] = json!(component);
        }
        record["data"] = diagnostic_attachment(error.diagnostic_data());
        let mut writer = self
            .writer
            .lock()
            .map_err(|_| io::Error::other("diagnostic writer lock poisoned"))?;
        self.write(&mut writer, record)
    }

    fn observation(&self, kind: &str, data: Value) -> io::Result<()> {
        let mut record = self.envelope(kind);
        record["data"] = data;
        let mut writer = self
            .writer
            .lock()
            .map_err(|_| io::Error::other("diagnostic writer lock poisoned"))?;
        self.write(&mut writer, record)
    }

    fn raw_panic(&self, payload: &str, location: Option<Value>) {
        let Ok(mut writer) = self.writer.try_lock() else {
            self.omitted.fetch_add(1, Ordering::Relaxed);
            return;
        };
        let mut record = self.envelope("panicObservation");
        record["payload"] = json!(panic_description(payload));
        record["location"] = location.unwrap_or(Value::Null);
        if self.write(&mut writer, record).is_err() {
            self.omitted.fetch_add(1, Ordering::Relaxed);
        }
    }

    fn write(&self, writer: &mut Writer, mut record: Value) -> io::Result<()> {
        let omitted = self.omitted.load(Ordering::Relaxed);
        if omitted > 0 {
            record["omittedPanicObservations"] = json!(omitted);
        }
        sanitize_text(&mut record);
        let mut text = disclosure::fit_record(record, RECORD_LIMIT - 1);
        text.push('\n');
        if !self.path.exists() && self.retained_matches_writer(writer)? {
            let (file, bytes) = open_active(&self.path)?;
            writer.file = file;
            writer.bytes = bytes;
        }
        if writer.bytes.saturating_add(text.len() as u64) > FILE_LIMIT {
            let replacement = self.path.with_extension("log.next");
            let file = OpenOptions::new()
                .create(true)
                .truncate(true)
                .write(true)
                .open(&replacement)?;
            fs::rename(&self.path, self.path.with_extension("log.1"))?;
            fs::rename(&replacement, &self.path)?;
            writer.file = file;
            writer.bytes = 0;
        }
        let actual_bytes = writer.file.metadata()?.len();
        if actual_bytes != writer.bytes {
            let (file, bytes) = open_active(&self.path)?;
            writer.file = file;
            writer.bytes = bytes;
        }
        writer.file.write_all(text.as_bytes())?;
        writer.file.flush()?;
        writer.bytes += text.len() as u64;
        if omitted > 0 {
            self.omitted.fetch_sub(omitted, Ordering::Relaxed);
        }
        Ok(())
    }

    fn retained_matches_writer(&self, writer: &Writer) -> io::Result<bool> {
        use std::os::unix::fs::MetadataExt;
        let retained = match fs::metadata(self.path.with_extension("log.1")) {
            Ok(retained) => retained,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
            Err(error) => return Err(error),
        };
        let owned = writer.file.metadata()?;
        Ok(retained.is_file() && (retained.dev(), retained.ino()) == (owned.dev(), owned.ino()))
    }

    fn read_raw(&self, cursor: Option<&LogCursor>) -> io::Result<LogBatch> {
        let active_bytes = match fs::metadata(&self.path) {
            Ok(metadata) => Some(metadata.len()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            Err(error) => return Err(error),
        };
        let retained = self.path.with_extension("log.1");
        let use_retained = match active_bytes {
            Some(0) => retained.is_file(),
            None => {
                let writer = self
                    .writer
                    .lock()
                    .map_err(|_| io::Error::other("diagnostic writer lock poisoned"))?;
                self.retained_matches_writer(&writer)?
            }
            _ => false,
        };
        let path = if use_retained { &retained } else { &self.path };
        let mut batch = super::read_batch(path, "hostDiagnostics", cursor, false)?;
        if use_retained {
            batch.discontinuity = true;
            batch.error = Some(
                "Active diagnostic file unavailable or empty; retained rotation is readable".into(),
            );
        }
        self.append_omission_notice(&mut batch);
        disclosure::record_loss_notice(&mut batch);
        Ok(batch)
    }

    fn read(&self, cursor: Option<&LogCursor>) -> LogBatch {
        self.read_raw(cursor).unwrap_or_else(|error| LogBatch {
            source: "hostDiagnostics".into(),
            cursor: cursor.cloned(),
            start: cursor.map_or(0, |cursor| cursor.offset),
            content: String::new(),
            discontinuity: false,
            has_more: false,
            error: Some(error.to_string()),
        })
    }

    fn append_omission_notice(&self, batch: &mut LogBatch) {
        let omitted = self.omitted.load(Ordering::Relaxed);
        if omitted > 0 {
            let notice = format!("{omitted} panic observations were not saved");
            batch.error = Some(match batch.error.take() {
                Some(error) => format!("{error}; {notice}"),
                None => notice,
            });
        }
    }
}

fn open_active(path: &std::path::Path) -> io::Result<(File, u64)> {
    let mut file = OpenOptions::new()
        .create(true)
        .read(true)
        .append(true)
        .open(path)?;
    let mut bytes = file.metadata()?.len();
    if bytes > 0 {
        file.seek(SeekFrom::End(-1))?;
        let mut tail = [0];
        file.read_exact(&mut tail)?;
        if tail[0] != b'\n' {
            file.write_all(b"\n")?;
            file.flush()?;
            bytes += 1;
        }
    }
    Ok((file, bytes))
}

fn diagnostic_attachment(mut data: Value) -> Value {
    if let Some(object) = data.as_object_mut() {
        let mut omitted_context = Vec::new();
        if let Some(context) = object.get_mut("context").and_then(Value::as_object_mut) {
            context.retain(|key, _| {
                let allowed = matches!(
                    key.as_str(),
                    "operation"
                        | "agent"
                        | "runtime"
                        | "agentConnectionStage"
                        | "command"
                        | "tool"
                        | "toolName"
                        | "requestId"
                        | "projectId"
                        | "sessionId"
                        | "turnId"
                        | "actionExecutionId"
                        | "changeId"
                        | "attemptId"
                        | "serviceId"
                        | "runtimeTaskId"
                        | "threadId"
                        | "source"
                        | "stage"
                        | "generation"
                        | "component"
                        | "executionOutcome"
                        | "reader"
                        | "connection"
                        | "instanceId"
                        | "observationId"
                        | "phase"
                        | "runtimeDiagnostics"
                        | "acp"
                        | "historyRead"
                        | "agentSessionAccess"
                );
                if !allowed {
                    omitted_context.push(key.clone());
                }
                allowed
            });
        }
        if !omitted_context.is_empty() {
            object.entry("diagnosticLosses").or_insert_with(|| json!([]))
                .as_array_mut().map(|losses| losses.push(json!({"reason":"contextDisclosure", "path":"$.context", "omittedCount":omitted_context.len(), "keys":omitted_context})));
        }
        if let Some(sources) = object.get_mut("sources").and_then(Value::as_array_mut) {
            for source in sources {
                *source = diagnostic_attachment(std::mem::take(source));
            }
        }
        if let Some(handling) = object
            .get_mut("handlingErrors")
            .and_then(Value::as_array_mut)
        {
            for error in handling {
                if let Some(object) = error.as_object_mut() {
                    object.retain(|key, _| matches!(key.as_str(), "code" | "data" | "message"));
                    if let Some(data) = object.get_mut("data") {
                        *data = diagnostic_attachment(std::mem::take(data));
                    }
                }
            }
        }
    }
    data
}

fn sanitize_text(value: &mut Value) {
    fn visit(
        value: &mut Value,
        path: &str,
        depth: usize,
        budget: &mut usize,
        losses: &mut Vec<Value>,
    ) {
        if depth > 16 || *budget == 0 {
            *value = json!("[Further diagnostic data omitted]");
            losses.push(json!({"reason":"diagnosticNodeLimit","path":path}));
            return;
        }
        *budget -= 1;
        match value {
            Value::String(text) => {
                let safe = safe_text(text);
                if safe.ends_with("[truncated]") {
                    losses.push(json!({"reason":"textLimit","path":path}));
                }
                *text = safe;
            }
            Value::Array(values) => {
                if values.len() > 64 {
                    losses.push(
                        json!({"reason":"itemLimit","path":path,"omittedCount":values.len()-64}),
                    );
                    values.truncate(64);
                }
                for (index, value) in values.iter_mut().enumerate() {
                    visit(
                        value,
                        &format!("{path}[{index}]"),
                        depth + 1,
                        budget,
                        losses,
                    );
                }
            }
            Value::Object(values) => {
                let mut keys = values.keys().cloned().collect::<Vec<_>>();
                keys.sort_by_key(|key| match key.as_str() {
                    "errorId" | "code" | "module" | "scenario" => 0,
                    "sources" | "causes" => 1,
                    "context" => 2,
                    "handlingErrors" => 3,
                    _ => 4,
                });
                for key in keys {
                    let value = values.get_mut(&key).expect("owned key");
                    let path = format!("{path}.{key}");
                    if matches!(
                        key.to_ascii_lowercase().replace(['-', '_'], "").as_str(),
                        "prompt"
                            | "systemprompt"
                            | "userprompt"
                            | "messages"
                            | "content"
                            | "body"
                            | "arguments"
                            | "toolarguments"
                            | "input"
                            | "output"
                            | "requestbody"
                            | "env"
                            | "environment"
                            | "fullparams"
                    ) {
                        *value = json!("[unrelated payload omitted]");
                        losses.push(json!({"reason":"payloadDisclosure","path":path}));
                    } else {
                        visit(value, &path, depth + 1, budget, losses);
                    }
                }
            }
            _ => {}
        }
    }
    let mut losses = Vec::new();
    visit(value, "$", 0, &mut 512, &mut losses);
    if !losses.is_empty() && value["data"].is_object() {
        let entry = value["data"]
            .as_object_mut()
            .unwrap()
            .entry("diagnosticLosses")
            .or_insert_with(|| json!([]));
        if let Some(existing) = entry.as_array_mut() {
            existing.extend(losses.into_iter().take(64));
        }
    }
}

// A bounds panic can quote arbitrary user content after the index.
pub(crate) fn panic_description(payload: &str) -> String {
    let detail = if [
        "byte index ",
        "start byte index ",
        "end byte index ",
        "begin > end (",
        "begin <= end (",
    ]
    .iter()
    .any(|prefix| payload.starts_with(prefix))
    {
        payload
            .split_once('`')
            .map_or(payload, |(description, _)| description)
    } else {
        payload
    };
    safe_text(detail)
}

fn safe_text(text: &str) -> String {
    let mut safe = crate::agents::redact_diagnostic_text(text);
    if safe.len() > TEXT_LIMIT {
        let mut end = TEXT_LIMIT;
        while !safe.is_char_boundary(end) {
            end -= 1;
        }
        safe.truncate(end);
        safe.push_str("[truncated]");
    }
    safe
}

#[cfg(test)]
mod tests;
