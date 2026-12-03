use super::*;
use sdable_core::error::ErrorInput;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PlanWindow {
    entries: Vec<Value>,
    tool_call_ids: Vec<String>,
    closed: bool,
}

fn window(part: &sdable_core::session::SessionMessagePart) -> Option<PlanWindow> {
    if part.kind != SessionMessagePartKind::Plan {
        return None;
    }
    serde_json::from_str(part.arguments.as_deref()?).ok()
}

pub(super) fn update_plan(
    snapshot: &mut AgentTurnSnapshot,
    entries: &Value,
    text: String,
) -> Result<(), ErrorInput> {
    let entries = entries
        .as_array()
        .ok_or("ACP plan update omitted entries")?;
    let complete =
        !entries.is_empty() && entries.iter().all(|entry| entry["status"] == "completed");
    let previous = snapshot
        .parts
        .iter()
        .rposition(|part| window(part).is_some());
    let reuse = previous.filter(|index| {
        let prior = window(&snapshot.parts[*index]).unwrap();
        !prior.closed || complete
    });
    if reuse.is_none() && entries.is_empty() {
        return Ok(());
    }
    let id = reuse
        .map(|index| snapshot.parts[index].id.clone())
        .unwrap_or_else(|| {
            format!(
                "acp-plan:{}",
                snapshot
                    .parts
                    .iter()
                    .filter(|p| p.kind == SessionMessagePartKind::Plan)
                    .count()
            )
        });
    let part = snapshot.part_mut(&id, SessionMessagePartKind::Plan);
    let mut data = window(part).unwrap_or(PlanWindow {
        entries: Vec::new(),
        tool_call_ids: Vec::new(),
        closed: false,
    });
    data.entries = entries.clone();
    data.closed = complete;
    part.arguments = Some(serde_json::to_string(&data).map_err(ErrorInput::from)?);
    part.text = text;
    part.status = if complete {
        SessionMessagePartStatus::Complete
    } else {
        SessionMessagePartStatus::Running
    };
    Ok(())
}

pub(super) fn observe_call(snapshot: &mut AgentTurnSnapshot, id: &str) {
    if snapshot.parts.iter().any(|part| part.id == id) {
        return;
    }
    if let Some(part) = snapshot
        .parts
        .iter_mut()
        .rev()
        .find(|part| window(part).is_some_and(|data| !data.closed))
    {
        let mut data = window(part).unwrap();
        data.tool_call_ids.push(id.to_owned());
        part.arguments = Some(serde_json::to_string(&data).expect("serializable display window"));
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
#[path = "../../../../../../quality/cases/rust/desktop/agent_runtime/acp_updates/plan_windows/live.rs"]
mod live;
