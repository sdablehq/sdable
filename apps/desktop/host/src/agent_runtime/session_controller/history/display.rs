use super::*;

pub(super) struct DisplayBudget {
    pub parts: usize,
    pub bytes: usize,
}

impl Default for DisplayBudget {
    fn default() -> Self {
        Self {
            parts: crate::DISPLAY_PAGE_MAX_PARTS,
            bytes: crate::DISPLAY_PAGE_MAX_BYTES,
        }
    }
}

impl HistoryCache {
    pub(super) fn part_page(
        &self,
        session_id: &str,
        event_id: &str,
        before_index: Option<usize>,
        limit: usize,
    ) -> Result<crate::AgentPartPage, ErrorInput> {
        if !(1..=crate::DISPLAY_PAGE_MAX_PARTS).contains(&limit) {
            return Err("Agent Part page limit is outside the display range".into());
        }
        let session = self.session(session_id)?;
        let state = session.lock()?;
        let event = state
            .messages
            .iter()
            .find(|event| event.event_id == event_id)
            .ok_or("Agent message is not part of the current history snapshot")?;
        let total = event.parts.len();
        let end = before_index.unwrap_or(total).min(total);
        let mut budget = crate::DISPLAY_PAGE_MAX_BYTES;
        let mut ranges = Vec::new();
        let mut selected = Vec::new();
        let revision = *state.message_revisions.get(event_id).unwrap_or(&0);
        let part_revision = |part_id: &str| {
            state
                .part_revisions
                .get(&(event_id.to_owned(), part_id.to_owned()))
                .copied()
                .unwrap_or(revision)
        };
        for index in (0..end).rev() {
            if selected.len() >= limit {
                break;
            }
            let part = cap_part(
                &event.parts[index],
                event_id,
                &mut ranges,
                state.generation,
                part_revision(&event.parts[index].id),
            );
            let size = serde_json::to_vec(&part)
                .map(|json| json.len())
                .unwrap_or(usize::MAX);
            if size > budget && !selected.is_empty() {
                break;
            }
            budget = budget.saturating_sub(size);
            selected.push((index, part));
        }
        selected.reverse();
        let start = selected.first().map_or(end, |(index, _)| *index);
        Ok(crate::AgentPartPage {
            session_id: session_id.to_owned(),
            event_id: event_id.to_owned(),
            history_snapshot_generation: state.generation,
            revision: *state.message_revisions.get(event_id).unwrap_or(&0),
            start,
            total,
            has_more_before: start > 0,
            parts: selected.into_iter().map(|(_, part)| part).collect(),
            content_ranges: ranges,
        })
    }

