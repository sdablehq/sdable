use super::{ActionStep, ActionStepStatus};
use crate::error::{ErrorScope, ScopedError};
use std::collections::{BTreeMap, BTreeSet};

fn invalid(reason: &str, key: &str) -> ScopedError {
    let mut error = ErrorScope::named("errorHandlingFailed").message(reason);
    error.context = serde_json::json!({"reason": reason, "stepKey": key});
    error
}

pub fn validate(steps: &[ActionStep]) -> Result<(), ScopedError> {
    let mut nodes = BTreeMap::new();
    for step in steps {
        if step.key.is_empty() || nodes.insert(step.key.as_str(), step).is_some() {
            return Err(invalid(
                "Duplicate or empty progress step identity",
                &step.key,
            ));
        }
    }
    for step in steps {
        let mut visited = BTreeSet::new();
        let mut current = step;
        while let Some(parent) = &current.parent_key {
            if !visited.insert(current.key.as_str()) {
                return Err(invalid("Progress containment contains a cycle", &step.key));
            }
            current = nodes
                .get(parent.as_str())
                .ok_or_else(|| invalid("Progress parent is not in this execution", &step.key))?;
        }
    }
    super::startup::validate(steps).map_err(|reason| invalid(&reason, ""))
}

pub fn admit_children(
    existing: &[ActionStep],
    parent: &str,
    mut children: Vec<ActionStep>,
) -> Result<Vec<ActionStep>, ScopedError> {
    let owner = existing
        .iter()
        .find(|step| step.key == parent)
        .ok_or_else(|| invalid("Progress parent is not in this execution", parent))?;
    let mut batch_keys = BTreeSet::new();
    for child in &mut children {
        if !batch_keys.insert(child.key.clone()) {
            return Err(invalid(
                "Duplicate progress identity in discovery batch",
                &child.key,
            ));
        }
        if child.parent_key.is_none() {
            child.parent_key = Some(parent.into());
        }
    }
    let mut next = existing.to_vec();
    for child in children {
        if let Some(prior) = existing.iter().find(|step| step.key == child.key) {
            if prior.parent_key != child.parent_key
                || prior.label != child.label
                || prior.timeout_seconds != child.timeout_seconds
                || prior.dependencies().iter().collect::<BTreeSet<_>>()
                    != child.dependencies().iter().collect::<BTreeSet<_>>()
            {
                return Err(invalid(
                    "Progress identity has a conflicting admitted plan",
                    &child.key,
                ));
            }
            continue;
        }
        if !matches!(
            owner.status,
            ActionStepStatus::Pending | ActionStepStatus::Active
        ) {
            return Err(invalid(
                "Cannot admit new work under a terminal parent",
                parent,
            ));
        }
        if child.status != ActionStepStatus::Pending
            || child.started_at_ms.is_some()
            || child.finished_at_ms.is_some()
            || child.diagnostic.is_some()
        {
            return Err(invalid("Discovered progress must be unstarted", &child.key));
        }
        next.push(child);
    }
    validate(&next)?;
    for key in batch_keys {
        let mut node = next
            .iter()
            .find(|step| step.key == key)
            .ok_or_else(|| invalid("Admitted progress disappeared", &key))?;
        loop {
            match node.parent_key.as_deref() {
                Some(owner) if owner == parent => break,
                Some(owner) => {
                    node = next
                        .iter()
                        .find(|step| step.key == owner)
                        .ok_or_else(|| invalid("Progress parent is not in this execution", &key))?
                }
                None => {
                    return Err(invalid(
                        "Discovered progress belongs to a different parent",
                        &key,
                    ));
                }
            }
        }
    }
    Ok(next)
}

pub fn observe_fact(
    steps: &mut [ActionStep],
    key: &str,
    status: ActionStepStatus,
    now: u64,
    detail: Option<String>,
    diagnostic: Option<serde_json::Value>,
    started_at_ms: Option<u64>,
    finished_at_ms: Option<u64>,
) -> Result<bool, ScopedError> {
    let index = steps
        .iter()
        .position(|step| step.key == key)
        .ok_or_else(|| invalid("Progress step is not admitted", key))?;
    let before = steps[index].clone();
    if matches!(
        before.status,
        ActionStepStatus::Completed | ActionStepStatus::Skipped | ActionStepStatus::Failed
    ) {
        if before.status != status {
            return Err(invalid("Progress step is already terminal", key));
        }
        return Ok(false);
    }
    if started_at_ms.is_some()
        && before.started_at_ms.is_some()
        && started_at_ms != before.started_at_ms
    {
        return Err(invalid(
            "Progress start fact conflicts with the admitted observation",
            key,
        ));
    }
    let start = started_at_ms.or(before.started_at_ms);
    if finished_at_ms
        .zip(start)
        .is_some_and(|(end, start)| end < start)
        || (finished_at_ms.is_some()
            && matches!(status, ActionStepStatus::Pending | ActionStepStatus::Active))
        || (started_at_ms.is_some() && status == ActionStepStatus::Pending)
    {
        return Err(invalid(
            "Progress time facts do not match the observed stage",
            key,
        ));
    }
    let mut observed = steps.to_vec();
    if before.status == ActionStepStatus::Pending && status == ActionStepStatus::Completed {
        let (Some(start), Some(_)) = (started_at_ms, finished_at_ms) else {
            return Err(invalid(
                "Completed progress requires its actual start and finish facts",
                key,
            ));
        };
        super::startup::transition(&mut observed, key, ActionStepStatus::Active, start, None)
            .map_err(|reason| invalid(&reason, key))?;
    }
    super::startup::transition(
        &mut observed,
        key,
        status,
        finished_at_ms.or(started_at_ms).unwrap_or(now),
        detail.clone(),
    )
    .map_err(|reason| invalid(&reason, key))?;
    let next = &mut observed[index];
    next.detail = detail;
    next.diagnostic = diagnostic.or(before.diagnostic.clone());
    if let Some(start) = started_at_ms {
        next.started_at_ms = Some(start);
    }
    if started_at_ms.is_some() || finished_at_ms.is_some() {
        next.finished_at_ms = finished_at_ms;
    }
    if *next == before {
        return Ok(false);
    }
    steps[index] = next.clone();
    Ok(true)
}

#[cfg(test)]
mod tests;
