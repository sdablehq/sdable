use super::*;
use sdable_core::agent_context::{BATCH_TEXT_BYTES, BatchContextRequest};
use sdable_core::error::ErrorInput;
use serde_json::{Value, json};

pub(crate) fn batch_context_tool<T: Into<agents::ToolOutcome> + 'static>(
    read: impl Fn(BatchContextRequest) -> Result<T, ErrorInput> + Send + Sync + 'static,
) -> agents::DynamicTool {
    let properties = json!({
        "ids":{"type":"array","minItems":1,"maxItems":16,"items":{"type":"string","minLength":1,"maxLength":256}},
        "operation":{"type":"string","enum":["index","materials","guides"],"description":"index: only operation, version, offset. materials: only operation, requests, startIndex. catalogVersion is never a request field."},
        "version":{"type":"string","description":"operation=index only: copy the index response top-level version for continuation. Omit on first index read. Forbidden for materials; never rename to catalogVersion."},
        "offset":{"type":"integer","minimum":0,"description":"operation=index only: copy index nextOffset. Omit initially. Forbidden at top level for materials. Never null."},
        "startIndex":{"type":"integer","minimum":0,"description":"For materials only: returned nextRequestIndex; resend the same requests."},
        "requests":{"type":"array","description":"operation=materials only, required: each item carries its own exact ref and material version from index items, plus optional material offset.","minItems":1,"maxItems":16,"items":{
            "type":"object","additionalProperties":false,"required":["ref","version"],
            "properties":{
                "ref":{"type":"string","minLength":1,"maxLength":256},
                "version":{"type":"string","minLength":1,"maxLength":128,"description":"Exact material version returned by index, not catalog version."},
                "offset":{"type":"integer","minimum":0,"description":"Material nextOffset in characters; omit initially. Never null."}
            }
        }}
    });
    agents::DynamicTool {
        effects: agents::ToolEffects::read_only(Some(false)),
        name: agents::SdableTool::ReadContextBatch.into(),
        description: ("Read current scoped context in batches from ONE Session snapshot. To read current accepted Guides by IDs from the scoped material index, use {operation:'guides',ids:['guide:1']}; 1-16 IDs, per-item current content/revision or unavailable error. No use is recorded. Inspect every item.  Prefer this for catalog discovery and multiple materials. First call {operation:'index'}: up to 200 entries (instead of 40), bounded to 128 KiB of JSON text. For index continuation send {operation:'index',version:'top-level version returned by index',offset:200}, replacing 200 with the returned numeric nextOffset. Index accepts only operation, version and offset. A null or absent nextOffset means STOP; never send null. Prepared Current Spec directory entries may omit characters until the selected text is read. Then call {operation:'materials',requests:[{ref:'exact ref from catalog',version:'that material version'},{ref:'another ref',version:'its version'}]}. Materials accepts only operation, requests and optional startIndex. Do not send top-level version or offset for materials. catalogVersion is NOT a request field for either operation; never send it. Use 1-16 requests. Each material returns the same exact text page as sdable_read_context (up to 12000 characters) and its own nextOffset; include offset to read another page. Batch items retain requestIndex, status=ok/result or status=error/error; inspect EVERY item. Any item error marks the MCP result isError while preserving successful items; retry only failed or deferred items as appropriate. nextRequestIndex is separate from material nextOffset: if numeric, resend the SAME requests with startIndex=nextRequestIndex for items deferred by the 128 KiB text budget. No result for deferred items is implied. Material versions are not catalog versions. On stale/missing material refresh operation=index and select current refs/versions; never silently reuse stale values. Missing/oversized originals may require a single sdable_read_context. Image originals remain attachments associated with their requestIndex/ref, not encoded text; up to 16 attachments, outside the text budget. Read only relevant materials. Read-only: no arbitrary files, cross-Session scope, writes or authority changes.").to_owned(),
        input_schema: json!({
            "type":"object", "additionalProperties":false, "required":["operation"],
            "properties": properties,
            "oneOf":[
                {"type":"object","required":["operation","ids"],"additionalProperties":false,"properties":{"operation":{"const":"guides"},"ids":properties["ids"]}},
                {"type":"object","required":["operation"],"additionalProperties":false,"properties":{"operation":{"const":"index"},"version":properties["version"],"offset":properties["offset"]}},
                {"type":"object","required":["operation","requests"],"additionalProperties":false,"properties":{"operation":{"const":"materials"},"requests":properties["requests"],"startIndex":properties["startIndex"]}}
            ]
        }),
        action_execution_id: None,
        handler: agents::tool_handler(move |value| {
            let request = serde_json::from_value(value).map_err(|error| {
                agents::tool_rejection(format!("Invalid batch context arguments: {error}"))
            })?;
            let mut result: agents::ToolOutcome = read(request)?.into();
            if result
                .data
                .as_ref()
                .and_then(|data| data.get("items"))
                .and_then(Value::as_array)
                .is_some_and(|items| items.iter().any(|item| item["status"] == "error"))
            {
                result.is_error = true;
                result.message = "Some context items could not be read; inspect each item".into();
            }
            Ok(result)
        }),
    }
}

pub(super) fn attach_images(
    mut result: Value,
    evidence: &[sdable_core::evidence::EvidenceRecord],
    documents: &[sdable_core::session_context::ContextDocument],
    directory: &std::path::Path,
    report: impl Fn(sdable_core::error::ScopedError),
) -> Result<agents::ToolOutcome, ErrorInput> {
    let mut attachments = Vec::new();
    if let Some(items) = result["items"].as_array_mut() {
        for item in items.iter_mut().filter(|item| item["status"] == "ok") {
            match super::attach_image(item["result"].clone(), evidence, documents, directory) {
                Ok(mut attached) => {
                    for image in attached.content.take().unwrap_or_default() {
                        attachments.push((
                            item["requestIndex"].clone(),
                            item["ref"].clone(),
                            image,
                        ));
                    }
                    item["result"] = attached.data.take().unwrap_or(Value::Null);
                }
                Err(error) => {
                    item.as_object_mut().expect("batch item").remove("result");
                    item["status"] = json!("error");
                    let error = crate::response::transport_error(
                        sdable_core::error::ErrorScope::named("agentToolFailed"),
                        error,
                    );
                    item["error"] = json!(error.technical_detail);
                    item["diagnostic"] = error.diagnostic_data();
                    report(error);
                }
            }
        }
    }
    while result.to_string().len() > BATCH_TEXT_BYTES {
        let items = result["items"]
            .as_array_mut()
            .ok_or("Invalid batch items")?;
        if items.len() <= 1 {
            return Err(
                "Context attachment metadata exceeds batch text budget; use sdable_read_context"
                    .into(),
            );
        }
        let deferred = items.pop().expect("item");
        let index = deferred["requestIndex"].clone();
        attachments.retain(|(request_index, _, _)| *request_index != index);
        result["nextRequestIndex"] = index;
    }
    let refused = result["items"]
        .as_array()
        .is_some_and(|items| items.iter().any(|item| item["status"] == "error"));
    let mut content = Vec::new();
    for (index, reference, image) in attachments {
        content.push(json!({"type":"text", "text":format!("Original image for requestIndex={index}, ref={reference}")}));
        content.push(image);
    }
    let outcome = if refused {
        agents::ToolOutcome::failed(
            "Some context items could not be read; inspect each item",
            Some(result),
        )
    } else {
        agents::ToolOutcome::success("Context batch read", result)
    };
    Ok(outcome.with_content(content))
}

#[cfg(test)]
mod tests;
