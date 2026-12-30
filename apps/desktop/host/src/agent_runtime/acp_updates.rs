use super::*;
use sdable_core::error::ErrorInput;

mod content_blocks;
mod item_status;
mod message_phase;
mod plan_windows;
pub(super) mod reasoning_channel;
mod tool_data;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum AcpSessionUpdateEffect {
    NotSessionUpdate,
    VisibleChanged,
    TextAppended { index: usize, from: usize },
    ControlOnly,
}

#[derive(Debug, Clone)]
pub(super) struct AcpStreamUpdate {
    pub usage: Option<Value>,
    pub content: AcpSessionUpdateEffect,
    pub native_changed: bool,
}

impl AcpSessionUpdateEffect {
    pub(super) fn with_native_change(self, native_changed: bool) -> AcpStreamUpdate {
        AcpStreamUpdate {
            content: self,
            native_changed,
            usage: None,
        }
    }

    pub(super) fn is_visible(self) -> bool {
        matches!(self, Self::VisibleChanged | Self::TextAppended { .. })
    }
}

// Only the live prompt consumes this snapshot. ACP reports cumulative session
// cost and current context occupancy, never an incremental bill for this Turn.
pub(super) fn live_usage(
    value: &Value,
    session: &str,
    provider: AcpProviderId,
) -> Option<AcpStreamUpdate> {
    let params = &value["params"];
    let update = &params["update"];
    if value["method"] != "session/update"
        || params["sessionId"] != session
        || update["sessionUpdate"] != "usage_update"
        || !provider_definition(provider)
            .local
            .usage_belongs_to_prompt(update)
    {
        return None;
    }
    let mut usage = json!({
        "used": update["used"].as_u64()?,
        "size": update["size"].as_u64()?,
    });
    if let Some(amount) = update["cost"]["amount"].as_f64()
        && amount >= 0.0
        && let Some(unit) = update["cost"]["currency"].as_str()
        && !unit.is_empty()
        && unit.len() <= 16
        && unit.bytes().all(|b| b.is_ascii_alphabetic())
    {
        usage["cost"] = json!({"amount": amount, "currency": unit});
    }
    Some(AcpStreamUpdate {
        content: AcpSessionUpdateEffect::ControlOnly,
        native_changed: false,
        usage: Some(usage),
    })
}

fn acp_update_status(value: Option<&str>) -> SessionMessagePartStatus {
    match value {
        Some("completed") => SessionMessagePartStatus::Complete,
        Some("failed") => SessionMessagePartStatus::Failed,
        Some("pending" | "in_progress") => SessionMessagePartStatus::Running,
        _ => SessionMessagePartStatus::Incomplete,
    }
}

pub(super) fn acp_content_text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Array(items) => items
            .iter()
            .map(acp_content_text)
            .filter(|text| !text.is_empty())
            .collect::<Vec<_>>()
            .join("\n"),
        Value::Object(object) => {
            if object.get("type").and_then(Value::as_str) == Some("content") {
                return object
                    .get("content")
                    .map(acp_content_text)
                    .unwrap_or_default();
            }
            object
                .get("text")
                .map(acp_content_text)
                .or_else(|| object.get("content").map(acp_content_text))
                .unwrap_or_default()
        }
        _ => String::new(),
    }
}

fn acp_plan_text(entries: &Value) -> Result<String, ErrorInput> {
    let entries = entries
        .as_array()
        .ok_or_else(|| "ACP plan update omitted entries")?;
    entries
        .iter()
        .map(|entry| {
            let content = entry
                .get("content")
                .and_then(Value::as_str)
                .ok_or_else(|| "ACP plan entry omitted content")?;
            let marker = match entry.get("status").and_then(Value::as_str) {
                Some("completed") => "[x]",
                Some("in_progress") => "[-]",
                _ => "[ ]",
            };
            Ok(format!("{marker} {content}"))
        })
        .collect::<Result<Vec<_>, ErrorInput>>()
        .map(|lines| lines.join("\n"))
}

