use super::*;

pub(super) fn apply(
    snapshot: &mut AgentTurnSnapshot,
    notification: &Value,
    provider: AcpProviderId,
) -> Result<AcpSessionUpdateEffect, ErrorInput> {
    let update = &notification["params"]["update"];
    let id = update
        .get("messageId")
        .and_then(Value::as_str)
        .filter(|id| !id.is_empty())
        .ok_or("Item completion omitted message identity")?;
    if update
        .pointer("/_meta/sdable.com~1item-status")
        .and_then(Value::as_str)
        != Some("completed")
    {
        return Err("Unknown native item completion".into());
    }
    let message_scope = match update.pointer("/_meta/sdable/itemCompletion") {
        None => false,
        Some(value) if value.get("version").and_then(Value::as_u64) != Some(1) => false,
        Some(value) => {
            if value.get("scope").and_then(Value::as_str) != Some("message") {
                return Err("Invalid supported item completion scope".into());
            }
            true
        }
    };
    if message_scope {
        let Some(ids) = snapshot.acp_message_parts.get(id) else {
            return Ok(AcpSessionUpdateEffect::ControlOnly);
        };
        let mut changed = false;
        for part in &mut snapshot.parts {
            if ids.contains(&part.id)
                && matches!(
                    part.kind,
                    SessionMessagePartKind::Text | SessionMessagePartKind::Reasoning
                )
            {
                changed |= part.status != SessionMessagePartStatus::Complete;
                part.status = SessionMessagePartStatus::Complete;
            }
        }
        return Ok(if changed {
            AcpSessionUpdateEffect::VisibleChanged
        } else {
            AcpSessionUpdateEffect::ControlOnly
        });
    }
    let Some(facts) = super::super::native_facts::NativeFacts::from_update(update, provider)?
    else {
        return Ok(AcpSessionUpdateEffect::ControlOnly);
    };
    if notification
        .pointer("/params/sessionId")
        .and_then(Value::as_str)
        != Some(facts.session_id.as_str())
    {
        return Err(facts.failure("Native completion belongs to another Provider Session"));
    }
    if facts.item_id.as_deref() != Some(id) {
        return Err(facts.failure("Native completion does not identify the same item"));
    }
    let mut changed = false;
    for part in &mut snapshot.parts {
        if matches!(
            part.kind,
            SessionMessagePartKind::Text | SessionMessagePartKind::Reasoning
        ) && part.provider_turn_id.as_deref() == Some(facts.turn.id.as_str())
            && part.provider_item_id.as_deref() == Some(id)
        {
            changed |= part.status != SessionMessagePartStatus::Complete;
            part.status = SessionMessagePartStatus::Complete;
        }
    }
    Ok(if changed {
        AcpSessionUpdateEffect::VisibleChanged
    } else {
        AcpSessionUpdateEffect::ControlOnly
    })
}

#[cfg(test)]
mod tests;