    pub(super) fn content_range(
        &self,
        session_id: &str,
        event_id: &str,
        part_id: Option<&str>,
        field: crate::AgentContentField,
        index: Option<usize>,
        offset: usize,
        max_bytes: usize,
    ) -> Result<crate::AgentContentRange, ErrorInput> {
        if !(1..=crate::DISPLAY_RANGE_MAX_BYTES).contains(&max_bytes) {
            return Err("Agent content range size is outside the display range".into());
        }
        let session = self.session(session_id)?;
        let state = session.lock()?;
        let event = state
            .messages
            .iter()
            .find(|event| event.event_id == event_id)
            .ok_or("Agent message is not part of the current history snapshot")?;
        let generation = state.generation;
        let message_revision = *state.message_revisions.get(event_id).unwrap_or(&0);
        let revision = part_id
            .and_then(|part_id| {
                state
                    .part_revisions
                    .get(&(event_id.to_owned(), part_id.to_owned()))
                    .copied()
            })
            .unwrap_or(message_revision);
        let part = match part_id {
            Some(id) => Some(
                event
                    .parts
                    .iter()
                    .find(|part| part.id == id)
                    .ok_or("Agent Part is not part of the current history snapshot")?,
            ),
            None => None,
        };
        let (value, upstream_truncated) = match field {
            crate::AgentContentField::Image => {
                let index = index.ok_or("Agent image range requires an image index")?;
                let value = event
                    .images
                    .get(index)
                    .ok_or("Agent image is not part of the current history snapshot")?;
                (value.as_str(), false)
            }
            crate::AgentContentField::Content => (event.content.as_str(), false),
            crate::AgentContentField::ToolData => {
                let data = part
                    .and_then(|part| part.tool_data.as_ref())
                    .ok_or("Agent Part has no structured tool data")?;
                let json = serde_json::to_string(data)
                    .map_err(|_| ErrorInput::from("Agent tool data cannot be projected"))?;
                return slice_owned(
                    session_id, event_id, part_id, field, index, offset, max_bytes, json, false,
                    generation, revision,
                );
            }
            _ => {
                let part = part.ok_or("Agent content range requires a Part identity")?;
                match field {
                    crate::AgentContentField::Text => (part.text.as_str(), false),
                    crate::AgentContentField::Arguments => (
                        part.arguments.as_deref().unwrap_or_default(),
                        part.arguments_truncated,
                    ),
                    crate::AgentContentField::Result => (
                        part.result.as_deref().unwrap_or_default(),
                        part.result_truncated,
                    ),
                    crate::AgentContentField::Image
                    | crate::AgentContentField::Content
                    | crate::AgentContentField::ToolData => unreachable!("handled above"),
                }
            }
        };
        slice_value(
            session_id,
            event_id,
            part_id,
            field,
            index,
            offset,
            max_bytes,
            value,
            upstream_truncated,
            generation,
            revision,
        )
    }
}

fn slice_owned(
    session_id: &str,
    event_id: &str,
    part_id: Option<&str>,
    field: crate::AgentContentField,
    index: Option<usize>,
    offset: usize,
    max_bytes: usize,
    value: String,
    upstream_truncated: bool,
    generation: u64,
    revision: u64,
) -> Result<crate::AgentContentRange, ErrorInput> {
    slice_value(
        session_id,
        event_id,
        part_id,
        field,
        index,
        offset,
        max_bytes,
        &value,
        upstream_truncated,
        generation,
        revision,
    )
}

#[expect(
    clippy::too_many_arguments,
    reason = "A range identity is repeated on both the request and response; one constructor keeps them together"
)]
fn slice_value(
    session_id: &str,
    event_id: &str,
    part_id: Option<&str>,
    field: crate::AgentContentField,
    index: Option<usize>,
    offset: usize,
    max_bytes: usize,
    value: &str,
    upstream_truncated: bool,
    generation: u64,
    revision: u64,
) -> Result<crate::AgentContentRange, ErrorInput> {
    let total = value.len();
    if offset > total || !value.is_char_boundary(offset) {
        return Err("Agent content range offset is not a UTF-8 boundary".into());
    }
    let mut end = (offset + max_bytes).min(total);
    while end > offset && !value.is_char_boundary(end) {
        end -= 1;
    }
    Ok(crate::AgentContentRange {
        session_id: session_id.to_owned(),
        event_id: event_id.to_owned(),
        part_id: part_id.map(str::to_owned),
        field,
        index,
        offset,
        next_offset: (end < total).then_some(end),
        total_bytes: total,
        value: value[offset..end].to_owned(),
        upstream_truncated,
        history_snapshot_generation: generation,
        revision,
    })
}

