use super::*;
use sdable_core::error::ErrorInput;

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct CapabilityContract {
    id: String,
    description: String,
    input_schema: Value,
    read_only: bool,
    annotations: Value,
    binding: CapabilityBinding,
}
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
enum CapabilityBinding {
    AcpMcpTool,
}

pub(crate) fn attach_catalog(tools: &mut Vec<agents::DynamicTool>) -> Result<(), ErrorInput> {
    let mut names = BTreeSet::new();
    for tool in tools.iter() {
        if !names.insert(tool.name.clone())
            || tool.name.as_str() == agents::SdableTool::ListCapabilities.as_str()
        {
            return Err(sdable_core::error::ErrorInput::message(format!(
                "Duplicate capability: {}",
                tool.name
            )));
        }
    }
    let entries: Vec<CapabilityContract> = tools
        .iter()
        .map(|tool| CapabilityContract {
            id: tool.name.to_string(),
            description: tool.description.clone(),
            input_schema: tool.input_schema.clone(),
            read_only: tool.effects.is_read_only(),
            annotations: tool.effects.annotations(),
            binding: CapabilityBinding::AcpMcpTool,
        })
        .collect();
    tools.push(agents::DynamicTool {
        name: agents::SdableTool::ListCapabilities.into(), effects: agents::ToolEffects::read_only(Some(false)),
        description: "List capabilities admitted for this Turn. Supply 1–16 distinct exact names to inspect their full contracts. Availability does not confer permission; native capabilities remain separately negotiated.".into(),
        input_schema: json!({"type":"object","properties":{"names":{"type":"array","minItems":1,"maxItems":16,"uniqueItems":true,"items":{"type":"string"}}},"additionalProperties":false}),
        action_execution_id: None,
        handler: agents::tool_handler(move |args| {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct Request { names: Option<Vec<String>> }
            let request: Request = serde_json::from_value(args).map_err(|e| agents::tool_rejection(format!("Invalid capability request: {e}")))?;
            if let Some(names) = request.names {
                let unique: BTreeSet<_> = names.iter().collect();
                if names.is_empty() || names.len() > 16 || unique.len() != names.len() {
                    return Err(agents::tool_rejection("Provide 1–16 distinct exact tool names"));
                }
                let selected: Result<Vec<_>, _> = names.iter().map(|name| entries.iter().find(|entry| &entry.id == name).ok_or_else(|| agents::tool_rejection(format!("Unknown tool {name}; reread the current capability directory")))).collect();
                Ok(json!({"capabilities":selected?}))
            } else {
                let summaries: Vec<_> = entries.iter().map(|entry| json!({
                    "id":entry.id, "description":entry.description.split_once(". ").map_or(entry.description.as_str(), |(first, _)| first),
                    "readOnly":entry.read_only, "annotations":entry.annotations, "binding":entry.binding
                })).collect();
                Ok(json!({"capabilities":summaries}))
            }
        }),
    });
    Ok(())
}
