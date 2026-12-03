use super::*;

use serde::{Serialize, de::DeserializeOwned};
use std::collections::BTreeMap;

pub(super) const ROUND_TABLES: &[&str] = &[
    "work_round_submissions",
    "work_rounds",
    "work_round_handoffs",
];

pub(super) const TABLES: &[&str] = &[
    "work_actions",
    "work_round_submissions",
    "work_pending_commits",
    "work_rounds",
    "work_round_handoffs",
    "work_evidence",
    "work_bindings",
    "work_reviews",
    "work_evidence_commands",
    "work_candidates",
    "work_candidate_commands",
    "work_gate_configuration",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Row {
    pub table: &'static str,
    pub key: String,
    pub change: Option<String>,
    pub action: Option<String>,
    pub session: Option<String>,
    pub json: String,
}
pub(crate) type Rows = BTreeMap<(&'static str, String), Row>;

pub(super) fn json<T: Serialize>(value: &T) -> Result<String, ErrorInput> {
    serde_json::to_string(value).map_err(ErrorInput::source)
}
pub(super) fn parse<T: DeserializeOwned>(value: &str) -> Result<T, ErrorInput> {
    serde_json::from_str(value).map_err(ErrorInput::source)
}

pub(super) fn owner(
    project: &ProjectId,
    actual: &ProjectId,
    change: Option<&ChangeId>,
    scope: &RecordSelection,
    action: Option<&ActionExecutionId>,
) -> Result<(), ErrorInput> {
    if project.as_str().is_empty() || actual != project {
        return Err("Work object belongs to a different or empty Project".into());
    }
    match scope {
        RecordSelection::Change(expected) if change != Some(expected) => {
            Err("Work object is outside the loaded Change scope".into())
        }
        RecordSelection::Action(expected) if action != Some(expected) => {
            Err("Work object is outside the loaded Action scope".into())
        }
        #[cfg(any(test, feature = "test-support"))]
        RecordSelection::Actions if action.is_none() => {
            Err("Proof requires Change scope, not Action-only scope".into())
        }
        RecordSelection::Session(_) if action.is_none() => {
            Err("Proof requires Change scope, not Action-only scope".into())
        }
        RecordSelection::GateConfiguration => {
            Err("Work object is outside Gate configuration scope".into())
        }
        _ => Ok(()),
    }
}

pub(super) fn add<T: Serialize>(
    rows: &mut Rows,
    table: &'static str,
    key: &str,
    change: Option<&ChangeId>,
    action: Option<&ActionExecutionId>,
    value: &T,
) -> Result<(), ErrorInput> {
    if key.is_empty() {
        return Err("Work record identity is empty".into());
    }
    let row = Row {
        table,
        key: key.into(),
        change: change.map(|id| id.as_str().into()),
        action: action.map(|id| id.as_str().into()),
        session: None,
        json: json(value)?,
    };
    if rows.insert((table, key.into()), row).is_some() {
        return Err("Duplicate Work record identity".into());
    }
    Ok(())
}

pub(super) fn change(
    table: &str,
    before: Option<&Row>,
    after: Option<&Row>,
) -> Result<Option<WorkChange>, ErrorInput> {
    fn delta<T: DeserializeOwned>(
        before: Option<&Row>,
        after: Option<&Row>,
    ) -> Result<RecordChange<T>, ErrorInput> {
        Ok(RecordChange {
            before: before.map(|row| parse(&row.json)).transpose()?,
            after: after.map(|row| parse(&row.json)).transpose()?,
        })
    }
    Ok(Some(match table {
        "work_actions" => WorkChange::Action(delta(before, after)?),
        "work_round_submissions" => WorkChange::Submission(delta(before, after)?),
        "work_rounds" => WorkChange::Round(delta(before, after)?),
        "work_round_handoffs" => WorkChange::Handoff(delta(before, after)?),
        "work_pending_commits" => WorkChange::PendingCommit(delta(before, after)?),
        "work_evidence" => WorkChange::Evidence(delta(before, after)?),
        "work_bindings" => WorkChange::Binding(delta(before, after)?),
        "work_reviews" => WorkChange::Review(delta(before, after)?),
        "work_candidates" => WorkChange::Candidate(delta(before, after)?),
        "work_gate_configuration" => WorkChange::GateConfiguration(delta(before, after)?),
        "work_evidence_commands" | "work_candidate_commands" => return Ok(None),
        _ => return Err("Unknown Work table".into()),
    }))
}