pub(super) fn bound_event(
    event: &sdable_core::session::SessionEvent,
    budget: &mut DisplayBudget,
    ranges: &mut Vec<crate::AgentContentRangeRef>,
    generation: u64,
    revision: u64,
    part_revision: &dyn Fn(&str) -> u64,
) -> (
    sdable_core::session::SessionEvent,
    Option<crate::AgentPartWindow>,
) {
    let total = event.parts.len();
    budget.bytes = budget.bytes.saturating_sub(128);
    let mut selected = Vec::new();
    let mut content = cap_value(
        &event.content,
        &event.event_id,
        None,
        crate::AgentContentField::Content,
        false,
        ranges,
        generation,
        revision,
    );
    let content_cost = serde_json::to_vec(&content).map_or(usize::MAX, |json| json.len()) + 64;
    if content_cost > budget.bytes {
        if !event.content.is_empty() {
            ranges.push(crate::AgentContentRangeRef {
                event_id: event.event_id.clone(),
                part_id: None,
                field: crate::AgentContentField::Content,
                index: None,
                inline_bytes: 0,
                total_bytes: event.content.len(),
                upstream_truncated: false,
                history_snapshot_generation: generation,
                revision,
            });
        }
        content = String::new();
    } else {
        budget.bytes -= content_cost;
        for index in (0..total).rev() {
            if budget.parts == 0 {
                break;
            }
            let part = cap_part(
                &event.parts[index],
                &event.event_id,
                ranges,
                generation,
                part_revision(&event.parts[index].id),
            );
            let size = serde_json::to_vec(&part)
                .map(|json| json.len())
                .unwrap_or(usize::MAX);
            if size > budget.bytes && !selected.is_empty() {
                break;
            }
            budget.bytes = budget.bytes.saturating_sub(size);
            budget.parts -= 1;
            selected.push((index, part));
        }
    }
    selected.reverse();
    let start = selected.first().map_or(total, |(index, _)| *index);
    let images = cap_images(
        &event.images,
        &event.event_id,
        ranges,
        &mut budget.bytes,
        generation,
        revision,
    );
    let window = (start > 0).then(|| crate::AgentPartWindow {
        event_id: event.event_id.clone(),
        start,
        total,
    });
    let bounded = sdable_core::session::SessionEvent {
        provider_duration_ms: event.provider_duration_ms,
        provider_turns: event.provider_turns.clone(),
        images,
        image_offsets: event.image_offsets.clone(),
        source: event.source,
        event_id: event.event_id.clone(),
        sequence: event.sequence,
        kind: event.kind,
        content,
        parts: selected.into_iter().map(|(_, part)| part).collect(),
        provider_turn_id: event.provider_turn_id.clone(),
        interrupted: event.interrupted,
        replaces_event_id: event.replaces_event_id.clone(),
    };
    (bounded, window)
}

#[expect(
    clippy::too_many_arguments,
    reason = "A display range carries its value identity and owner version together"
)]
fn cap_value(
    value: &str,
    event_id: &str,
    part_id: Option<&str>,
    field: crate::AgentContentField,
    upstream_truncated: bool,
    ranges: &mut Vec<crate::AgentContentRangeRef>,
    generation: u64,
    revision: u64,
) -> String {
    let end = utf8_prefix(value, crate::DISPLAY_FIELD_INLINE_BYTES);
    if end < value.len() {
        ranges.push(crate::AgentContentRangeRef {
            event_id: event_id.to_owned(),
            part_id: part_id.map(str::to_owned),
            field,
            index: None,
            inline_bytes: end,
            total_bytes: value.len(),
            upstream_truncated,
            history_snapshot_generation: generation,
            revision,
        });
    }
    value[..end].to_owned()
}

fn tool_data_text_bytes(data: &sdable_core::session::SessionToolData) -> usize {
    let mut text_only = data.clone();
    if let Some(content) = text_only.content.as_mut() {
        for item in content {
            match item {
                sdable_core::session::SessionToolContent::Image { source } => source.clear(),
                sdable_core::session::SessionToolContent::Resource {
                    image: Some(image), ..
                } => image.clear(),
                _ => {}
            }
        }
    }
    serde_json::to_vec(&text_only).map_or(usize::MAX, |json| json.len())
}

