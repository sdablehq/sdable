use super::*;

fn loss(record: &mut Value, path: &str, count: usize) {
    let data = &mut record["data"];
    if !data.is_object() {
        *data = json!({"upstreamData":data.take()});
    }
    let losses = data
        .as_object_mut()
        .unwrap()
        .entry("diagnosticLosses")
        .or_insert_with(|| json!([]));
    if !losses.is_array() {
        *losses = json!([]);
    }
    losses
        .as_array_mut()
        .unwrap()
        .push(json!({"reason":"recordLimit", "path":path,"omittedCount":count}));
    data["diagnosticsTruncated"] = json!(true);
}

pub(super) fn fit_record(mut record: Value, limit: usize) -> String {
    record = serde_json::from_str(&crate::agents::project_tool_value(&record, usize::MAX).0)
        .expect("owned JSON from structured projector");
    if record.to_string().len() <= limit {
        return record.to_string();
    }
    if let Some(data) = record.get_mut("data").and_then(Value::as_object_mut) {
        let removable = data
            .keys()
            .filter(|key| {
                !matches!(
                    key.as_str(),
                    "errorId"
                        | "module"
                        | "scenario"
                        | "technicalDetail"
                        | "context"
                        | "sources"
                        | "handlingErrors"
                        | "scopes"
                        | "diagnosticLosses"
                        | "projectionIncomplete"
                )
            })
            .cloned()
            .collect::<Vec<_>>();
        for key in removable {
            data.remove(&key);
        }
    }
    loss(&mut record, "$.data.extensions", 1);
    if record.to_string().len() <= limit {
        return record.to_string();
    }
    if let Some(sources) = record["data"]["sources"].as_array_mut() {
        if sources.len() > 2 {
            let omitted = sources.len() - 2;
            let last = sources.pop().unwrap();
            sources.truncate(1);
            sources.push(last);
            loss(&mut record, "$.data.sources", omitted);
        }
    }
    if record.to_string().len() <= limit {
        return record.to_string();
    }
    if let Some(handling) = record["data"]["handlingErrors"].as_array_mut() {
        let count = handling.len();
        if count > 0 {
            handling.clear();
            loss(&mut record, "$.data.handlingErrors", count);
        }
    }
    for budget in [512, 128, 32] {
        let count = shorten(&mut record, budget);
        if count > 0 {
            loss(&mut record, "$.strings", count);
        }
        if record.to_string().len() <= limit {
            return record.to_string();
        }
    }
    let data = &record["data"];
    let deepest = data["sources"]
        .as_array()
        .and_then(|sources| sources.last())
        .map(|source| {
            let mut kept = json!({});
            for key in ["name", "message", "rawOsError", "ioKind", "code", "errorId"] {
                if let Some(value) = source
                    .get(key)
                    .filter(|value| !value.is_array() && !value.is_object())
                {
                    kept[key] = value.clone();
                }
            }
            kept
        });
    let mut essential = json!({"errorId":data["errorId"],"module":data["module"],"scenario":data["scenario"],
        "technicalDetail":data["technicalDetail"], "sources":deepest.into_iter().collect::<Vec<_>>(),
        "diagnosticsTruncated":true,"diagnosticLosses":[{"reason":"recordLimit","path":"$.data.containers"}]});
    if let Some(context) = data["context"].as_object() {
        for key in [
            "operation",
            "connection",
            "instanceId",
            "observationId",
            "phase",
            "sessionId",
            "runtimeTaskId",
        ] {
            if let Some(value) = context
                .get(key)
                .filter(|value| !value.is_array() && !value.is_object())
            {
                essential["context"][key] = value.clone();
            }
        }
    }
    let original_bytes = record.to_string().len();
    essential["diagnosticLosses"][0]["omittedBytesAtLeast"] =
        json!(original_bytes.saturating_sub(limit));
    record["data"] = essential;
    record.to_string()
}

fn shorten(value: &mut Value, limit: usize) -> usize {
    match value {
        Value::String(text) if text.len() > limit => {
            let mut end = limit;
            while !text.is_char_boundary(end) {
                end -= 1;
            }
            text.truncate(end);
            1
        }
        Value::Array(values) => values.iter_mut().map(|value| shorten(value, limit)).sum(),
        Value::Object(values) => values
            .iter_mut()
            .filter(|(key, _)| {
                !matches!(
                    key.as_str(),
                    "errorId"
                        | "module"
                        | "scenario"
                        | "instanceId"
                        | "observationId"
                        | "phase"
                        | "runtimeTaskId"
                        | "connection"
                        | "sessionId"
                )
            })
            .map(|(_, value)| shorten(value, limit))
            .sum(),
        _ => 0,
    }
}

pub(super) fn record_loss_notice(batch: &mut LogBatch) {
    let invalid = batch
        .content
        .lines()
        .filter(|line| !line.trim().is_empty() && serde_json::from_str::<Value>(line).is_err())
        .count();
    if invalid > 0 {
        let notice = format!(
            "{invalid} incomplete or invalid diagnostic records; complete records remain readable"
        );
        batch.error = Some(match batch.error.take() {
            Some(prior) => format!("{prior}; {notice}"),
            None => notice,
        });
    }
}