fn message_part_owned(id: &str, prefix: &str) -> bool {
    id == prefix
        || id
            .strip_prefix(prefix)
            .is_some_and(|rest| rest.starts_with(":text:") || rest.starts_with(":content:"))
}

fn message_text_part_id(snapshot: &AgentTurnSnapshot, provider_id: &str) -> String {
    let prefix = format!("acp-message:{provider_id}");
    let last = snapshot.parts.iter().rev().find(|part| {
        message_part_owned(&part.id, &prefix)
            && matches!(
                part.kind,
                SessionMessagePartKind::Text | SessionMessagePartKind::Content
            )
    });
    if let Some(part) = last.filter(|part| part.kind == SessionMessagePartKind::Text) {
        return part.id.clone();
    }
    let text_parts = snapshot
        .parts
        .iter()
        .filter(|part| {
            part.kind == SessionMessagePartKind::Text && message_part_owned(&part.id, &prefix)
        })
        .count();
    if text_parts == 0 {
        prefix
    } else {
        format!("{prefix}:text:{}", text_parts + 1)
    }
}

pub(super) fn last_message_part_id(
    snapshot: &AgentTurnSnapshot,
    message_id: &str,
) -> Option<String> {
    let prefix = format!("acp-message:{message_id}");
    snapshot
        .parts
        .iter()
        .rev()
        .find(|part| {
            message_part_owned(&part.id, &prefix)
                && matches!(
                    part.kind,
                    SessionMessagePartKind::Text | SessionMessagePartKind::Content
                )
        })
        .map(|part| part.id.clone())
}

fn push_message_content_part(
    snapshot: &mut AgentTurnSnapshot,
    provider_id: &str,
    message_id: Option<&str>,
    block: sdable_core::session::SessionContentBlock,
) -> AcpSessionUpdateEffect {
    let prefix = format!("acp-message:{provider_id}");
    let number = snapshot
        .parts
        .iter()
        .filter(|part| {
            part.kind == SessionMessagePartKind::Content && message_part_owned(&part.id, &prefix)
        })
        .count()
        + 1;
    let id = format!("{prefix}:content:{number}");
    let index = snapshot.part_index(&id, SessionMessagePartKind::Content);
    let part = &mut snapshot.parts[index];
    part.content = Some(block);
    part.status = SessionMessagePartStatus::Complete;
    if let Some(message_id) = message_id {
        let parts = snapshot
            .acp_message_parts
            .entry(message_id.to_owned())
            .or_default();
        if !parts.contains(&id) {
            parts.push(id);
        }
    }
    AcpSessionUpdateEffect::VisibleChanged
}

#[cfg(test)]
pub(super) fn apply_acp_session_update(
    snapshot: &mut AgentTurnSnapshot,
    notification: &Value,
    provider: AcpProviderId,
) -> Result<AcpSessionUpdateEffect, ErrorInput> {
    apply_acp_session_update_with_capabilities(
        snapshot,
        notification,
        provider,
        &mut connection_capabilities::ConnectionCapabilities::default(),
    )
    .map(|update| update.content)
}

