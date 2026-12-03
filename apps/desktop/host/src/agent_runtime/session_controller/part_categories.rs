use super::*;
use sdable_core::session::{SessionMessagePart, SessionPartCategory};

pub(super) fn observed(provider: &str, parts: &[SessionMessagePart]) -> Vec<SessionPartCategory> {
    parts
        .iter()
        .enumerate()
        .filter_map(|(ordinal, part)| {
            Some(SessionPartCategory {
                provider_session_id: provider.to_owned(),
                provider_turn_id: part.provider_turn_id.clone()?,
                provider_item_id: part.provider_item_id.clone()?,
                part_id: part.id.clone(),
                part_kind: part.kind,
                activity_kind: part.activity_kind?,
                ordinal: Some(ordinal as u64),
            })
        })
        .collect()
}

pub(super) fn project(
    store: &SessionStore,
    session: &SessionId,
    mut messages: Vec<crate::agent_runtime::ReplayedMessage>,
) -> Result<crate::agent_runtime::input_replay::ProjectedHistory, ErrorInput> {
    let categories = store.part_categories_for_session(session);
    let mut by_native = BTreeMap::<_, Vec<_>>::new();
    for fact in &categories {
        by_native
            .entry((
                fact.provider_session_id.as_str(),
                fact.provider_turn_id.as_str(),
                fact.provider_item_id.as_str(),
            ))
            .or_default()
            .push(fact);
    }
    for replay in &mut messages {
        let Some(provider) = replay.provider_session_id.as_deref() else {
            continue;
        };
        let mut restored_ids = BTreeSet::new();
        let mut observed_order = BTreeMap::<_, Vec<_>>::new();
        for (slot, part) in replay.event.parts.iter_mut().enumerate() {
            let (Some(turn), Some(item)) = (&part.provider_turn_id, &part.provider_item_id) else {
                continue;
            };
            let Some(candidates) = by_native.get(&(provider, turn.as_str(), item.as_str())) else {
                continue;
            };
            let matches = candidates
                .iter()
                .filter(|fact| {
                    fact.part_kind == part.kind
                        && part
                            .activity_kind
                            .is_none_or(|kind| kind == fact.activity_kind)
                })
                .collect::<Vec<_>>();
            let fact = match matches.as_slice() {
                [] => continue,
                [fact] => fact,
                _ => {
                    return Err(identity_failure(
                        provider,
                        turn,
                        item,
                        "Replayed native Part has ambiguous retained categories",
                    ));
                }
            };
            if !restored_ids.insert(fact.part_id.clone()) {
                return Err(identity_failure(
                    provider,
                    turn,
                    item,
                    "Replayed Parts share one retained native identity",
                ));
            }
            part.id = fact.part_id.clone();
            part.activity_kind = Some(fact.activity_kind);
            if part.kind == sdable_core::session::SessionMessagePartKind::Reasoning {
                observed_order
                    .entry((turn.clone(), item.clone()))
                    .or_default()
                    .push((slot, fact.ordinal));
            }
        }
        for slots in observed_order.values() {
            if slots.len() < 2 || slots.iter().any(|(_, ordinal)| ordinal.is_none()) {
                continue;
            }
            let mut ordered = slots
                .iter()
                .map(|(slot, ordinal)| (ordinal, replay.event.parts[*slot].clone()))
                .collect::<Vec<_>>();
            ordered.sort_by_key(|(ordinal, _)| *ordinal);
            for ((slot, _), (_, part)) in slots.iter().zip(ordered) {
                replay.event.parts[*slot] = part;
            }
        }
    }
    crate::agent_runtime::input_replay::project_replayed_inputs(session, messages, store)
}

fn identity_failure(provider: &str, turn: &str, item: &str, detail: &str) -> ErrorInput {
    let mut error = sdable_core::error::ErrorScope::named("agentTransportFailed").message(detail);
    error.context["nativeFacts"] = json!({"phase":"categoryRestore",
        "providerSessionId":provider,"providerTurnId":turn,"itemId":item});
    error.into()
}
