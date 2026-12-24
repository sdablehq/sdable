use super::{AgentInputClaim, ReplayedMessage};
use sdable_core::error::ErrorInput;
use sdable_core::session::{
    AgentTurnStatus, InteractionKind, SessionAnchorKind, SessionEvent, SessionEventKind, SessionId,
    SessionMessageSource, SessionStore, TurnId, predefined_message_parts,
};
use std::collections::{BTreeMap, BTreeSet};

#[cfg(test)]
mod peer_tests;

fn expand_user_text(
    session_id: &SessionId,
    store: &SessionStore,
    replay: &ReplayedMessage,
) -> (String, Vec<String>, Vec<usize>) {
    let local = super::providers::provider_definition(replay.provider).local;
    let (text, images, image_offsets) = local.expand_replayed_user_text(
        replay.event.content.clone(),
        replay.event.images.clone(),
        &replay.event.image_offsets,
    );
    if let Some(frame) = local.replayed_user_frame(
        &replay.user_content,
        text.clone(),
        images.clone(),
        &image_offsets,
    ) && frame_claim_matches(session_id, store, &frame.claim)
    {
        return (frame.content, frame.images, frame.image_offsets);
    }
    (text, images, image_offsets)
}

fn frame_claim_matches(
    session_id: &SessionId,
    store: &SessionStore,
    claim: &super::sdable_frame::FrameClaim,
) -> bool {
    let turn_id = TurnId::from(claim.turn_id.clone());
    claim.session_id == session_id.as_str()
        && store
            .turn(&turn_id)
            .is_some_and(|turn| &turn.session_id == session_id)
        && store
            .anchor(session_id, &claim.user_event_id)
            .is_some_and(|anchor| {
                anchor.turn_id.as_ref() == Some(&turn_id)
                    && matches!(
                        anchor.kind,
                        SessionAnchorKind::UserMessage | SessionAnchorKind::HumanCommand
                    )
            })
}

pub(crate) struct ProjectedHistory {
    pub messages: Vec<SessionEvent>,
    pub steering_boundaries: BTreeMap<String, crate::AgentSteeringBoundary>,
    pub unverified_input_position_ids: BTreeSet<String>,
    pub matched_input_turn_ids: BTreeSet<String>,
    pub tool_observations: Vec<ReplayedMessage>,
    pub verified_event_ids: BTreeSet<String>,
}

#[derive(Clone)]
struct VerifiedInput {
    turn_id: TurnId,
    event_id: String,
    provider_duration_ms: Option<u64>,
}

#[derive(PartialEq, Eq)]
enum ExplicitIdentity {
    Turn(TurnId),
    Unresolved,
}

