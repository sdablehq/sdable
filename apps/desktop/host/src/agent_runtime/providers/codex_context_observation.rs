use super::ProviderTurnObservation;
use crate::agents::{AgentTurnSnapshot, ContextPreparation};
use sdable_core::session::SessionActivityKind;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeSet;

pub(super) const CAPABILITY: &str = "sdable.dev/codex-context-observation";

#[cfg(test)]
pub(super) fn begin(
    capabilities: &Value,
    session_id: &str,
    request_id: &str,
) -> Option<Box<dyn ProviderTurnObservation>> {
    supported(capabilities).then(|| observation(session_id, request_id))
}

pub(super) fn supported(capabilities: &Value) -> bool {
    capabilities
        .get("_meta")
        .and_then(|meta| meta.get(CAPABILITY))
        .and_then(|meta| meta.get("version"))
        .and_then(Value::as_u64)
        == Some(1)
}

pub(super) fn observation(session_id: &str, request_id: &str) -> Box<dyn ProviderTurnObservation> {
    Box::new(CodexContextObservation {
        session_id: session_id.to_owned(),
        request_id: request_id.to_owned(),
        turn_id: None,
        seen_items: BTreeSet::new(),
        seen_turns: BTreeSet::new(),
    })
}

struct CodexContextObservation {
    session_id: String,
    request_id: String,
    turn_id: Option<String>,
    seen_items: BTreeSet<String>,
    seen_turns: BTreeSet<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Observation {
    version: u64,
    request_id: String,
    thread_id: String,
    turn_id: String,
    #[serde(flatten)]
    event: NativeObservation,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum NativeObservation {
    TurnStarted,
    TurnCompleted,
    ResponseItem {
        #[serde(rename = "itemId")]
        item_id: String,
        kinds: Vec<String>,
    },
}

impl ProviderTurnObservation for CodexContextObservation {
    fn prompt_meta(&self) -> Value {
        json!({ (CAPABILITY): { "version": 1, "requestId": self.request_id } })
    }

    fn apply(
        &mut self,
        snapshot: &mut AgentTurnSnapshot,
        notification: &Value,
    ) -> Result<bool, sdable_core::error::ErrorInput> {
        Ok(self.apply_context(snapshot, notification))
    }
}
impl CodexContextObservation {
    fn apply_context(&mut self, snapshot: &mut AgentTurnSnapshot, notification: &Value) -> bool {
        if notification.get("method").and_then(Value::as_str) != Some("session/update")
            || notification
                .pointer("/params/sessionId")
                .and_then(Value::as_str)
                != Some(&self.session_id)
        {
            return false;
        }
        let Some(update) = notification.pointer("/params/update") else {
            return false;
        };
        if matches!(
            update.get("sessionUpdate").and_then(Value::as_str),
            Some("tool_call" | "tool_call_update")
        ) {
            if update
                .get("toolCallId")
                .and_then(Value::as_str)
                .is_some_and(|id| {
                    snapshot.parts.iter().any(|part| {
                        part.id == id
                            && part.activity_kind == Some(SessionActivityKind::ContextCompaction)
                    })
                })
            {
                return snapshot.context_preparation.take().is_some();
            }
            return false;
        }
        if update.get("sessionUpdate").and_then(Value::as_str) != Some("session_info_update") {
            return false;
        }
        let Some(metadata) = update.get("_meta").and_then(|meta| meta.get(CAPABILITY)) else {
            return false;
        };
        let Ok(observation) = serde_json::from_value::<Observation>(metadata.clone()) else {
            return false;
        };
        if observation.version != 1
            || observation.request_id != self.request_id
            || observation.thread_id != self.session_id
            || observation.turn_id.is_empty()
        {
            return false;
        }
        match observation.event {
            NativeObservation::TurnStarted => {
                if !self.seen_turns.insert(observation.turn_id.clone()) {
                    return false;
                }
                self.turn_id = Some(observation.turn_id);
                self.seen_items.clear();
                snapshot.context_preparation.take().is_some()
            }
            NativeObservation::TurnCompleted => {
                if self.turn_id.as_deref() != Some(&observation.turn_id) {
                    return false;
                }
                self.turn_id = None;
                snapshot.context_preparation.take().is_some()
            }
            NativeObservation::ResponseItem { item_id, kinds } => {
                if self.turn_id.as_deref() != Some(&observation.turn_id)
                    || item_id.is_empty()
                    || !self.seen_items.insert(item_id)
                    || !kinds
                        .iter()
                        .any(|kind| kind == "compaction.auto_fallback_prompt")
                {
                    return false;
                }
                let next = Some(ContextPreparation::ContextCompaction);
                let changed = snapshot.context_preparation != next;
                snapshot.context_preparation = next;
                changed
            }
        }
    }
}

#[cfg(test)]
mod tests;
