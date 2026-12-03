use super::*;
use sdable_core::session::SessionActivityKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::agent_runtime) enum ReasoningChannel {
    Summary,
    Raw,
}

impl ReasoningChannel {
    fn suffix(self) -> &'static str {
        match self {
            Self::Summary => "summary",
            Self::Raw => "raw",
        }
    }

    pub(super) fn activity_kind(self) -> SessionActivityKind {
        match self {
            Self::Summary => SessionActivityKind::ReasoningSummary,
            Self::Raw => SessionActivityKind::Thinking,
        }
    }
}

fn shared(update: &Value) -> Result<Option<ReasoningChannel>, ErrorInput> {
    let Some(value) = update
        .pointer("/_meta/sdable/reasoning")
        .filter(|v| !v.is_null())
    else {
        return Ok(None);
    };
    let object = value
        .as_object()
        .ok_or("ACP Sdable reasoning must be a versioned object")?;
    let version = object
        .get("version")
        .and_then(Value::as_u64)
        .ok_or("ACP Sdable reasoning version is invalid")?;
    if version != 1 {
        return Ok(None);
    }
    match object.get("kind").and_then(Value::as_str) {
        Some("summary") => Ok(Some(ReasoningChannel::Summary)),
        Some("raw") => Ok(Some(ReasoningChannel::Raw)),
        Some(_) => Ok(None),
        None => Err("ACP Sdable reasoning kind is invalid".into()),
    }
}

fn agree(
    shared: Option<ReasoningChannel>,
    private: Option<ReasoningChannel>,
) -> Result<Option<ReasoningChannel>, ErrorInput> {
    match (shared, private) {
        (Some(left), Some(right)) if left != right => {
            Err("ACP reasoning channel conflicts between Sdable and Provider metadata".into())
        }
        _ => Ok(shared.or(private)),
    }
}

pub(in crate::agent_runtime) fn normalize(
    provider: AcpProviderId,
    update: &Value,
) -> Result<Option<ReasoningChannel>, ErrorInput> {
    agree(
        shared(update)?,
        provider_definition(provider)
            .local
            .reasoning_channel(update)?,
    )
}

pub(in crate::agent_runtime) fn part_id(
    snapshot: &AgentTurnSnapshot,
    provider_id: &str,
    channel: Option<ReasoningChannel>,
) -> Result<String, ErrorInput> {
    let legacy = format!("acp-reasoning:{provider_id}");
    let id = match channel {
        Some(channel) => {
            let channel_id = format!("{legacy}:{}", channel.suffix());
            let explicit = snapshot.parts.iter().any(|part| part.id == channel_id);
            let legacy_matches = snapshot.parts.iter().any(|part| {
                part.id == legacy
                    && part
                        .activity_kind
                        .is_none_or(|kind| kind == channel.activity_kind())
            });
            if !explicit && legacy_matches {
                legacy
            } else {
                channel_id
            }
        }
        None => {
            let candidates = snapshot
                .parts
                .iter()
                .filter(|part| {
                    part.kind == SessionMessagePartKind::Reasoning
                        && (part.id == legacy
                            || part.id == format!("{legacy}:summary")
                            || part.id == format!("{legacy}:raw"))
                })
                .collect::<Vec<_>>();
            match candidates.as_slice() {
                [] => legacy,
                [part] => part.id.clone(),
                _ => {
                    return Err(
                        "ACP omitted reasoning channel is ambiguous for the same messageId".into(),
                    );
                }
            }
        }
    };
    if let Some(part) = snapshot.parts.iter().find(|part| part.id == id) {
        if part.kind != SessionMessagePartKind::Reasoning
            || channel.is_some_and(|channel| {
                part.activity_kind
                    .is_some_and(|kind| kind != channel.activity_kind())
            })
        {
            return Err("ACP reasoning channel conflicts for the same Part".into());
        }
    }
    Ok(id)
}

#[cfg(test)]
mod tests;