pub(super) fn cap_part(
    part: &sdable_core::session::SessionMessagePart,
    event_id: &str,
    ranges: &mut Vec<crate::AgentContentRangeRef>,
    generation: u64,
    revision: u64,
) -> sdable_core::session::SessionMessagePart {
    let tool_data = match part.tool_data.as_ref() {
        Some(data) => match serde_json::to_vec(data) {
            Ok(json)
                if json.len() > crate::DISPLAY_FIELD_INLINE_BYTES
                    && tool_data_text_bytes(data) > crate::DISPLAY_FIELD_INLINE_BYTES =>
            {
                ranges.push(crate::AgentContentRangeRef {
                    event_id: event_id.to_owned(),
                    part_id: Some(part.id.clone()),
                    field: crate::AgentContentField::ToolData,
                    index: None,
                    inline_bytes: 0,
                    total_bytes: json.len(),
                    upstream_truncated: data.content_truncated,
                    history_snapshot_generation: generation,
                    revision,
                });
                let mut identity = data.clone();
                identity.content = data
                    .content
                    .as_ref()
                    .map(|items| {
                        items
                            .iter()
                            .filter(|item| {
                                matches!(
                                    item,
                                    sdable_core::session::SessionToolContent::Image { .. }
                                        | sdable_core::session::SessionToolContent::Audio
                                        | sdable_core::session::SessionToolContent::ResourceLink { .. }
                                        | sdable_core::session::SessionToolContent::Resource { .. }
                                )
                            })
                            .cloned()
                            .collect::<Vec<_>>()
                    })
                    .filter(|items| !items.is_empty());
                identity.locations = None;
                Some(identity)
            }
            _ => Some(data.clone()),
        },
        None => None,
    };
    sdable_core::session::SessionMessagePart {
        provider_turn_id: part.provider_turn_id.clone(),
        provider_item_id: part.provider_item_id.clone(),
        id: part.id.clone(),
        kind: part.kind,
        activity_kind: part.activity_kind,
        message_phase: part.message_phase,
        text: cap_value(
            &part.text,
            event_id,
            Some(&part.id),
            crate::AgentContentField::Text,
            false,
            ranges,
            generation,
            revision,
        ),
        content: part.content.clone(),
        tool_name: part.tool_name.clone(),
        tool_data,
        arguments: part.arguments.as_deref().map(|value| {
            cap_value(
                value,
                event_id,
                Some(&part.id),
                crate::AgentContentField::Arguments,
                part.arguments_truncated,
                ranges,
                generation,
                revision,
            )
        }),
        arguments_truncated: part.arguments_truncated,
        result: part.result.as_deref().map(|value| {
            cap_value(
                value,
                event_id,
                Some(&part.id),
                crate::AgentContentField::Result,
                part.result_truncated,
                ranges,
                generation,
                revision,
            )
        }),
        result_truncated: part.result_truncated,
        action_execution_id: part.action_execution_id.clone(),
        status: part.status,
    }
}

fn cap_images(
    images: &[String],
    event_id: &str,
    ranges: &mut Vec<crate::AgentContentRangeRef>,
    page_budget: &mut usize,
    generation: u64,
    revision: u64,
) -> Vec<String> {
    let mut inline = Vec::new();
    let mut value_budget = crate::DISPLAY_IMAGE_INLINE_BYTES;
    for (index, image) in images.iter().enumerate() {
        let cost = serde_json::to_vec(image).map_or(usize::MAX, |json| json.len());
        if cost <= value_budget && cost <= *page_budget {
            value_budget -= cost;
            *page_budget = page_budget.saturating_sub(cost);
            inline.push(image.clone());
        } else {
            ranges.push(crate::AgentContentRangeRef {
                event_id: event_id.to_owned(),
                part_id: None,
                field: crate::AgentContentField::Image,
                index: Some(index),
                inline_bytes: 0,
                total_bytes: image.len(),
                upstream_truncated: false,
                history_snapshot_generation: generation,
                revision,
            });
        }
    }
    inline
}

fn utf8_prefix(value: &str, limit: usize) -> usize {
    if value.len() <= limit {
        return value.len();
    }
    let mut end = limit;
    while end > 0 && !value.is_char_boundary(end) {
        end -= 1;
    }
    end
}

#[cfg(test)]
mod tests;
