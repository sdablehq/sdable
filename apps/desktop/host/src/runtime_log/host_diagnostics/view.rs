use super::*;
use crate::startup::StartupDiagnostic;
use std::collections::BTreeMap;

pub(crate) fn startup_diagnostics() -> Vec<StartupDiagnostic> {
    match STORE
        .get()
        .and_then(|store| store.diagnostic_run.as_deref())
    {
        Some(run) => project(&read(None).content, run),
        None => Vec::new(),
    }
}

pub(crate) fn read_for_display(
    cursor: Option<&LogCursor>,
) -> Result<LogBatch, crate::response::CommandError> {
    read_for_display_in(STORE.get(), cursor)
}

fn read_for_display_in(
    store: Option<&Diagnostics>,
    cursor: Option<&LogCursor>,
) -> Result<LogBatch, crate::response::CommandError> {
    let result: io::Result<LogBatch> = (|| {
        let store = store.ok_or_else(|| io::Error::other("Host diagnostics are not installed"))?;
        let mut batch = store.read_raw(cursor)?;
        // Preserve the byte cursor into the original log. A page may cut a JSON
        // record in half, so display only whole records at page boundaries.
        batch.content = batch
            .content
            .split_inclusive('\n')
            .enumerate()
            .filter_map(|(index, line)| match serde_json::from_str::<Value>(line) {
                Ok(record)
                    if matches!(
                        record["kind"].as_str(),
                        Some("agentConnectionObservation" | "agentSourceDiscovery")
                    ) =>
                {
                    None
                }
                Err(_)
                    if (index == 0 && batch.start > 0)
                        || (batch.has_more && !line.ends_with('\n')) =>
                {
                    None
                }
                _ => Some(line),
            })
            .collect();
        Ok(batch)
    })();
    result.map_err(|source| {
        let mut failure = ErrorScope::named("read_host_diagnostics").source(source);
        record_in(store, &mut failure);
        crate::response::CommandError::Failure(failure)
    })
}

fn task_id(record: &Value) -> Option<&str> {
    record["data"]["context"]["runtimeTaskId"]
        .as_str()
        .or_else(|| record["runtimeTaskId"].as_str())
}

pub(super) fn project(content: &str, current_run: &str) -> Vec<StartupDiagnostic> {
    let records = content
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .collect::<Vec<_>>();
    let mut diagnostics: BTreeMap<String, StartupDiagnostic> = BTreeMap::new();
    for record in records.iter().filter(|record| {
        record["kind"] == "structuredFailure"
            && record["diagnosticRun"].as_str() == Some(current_run)
    }) {
        let Some(id) = record["data"]["errorId"]
            .as_str()
            .filter(|id| !id.is_empty())
        else {
            continue;
        };
        let Some(code) = record["code"]
            .as_u64()
            .and_then(|code| u32::try_from(code).ok())
        else {
            continue;
        };
        let mut data = record["data"].clone();
        if !data.is_object() {
            continue;
        }
        let mut attachment = record.clone();
        if let Some(object) = attachment.as_object_mut() {
            object.remove("data");
        }
        let observations = match (record["diagnosticRun"].as_str(), task_id(record)) {
            (Some(run), Some(task)) => records
                .iter()
                .filter(|raw| {
                    raw["kind"] == "panicObservation"
                        && raw["diagnosticRun"].as_str() == Some(run)
                        && raw["runtimeTaskId"].as_str() == Some(task)
                })
                .cloned()
                .collect::<Vec<_>>(),
            _ => Vec::new(),
        };
        attachment["sameTaskObservations"] = json!(observations);
        let mut attachments = diagnostics
            .get(id)
            .and_then(|prior| prior.data["hostDiagnostic"]["records"].as_array())
            .cloned()
            .unwrap_or_default();
        attachments.push(attachment);
        data["hostDiagnostic"] = json!({"records":attachments});
        let technical_detail = data["technicalDetail"]
            .as_str()
            .unwrap_or("Diagnostic detail unavailable")
            .to_owned();
        let scenario = data["scenario"]
            .as_str()
            .unwrap_or("hostDiagnostic")
            .to_owned();
        diagnostics.insert(
            id.to_owned(),
            StartupDiagnostic {
                id: id.to_owned(),
                code,
                scenario,
                component: record["component"]
                    .as_str()
                    .unwrap_or("hostDiagnostics")
                    .into(),
                summary: "Host execution reported a failure".into(),
                technical_detail,
                data,
            },
        );
    }
    diagnostics.into_values().collect()
}

#[cfg(test)]
mod tests;