fn verified_input_matches(
    session_id: &SessionId,
    store: &SessionStore,
    messages: &[ReplayedMessage],
) -> (
    BTreeSet<String>,
    BTreeSet<String>,
    BTreeMap<usize, VerifiedInput>,
) {
    let mut message_events = BTreeMap::<&str, BTreeSet<&str>>::new();
    let mut event_messages = BTreeMap::<&str, BTreeSet<&str>>::new();
    let mut event_turns = BTreeMap::<&str, &str>::new();
    let mut candidates = Vec::<(usize, &str, &str)>::new();
    for (index, replay) in messages.iter().enumerate() {
        if replay.event.kind != SessionEventKind::UserMessage
            || replay.input_claim.is_some()
            || !super::provider_definition(replay.provider)
                .local
                .verified_replayed_input_identity()
        {
            continue;
        }
        let Some(input) = replay
            .input_match
            .as_ref()
            .filter(|input| input.version == 1)
        else {
            continue;
        };
        let Some(message_id) = replay.message_id.as_deref().filter(|id| !id.is_empty()) else {
            continue;
        };
        if input.session_id != session_id.as_str() {
            continue;
        }
        let Some(anchor) = store.anchor(session_id, &input.event_id) else {
            continue;
        };
        if !anchor.active
            || anchor.kind != SessionAnchorKind::UserMessage
            || anchor.source != Some(SessionMessageSource::Composer)
        {
            continue;
        }
        if anchor.turn_id.as_ref().map(TurnId::as_str) != Some(input.turn_id.as_str()) {
            continue;
        }
        let turn_id = TurnId::from(input.turn_id.clone());
        if !store.turn(&turn_id).is_some_and(|turn| {
            &turn.session_id == session_id && turn.status == AgentTurnStatus::Completed
        }) {
            continue;
        }
        message_events
            .entry(message_id)
            .or_default()
            .insert(&input.event_id);
        event_messages
            .entry(&input.event_id)
            .or_default()
            .insert(message_id);
        event_turns.insert(&input.event_id, &input.turn_id);
        candidates.push((index, message_id, &input.event_id));
    }
    let mut matched_event_ids = BTreeSet::new();
    let mut matched_turn_ids = BTreeSet::new();
    let mut verified_by_message = BTreeMap::new();
    for (event_id, message_ids) in &event_messages {
        let mut unique_ids = message_ids.iter();
        let (Some(message_id), None) = (unique_ids.next(), unique_ids.next()) else {
            continue;
        };
        if message_events
            .get(message_id)
            .is_none_or(|events| events.len() != 1)
        {
            continue;
        }
        let Some(turn_id) = event_turns.get(event_id) else {
            continue;
        };
        let turn_id = TurnId::from((*turn_id).to_owned());
        let Some(turn) = store
            .turn(&turn_id)
            .filter(|turn| turn.status == AgentTurnStatus::Completed)
        else {
            continue;
        };
        matched_event_ids.insert((*event_id).to_owned());
        matched_turn_ids.insert(turn_id.as_str().to_owned());
        for (index, candidate_message, candidate_event) in &candidates {
            if candidate_event == event_id && message_ids.contains(candidate_message) {
                verified_by_message.insert(
                    *index,
                    VerifiedInput {
                        turn_id: turn_id.clone(),
                        event_id: turn.event_id.clone(),
                        provider_duration_ms: turn.provider_duration_ms,
                    },
                );
            }
        }
    }
    (matched_event_ids, matched_turn_ids, verified_by_message)
}

fn explicit_identity(
    session_id: &SessionId,
    store: &SessionStore,
    replay: &ReplayedMessage,
) -> Option<ExplicitIdentity> {
    if let Some(claim) = &replay.input_claim {
        let turn_id = TurnId::from(claim.turn_id.clone());
        return Some(
            if claim.session_id == session_id.as_str() && store.turn(&turn_id).is_some() {
                ExplicitIdentity::Turn(turn_id)
            } else {
                ExplicitIdentity::Unresolved
            },
        );
    }
    if !replay.tool_invocation_bindings.is_empty() {
        return Some(
            super::tool_invocation::history_owner(store, session_id, replay)
                .ok()
                .flatten()
                .map_or(ExplicitIdentity::Unresolved, |turn| {
                    ExplicitIdentity::Turn(turn.id)
                }),
        );
    }
    let (Some(provider_session), Some(provider_turn)) =
        (&replay.provider_session_id, &replay.event.provider_turn_id)
    else {
        return None;
    };
    Some(
        store
            .turn_for_provider_turn(session_id, provider_session, provider_turn)
            .map_or(ExplicitIdentity::Unresolved, |turn| {
                ExplicitIdentity::Turn(turn.id)
            }),
    )
}