pub(super) fn apply_acp_session_update_with_capabilities(
    snapshot: &mut AgentTurnSnapshot,
    notification: &Value,
    provider: AcpProviderId,
    capabilities: &mut connection_capabilities::ConnectionCapabilities,
) -> Result<AcpStreamUpdate, ErrorInput> {
    if notification.get("method").and_then(Value::as_str) != Some("session/update") {
        return Ok(AcpSessionUpdateEffect::NotSessionUpdate.with_native_change(false));
    }
    let update = notification
        .pointer("/params/update")
        .ok_or_else(|| "ACP session/update omitted params.update")?;
    if update.get("sessionUpdate").and_then(Value::as_str) == Some("sdable_item_status") {
        return item_status::apply(snapshot, notification, provider)
            .map(|content| content.with_native_change(false));
    }
    match update.get("sessionUpdate").and_then(Value::as_str) {
        Some("agent_message_chunk") | Some("agent_thought_chunk") => {
            let reasoning =
                update.get("sessionUpdate").and_then(Value::as_str) == Some("agent_thought_chunk");
            let message_id = update
                .get("messageId")
                .and_then(Value::as_str)
                .filter(|id| !id.is_empty());
            let provider_id = message_id.unwrap_or("default");
            if !reasoning {
                if let Some(content) = update.get("content") {
                    if content_blocks::is_standard(content) {
                        return Ok(push_message_content_part(
                            snapshot,
                            provider_id,
                            message_id,
                            content_blocks::parse(content)?,
                        )
                        .with_native_change(false));
                    }
                }
            }
            let text = update
                .get("content")
                .map(acp_content_text)
                .unwrap_or_default();
            let kind = if reasoning {
                SessionMessagePartKind::Reasoning
            } else {
                SessionMessagePartKind::Text
            };
            let channel = if reasoning {
                reasoning_channel::normalize(provider, update)?
            } else {
                None
            };
            let id = if reasoning {
                reasoning_channel::part_id(snapshot, provider_id, channel)?
            } else {
                message_text_part_id(snapshot, provider_id)
            };
            let phase = if !reasoning && message_id.is_some() {
                message_phase::normalize(provider, update)?
            } else {
                None
            };
            let existing = snapshot.parts.iter().find(|part| part.id == id);
            let complete = update
                .pointer("/_meta/sdable.com~1item-status")
                .and_then(Value::as_str)
                == Some("completed");
            if text.is_empty()
                && (existing.is_none() || (phase.is_none() && channel.is_none() && !complete))
            {
                return Ok(AcpSessionUpdateEffect::ControlOnly.with_native_change(false));
            }
            if let Some(message_id) = message_id {
                if snapshot
                    .acp_message_parts
                    .iter()
                    .any(|(owner, parts)| owner != message_id && parts.contains(&id))
                {
                    return Err("ACP Part identity belongs to another messageId".into());
                }
            }
            let category_changed = existing.is_some_and(|part| {
                channel.is_some_and(|channel| part.activity_kind != Some(channel.activity_kind()))
            });
            let native_changed = category_changed
                && existing.is_some_and(|part| {
                    part.provider_turn_id.is_some() && part.provider_item_id.is_some()
                });
            let status_changed = complete
                && existing.is_some_and(|part| part.status != SessionMessagePartStatus::Complete);
            if let Some((phase, _)) = phase {
                if snapshot.parts.iter().any(|part| {
                    part.id == id && part.message_phase.is_some_and(|previous| previous != phase)
                }) {
                    return Err("ACP message phase conflicts for the same messageId".into());
                }
            }
            let phase = phase.and_then(|(phase, source)| {
                capabilities
                    .observe(
                        connection_capabilities::ConnectionCapability::MessagePhase,
                        source,
                    )
                    .then_some(phase)
            });
            if let Some(message_id) = message_id {
                let parts = snapshot
                    .acp_message_parts
                    .entry(message_id.to_owned())
                    .or_default();
                if !parts.contains(&id) {
                    parts.push(id.clone());
                }
            }
            let index = snapshot.part_index(&id, kind);
            let part = &mut snapshot.parts[index];
            if let Some(channel) = channel {
                part.activity_kind = Some(channel.activity_kind());
            }
            if let Some(phase) = phase {
                part.message_phase = Some(phase);
            }
            let from = part.text.len();
            part.text.push_str(&text);
            if complete {
                part.status = SessionMessagePartStatus::Complete;
            }
            let content = if category_changed || status_changed {
                AcpSessionUpdateEffect::VisibleChanged
            } else {
                AcpSessionUpdateEffect::TextAppended { index, from }
            };
            Ok(content.with_native_change(native_changed))
        }
        Some("plan") => {
            let text = acp_plan_text(
                update
                    .get("entries")
                    .ok_or_else(|| "ACP plan update omitted entries")?,
            )?;
            plan_windows::update_plan(snapshot, &update["entries"], text)?;
            Ok(AcpSessionUpdateEffect::VisibleChanged.with_native_change(false))
        }
        Some("tool_call") | Some("tool_call_update") => {
            let id = update
                .get("toolCallId")
                .and_then(Value::as_str)
                .ok_or_else(|| "ACP tool update omitted toolCallId")?;
            let binding = super::tool_invocation::from_update(update, provider)?;
            super::tool_invocation::validate(snapshot, id, binding.as_ref())?;
            plan_windows::observe_call(snapshot, id);
            let known = snapshot.parts.iter().any(|part| part.id == id);
            let part = snapshot.part_mut(id, SessionMessagePartKind::ToolCall);
            if !known && update.get("status").is_none() {
                part.status = SessionMessagePartStatus::Incomplete;
            }
            let mut data = part.tool_data.clone();
            tool_data::merge_tool_data(&mut data, update, provider)?;
            let activity = provider_definition(provider)
                .local
                .tool_activity_kind(update)
                .filter(|category| {
                    *category != sdable_core::session::SessionActivityKind::ContextCompaction
                        || capabilities.observe(
                            connection_capabilities::ConnectionCapability::ContextCompaction,
                            "session/update Provider adapter validated context compaction observation",
                        )
                });
            let category_changed = activity.is_some_and(|category| {
                part.activity_kind != Some(category)
                    && part.provider_turn_id.is_some()
                    && part.provider_item_id.is_some()
            });
            if let Some(category) = activity {
                part.activity_kind = Some(category);
            }
            part.tool_data = data;
            if let Some(status) = update.get("status").and_then(Value::as_str) {
                let observed = acp_update_status(Some(status));
                if !(part.status == SessionMessagePartStatus::Failed
                    && observed == SessionMessagePartStatus::Incomplete)
                {
                    part.status = observed;
                }
            }
            let preserve = part.status != SessionMessagePartStatus::Complete;
            let argument_limit = if preserve {
                usize::MAX
            } else {
                agents::TOOL_ARGUMENT_BYTES
            };
            let result_limit = if preserve {
                usize::MAX
            } else {
                agents::TOOL_RESULT_BYTES
            };
            if let Some(title) = update.get("title").and_then(Value::as_str) {
                part.tool_name = Some(title.to_string());
            }
            if let Some(input) = update.get("rawInput").filter(|value| !value.is_null()) {
                let (arguments, truncated) = agents::project_tool_value(input, argument_limit);
                part.arguments = Some(arguments);
                part.arguments_truncated = truncated;
            }
            if let Some(output) = update.get("rawOutput").filter(|value| !value.is_null()) {
                let (result, truncated) = agents::project_tool_value(output, result_limit);
                part.result = Some(result);
                part.result_truncated = truncated;
            }
            let binding_changed = binding.is_some_and(|binding| {
                if snapshot.tool_invocation_bindings.contains(&binding) {
                    return false;
                }
                snapshot.tool_invocation_bindings.push(binding);
                true
            });
            agents::enforce_turn_tool_budget(&mut snapshot.parts);
            Ok(AcpSessionUpdateEffect::VisibleChanged
                .with_native_change(category_changed || binding_changed))
        }
        Some("user_message_chunk")
        | Some("available_commands_update")
        | Some("current_mode_update")
        | Some("config_option_update")
        | Some("session_info_update")
        | Some("usage_update") => Ok(AcpSessionUpdateEffect::ControlOnly.with_native_change(false)),
        Some(kind) => Err(sdable_core::error::ErrorInput::message(format!(
            "unsupported ACP session/update variant: {kind}"
        ))),
        None => Err("ACP session/update omitted sessionUpdate discriminator".into()),
    }
}

impl AcpServer {
    pub(super) fn apply_session_update(
        &self,
        snapshot: &mut AgentTurnSnapshot,
        notification: &Value,
    ) -> Result<AcpStreamUpdate, ErrorInput> {
        let mut capabilities = self
            .connection_capabilities
            .lock()
            .map_err(|_| "Connection capability lock poisoned")?;
        apply_acp_session_update_with_capabilities(
            snapshot,
            notification,
            self.provider,
            &mut capabilities,
        )
    }
}

#[cfg(test)]
mod content_block_tests;

#[cfg(test)]
mod diagnostic_retention_tests;

#[cfg(test)]
mod tool_fact_tests;