fn attributed_assistant_outputs(
    session_id: &SessionId,
    store: &SessionStore,
    messages: &[ReplayedMessage],
    verified_by_message: &BTreeMap<usize, VerifiedInput>,
) -> BTreeMap<usize, VerifiedInput> {
    let mut attributed = BTreeMap::new();
    if verified_by_message.is_empty() {
        return attributed;
    }
    let inputs = messages
        .iter()
        .enumerate()
        .filter(|(_, message)| message.event.kind == SessionEventKind::UserMessage)
        .map(|(index, _)| index)
        .collect::<Vec<_>>();
    for (position, &input) in inputs.iter().enumerate() {
        let Some(owner) = verified_by_message.get(&input) else {
            continue;
        };
        let end = inputs.get(position + 1).copied().unwrap_or(messages.len());
        let expected = ExplicitIdentity::Turn(owner.turn_id.clone());
        if (input + 1..end).any(|index| {
            explicit_identity(session_id, store, &messages[index])
                .is_some_and(|identity| identity != expected)
        }) {
            continue;
        }
        for index in input + 1..end {
            let message = &messages[index];
            if message.event.kind != SessionEventKind::AssistantMessage
                || explicit_identity(session_id, store, message).is_some()
            {
                continue;
            }
            attributed.insert(index, owner.clone());
        }
    }
    let mut by_native_message = BTreeMap::<&str, Vec<usize>>::new();
    for (index, message) in messages.iter().enumerate() {
        if message.event.kind == SessionEventKind::AssistantMessage
            && let Some(message_id) = message.message_id.as_deref().filter(|id| !id.is_empty())
        {
            by_native_message.entry(message_id).or_default().push(index);
        }
    }
    for indices in by_native_message.values() {
        if !indices.iter().any(|index| attributed.contains_key(index)) {
            continue;
        }
        let owners = indices
            .iter()
            .filter_map(|index| attributed.get(index))
            .map(|owner| owner.event_id.as_str())
            .collect::<BTreeSet<_>>();
        if owners.len() > 1 || indices.iter().any(|index| !attributed.contains_key(index)) {
            for index in indices {
                attributed.remove(index);
            }
        }
    }
    attributed
}

pub(super) fn project_replayed_inputs<M: Into<ReplayedMessage>>(
    session_id: &SessionId,
    messages: Vec<M>,
    store: &SessionStore,
) -> Result<ProjectedHistory, ErrorInput> {
    project_inputs(
        session_id,
        messages.into_iter().map(Into::into).collect(),
        store,
    )
}

fn project_inputs(
    session_id: &SessionId,
    messages: Vec<ReplayedMessage>,
    store: &SessionStore,
) -> Result<ProjectedHistory, ErrorInput> {
    let tool_observations = messages
        .iter()
        .filter(|message| !message.tool_invocation_bindings.is_empty())
        .cloned()
        .collect();
    let (verified_input_event_ids, matched_input_turn_ids, verified_inputs) =
        verified_input_matches(session_id, store, &messages);
    let anchored_outputs =
        attributed_assistant_outputs(session_id, store, &messages, &verified_inputs);
    let mut projected: Vec<SessionEvent> = Vec::with_capacity(messages.len());
    let mut consumed_turns = BTreeSet::new();
    let mut verified_event_ids = BTreeSet::new();
    let mut steering_boundaries = BTreeMap::new();
    let mut unverified_input_position_ids = BTreeSet::new();
    let mut assistant_by_native_turn = BTreeMap::new();
    let mut output_indices = BTreeMap::<String, usize>::new();
    for (index, replay) in messages.into_iter().enumerate() {
        let native_scope = replay
            .provider_session_id
            .clone()
            .zip(replay.event.provider_turn_id.clone());
        if replay.event.kind != SessionEventKind::UserMessage {
            let invocation_owner =
                super::tool_invocation::history_owner(store, session_id, &replay)?;
            let input_owner = replay
                .input_claim
                .as_ref()
                .map(|claim| {
                    let binding = claim.binding();
                    if binding.session_id != session_id.as_str() {
                        return Err(ErrorInput::message(
                            "Replay input association belongs to another Session",
                        ));
                    }
                    let owner_id = TurnId::from(binding.turn_id.clone());
                    let owner = store
                        .turn(&owner_id)
                        .filter(|turn| &turn.session_id == session_id)
                        .ok_or_else(|| {
                            ErrorInput::message(
                                "Replay input association has no accepted Core Turn",
                            )
                        })?;
                    let anchor = store
                        .anchor(session_id, &binding.user_event_id)
                        .filter(|anchor| anchor.turn_id.as_ref() == Some(&owner_id))
                        .ok_or_else(|| {
                            ErrorInput::message(
                                "Replay input association has no matching Core anchor",
                            )
                        })?;
                    if !matches!(
                        anchor.kind,
                        SessionAnchorKind::UserMessage | SessionAnchorKind::HumanCommand
                    ) {
                        return Err(ErrorInput::message(
                            "Replay input association is not an input anchor",
                        ));
                    }
                    Ok(owner)
                })
                .transpose()?;
            let mut event = replay.event;
            let has_native_identity = native_scope.is_some();
            let has_input_owner = input_owner.is_some();
            let has_invocation_owner = invocation_owner.is_some();
            if let Some((provider_session, native_turn)) = &native_scope {
                if let Some(owner) =
                    store.turn_for_provider_turn(session_id, provider_session, native_turn)
                {
                    if invocation_owner
                        .as_ref()
                        .is_some_and(|invocation| invocation.id != owner.id)
                    {
                        return Err(
                            "MCP attribution conflicts with the replayed message Core Turn".into(),
                        );
                    }
                    event.event_id = owner.event_id.clone();
                    if let Some(anchor) = store.anchor(session_id, &owner.event_id) {
                        event.interrupted = anchor.interrupted;
                        event.replaces_event_id = anchor.replaces_event_id;
                    }
                    if let Some(known) = owner
                        .provider_turns
                        .into_iter()
                        .find(|turn| &turn.provider_turn_id == native_turn)
                    {
                        let observed = std::mem::replace(&mut event.provider_turns, vec![known]);
                        for turn in observed {
                            super::native_facts::merge_turn(&mut event.provider_turns, turn);
                        }
                    }
                    verified_event_ids.insert(event.event_id.clone());
                } else {
                    event.event_id = format!(
                        "provider-native:{}",
                        serde_json::json!([provider_session, native_turn, "assistant"])
                    );
                }
            }
            if let Some(owner) = input_owner {
                if invocation_owner
                    .as_ref()
                    .is_some_and(|other| other.id != owner.id)
                    || native_scope
                        .as_ref()
                        .and_then(|(session, turn)| {
                            store.turn_for_provider_turn(session_id, session, turn)
                        })
                        .is_some_and(|other| other.id != owner.id)
                {
                    return Err("Replay input association conflicts with native ownership".into());
                }
                event.event_id = owner.event_id.clone();
                event.provider_duration_ms = owner.provider_duration_ms;
                if let Some(anchor) = store.anchor(session_id, &owner.event_id) {
                    event.interrupted = anchor.interrupted;
                    event.replaces_event_id = anchor.replaces_event_id;
                }
                verified_event_ids.insert(event.event_id.clone());
            }
            if let Some(owner) = invocation_owner {
                if event.kind != SessionEventKind::AssistantMessage {
                    return Err("MCP attribution belongs to a non-assistant message".into());
                }
                event.event_id = owner.event_id;
                event.provider_duration_ms = owner.provider_duration_ms;
                verified_event_ids.insert(event.event_id.clone());
            }
            if !has_native_identity
                && !has_input_owner
                && !has_invocation_owner
                && let Some(owner) = anchored_outputs.get(&index)
            {
                event.event_id = owner.event_id.clone();
                event.provider_duration_ms = owner.provider_duration_ms;
                verified_event_ids.insert(event.event_id.clone());
            }
            event.sequence = projected.len() as u64;
            let index = *output_indices
                .entry(event.event_id.clone())
                .or_insert(projected.len());
            if event.kind == SessionEventKind::AssistantMessage
                && let Some(scope) = native_scope
            {
                assistant_by_native_turn.insert(scope, index);
            }
            if let Some(prior) = projected.get_mut(index) {
                let overlapping_parts = event
                    .parts
                    .iter()
                    .any(|part| prior.parts.iter().any(|old| old.id == part.id));
                for mut incoming in event.parts {
                    if let Some(old) = prior.parts.iter_mut().find(|old| old.id == incoming.id) {
                        if old.kind != incoming.kind {
                            return Err("Replayed Part identity changed kind".into());
                        }
                        if matches!(
                            old.kind,
                            sdable_core::session::SessionMessagePartKind::Text
                                | sdable_core::session::SessionMessagePartKind::Reasoning
                        ) && old.provider_item_id.is_some()
                            && old.provider_item_id == incoming.provider_item_id
                            && old.provider_turn_id == incoming.provider_turn_id
                        {
                            incoming.text.insert_str(0, &old.text);
                        }
                        *old = super::acp_history_replay::merge_replayed_part(old, incoming);
                    } else {
                        prior.parts.push(incoming);
                    }
                }
                if overlapping_parts {
                    prior.content = prior
                        .parts
                        .iter()
                        .filter(|part| {
                            part.kind == sdable_core::session::SessionMessagePartKind::Text
                        })
                        .map(|part| part.text.as_str())
                        .collect::<String>();
                } else {
                    prior.content.push_str(&event.content);
                }
                for turn in event.provider_turns {
                    super::native_facts::merge_turn(&mut prior.provider_turns, turn);
                }
            } else {
                projected.push(event);
            }
            continue;
        }
        let Some(claim) = replay.input_claim.clone() else {
            let (content, images, image_offsets) = expand_user_text(session_id, store, &replay);
            let mut message = replay.event.clone();
            message.sequence = projected.len() as u64;
            message.content = content;
            message.images = images;
            message.image_offsets = image_offsets;
            let display_matched = replay.input_match.as_ref().is_some_and(|input| {
                input.version == 1 && verified_input_event_ids.contains(&input.event_id)
            });
            if !display_matched {
                if let Some(scope) = &native_scope
                    && let Some(&index) = assistant_by_native_turn.get(scope)
                    && !projected[index].parts.is_empty()
                {
                    let assistant = &projected[index];
                    let boundary = crate::AgentSteeringBoundary::at_output(
                        &message.event_id,
                        &assistant.event_id,
                        &assistant.parts,
                    );
                    steering_boundaries.insert(message.event_id.clone(), boundary);
                } else if native_scope.is_none()
                    && super::provider_definition(replay.provider)
                        .local
                        .marks_unverified_replayed_position()
                {
                    unverified_input_position_ids.insert(message.event_id.clone());
                }
            } else if let Some(owner) = verified_inputs.get(&index)
                && let Some(&output_index) = output_indices.get(&owner.event_id)
                && !projected[output_index].parts.is_empty()
            {
                let assistant = &projected[output_index];
                steering_boundaries.insert(
                    message.event_id.clone(),
                    crate::AgentSteeringBoundary::at_output(
                        &message.event_id,
                        &assistant.event_id,
                        &assistant.parts,
                    ),
                );
            }
            projected.push(message);
            continue;
        };
        let mut event = project_claimed_input(
            session_id,
            store,
            &replay,
            &claim,
            &mut consumed_turns,
            &mut verified_event_ids,
        )?;
        event.sequence = projected.len() as u64;
        event.provider_turn_id = replay.event.provider_turn_id.clone();
        event.provider_turns = replay.event.provider_turns.clone();
        event.source = store
            .anchor(session_id, &event.event_id)
            .and_then(|anchor| anchor.source);
        let continuation = claim.display.source == SessionMessageSource::Sdable
            && claim.display.kind == SessionEventKind::UserMessage
            && claim.display.human_input.is_none()
            && store
                .interaction_continuation_for_turn(session_id, &TurnId::from(claim.turn_id.clone()))
                .is_some_and(|item| {
                    matches!(
                        item.kind,
                        InteractionKind::Questions | InteractionKind::Form | InteractionKind::Url
                    )
                });
        if continuation {
            let mut parts = predefined_message_parts(&event.event_id, &event.content);
            parts[0].id = format!("{}:continuation", event.event_id);
            event.parts = parts;
        }
        let claim_turn = TurnId::from(claim.turn_id.clone());
        let boundary_owner = store
            .turn(&claim_turn)
            .and_then(|turn| output_indices.get(&turn.event_id).copied())
            .or_else(|| {
                native_scope
                    .as_ref()
                    .and_then(|scope| assistant_by_native_turn.get(scope).copied())
            });
        if let Some(index) = boundary_owner.filter(|&index| !projected[index].parts.is_empty()) {
            let assistant = &projected[index];
            steering_boundaries.insert(
                event.event_id.clone(),
                crate::AgentSteeringBoundary::at_output(
                    &event.event_id,
                    &assistant.event_id,
                    &assistant.parts,
                ),
            );
        } else if native_scope.is_none() {
            unverified_input_position_ids.insert(event.event_id.clone());
        }
        projected.push(event);
    }
    for event in &mut projected {
        if event.kind == SessionEventKind::UserMessage
            && let Some(raw) = event.event_id.strip_prefix("user:")
            && let Some(blocks) = store
                .queued_message(session_id, &TurnId::from(raw.to_owned()))
                .and_then(|message| message.structured.as_ref())
        {
            event.content = blocks.plain_text();
            event.parts.clear();
        }
    }
    Ok(ProjectedHistory {
        tool_observations,
        messages: projected,
        steering_boundaries,
        unverified_input_position_ids,
        matched_input_turn_ids,
        verified_event_ids,
    })
}

fn project_claimed_input(
    session_id: &SessionId,
    store: &SessionStore,
    replay: &ReplayedMessage,
    claim: &AgentInputClaim,
    consumed_turns: &mut BTreeSet<TurnId>,
    verified_event_ids: &mut BTreeSet<String>,
) -> Result<SessionEvent, ErrorInput> {
    if claim.session_id != session_id.as_str() {
        return Err("Agent history input claim belongs to another Session".into());
    }
    let turn_id = TurnId::from(claim.turn_id.clone());
    if !consumed_turns.insert(turn_id.clone()) {
        return Err("Agent history repeats an input Turn identity".into());
    }
    let owns_turn = store
        .turn(&turn_id)
        .is_some_and(|turn| &turn.session_id == session_id);
    let injected = !owns_turn
        && store
            .queued_message(session_id, &turn_id)
            .is_some_and(|message| {
                message.state == sdable_core::session::QueueMessageState::Dispatched
            });
    if !owns_turn && !injected {
        return Err("Agent history input is not accepted by this Session".into());
    }
    let anchor = store
        .anchor(session_id, &claim.user_event_id)
        .ok_or("Agent history input has no matching Core user anchor")?;
    if anchor.turn_id.as_ref() != Some(&turn_id) {
        return Err("Agent history input has no matching Core user anchor".into());
    }
    let expected_kind = match claim.display.kind {
        SessionEventKind::UserMessage => SessionAnchorKind::UserMessage,
        SessionEventKind::HumanCommand | SessionEventKind::SystemNotice => {
            SessionAnchorKind::HumanCommand
        }
        _ => return Err("Agent history input has an invalid visible kind".into()),
    };
    if anchor.kind != expected_kind || anchor.source != Some(claim.display.source) {
        return Err("Agent history input conflicts with its Core user anchor".into());
    }
    verified_event_ids.insert(anchor.event_id.clone());
    let (content, images, image_offsets) = expand_user_text(session_id, store, replay);
    let mut event = claim
        .display
        .to_session_event(anchor.event_id, 0, &content, &images);
    event.image_offsets = image_offsets;
    Ok(event)
}

#[cfg(test)]
mod tests;
