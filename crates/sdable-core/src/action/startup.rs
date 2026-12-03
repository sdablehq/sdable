use super::{ActionExecution, ActionKey, ActionStatus, ActionStep, ActionStepStatus};
use crate::runtime::ProjectServiceDefinition;
use crate::{ProjectId, authority::ChangeId};
use std::collections::BTreeSet;

pub const DRAFT_OPENSPEC_CHECK: &str = "draftOpenSpec";

pub const WORKSPACE_PREPARATION_TIMEOUT_SECONDS: u64 = 15 * 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanActivity {
    None,
    Active,
    Interrupted,
    Decision,
}

pub fn plan_activity(
    actions: &[ActionExecution],
    project: &ProjectId,
    change: &ChangeId,
) -> PlanActivity {
    match unfinished_plan(actions, project, change) {
        Ok(None) => PlanActivity::None,
        Ok(Some(action)) if action.status == ActionStatus::Active => PlanActivity::Active,
        Ok(Some(_)) => PlanActivity::Interrupted,
        Err(_) => PlanActivity::Decision,
    }
}

pub fn unfinished_plan<'a>(
    actions: &'a [ActionExecution],
    project: &ProjectId,
    change: &ChangeId,
) -> Result<Option<&'a ActionExecution>, &'static str> {
    let mut matching = actions.iter().filter(|action| {
        &action.project_id == project
            && action.change_id.as_ref() == Some(change)
            && matches!(
                action.kind,
                ActionKey::ApproveAndRun | ActionKey::ResumeChange
            )
            && action.status != ActionStatus::Completed
            && !is_safely_settled_startup(action)
            && !is_workspace_recovery_plan(action)
            && action.steps.iter().any(|step| step.key == "preflight")
            && action.steps.iter().any(|step| {
                matches!(
                    step.key.as_str(),
                    "workspacePreparation" | "runtimeRecovery" | "agentStartup"
                )
            })
    });
    let first = matching.next();
    if matching.next().is_some() {
        return Err("Multiple unfinished startup plans require a decision");
    }
    if first.is_some_and(|action| action.source_command_id.is_none()) {
        return Err("Unfinished startup has no original command identity");
    }
    Ok(first)
}

fn is_workspace_recovery_plan(action: &ActionExecution) -> bool {
    action.steps.iter().any(|step| {
        matches!(
            step.key.as_str(),
            "workspaceUsers" | "workspaceRebuild" | "workspaceCommit"
        )
    })
}

pub fn draft_openspec_blocked_check(action: &ActionExecution) -> Option<crate::checks::CheckItem> {
    if action.kind != ActionKey::ApproveAndRun
        || action.status != ActionStatus::Cancelled
        || action.attempt_id.is_some()
        || action.session_id.is_some()
        || action.error_code.is_some()
        || action.result_reason.as_deref() != Some("definitionNeedsRevision")
    {
        return None;
    }
    let check: crate::checks::CheckItem = serde_json::from_value(
        action
            .result_summary
            .as_ref()?
            .get(DRAFT_OPENSPEC_CHECK)?
            .clone(),
    )
    .ok()?;
    (check.id == DRAFT_OPENSPEC_CHECK
        && matches!(
            check.state,
            crate::checks::CheckState::Settled {
                conclusion: crate::checks::CheckConclusion::Blocked { .. },
            }
        ))
    .then_some(check)
}

pub fn is_safely_settled_draft(action: &ActionExecution) -> bool {
    action.kind == ActionKey::ApproveAndRun && is_safely_settled_unstarted(action)
}

fn is_safely_settled_startup(action: &ActionExecution) -> bool {
    draft_openspec_blocked_check(action).is_some()
        || is_safely_settled_unstarted(action)
        || is_safely_settled_compensated_startup(action)
}

fn is_safely_settled_unstarted(action: &ActionExecution) -> bool {
    if !matches!(
        action.kind,
        ActionKey::ApproveAndRun | ActionKey::ResumeChange
    ) || action.actor != super::ActionActor::Human
        || action.status != ActionStatus::Cancelled
        || action.recoverable
        || action
            .source_command_id
            .as_deref()
            .is_none_or(|value| value.trim().is_empty())
        || action.change_id.is_none()
        || action.attempt_id.is_some()
        || action.session_id.is_some()
        || !action.outputs.is_empty()
        || action.error_code.is_none()
    {
        return false;
    }
    let Some(request) = action
        .result_summary
        .as_ref()
        .and_then(|value| value.get("startupRequest"))
    else {
        return false;
    };
    if action
        .result_summary
        .as_ref()
        .is_some_and(|value| value.get("startupResult").is_some())
    {
        return false;
    }
    if request
        .get("expectedRevision")
        .and_then(|value| value.as_u64())
        .is_none()
        || (action.kind == ActionKey::ApproveAndRun
            && request
                .get("expectedCommit")
                .and_then(|value| value.as_str())
                .is_none_or(|value| value.trim().is_empty()))
    {
        return false;
    }
    let mut plan = action.steps.clone();
    let Some(preflight) = plan.iter().find(|step| step.key == "preflight") else {
        return false;
    };
    if preflight.parent_key.is_some()
        || preflight.status != ActionStepStatus::Failed
        || preflight.started_at_ms.is_none()
        || preflight.finished_at_ms.is_none()
        || preflight.diagnostic.is_none()
    {
        return false;
    }
    for step in &mut plan {
        if step.key == "preflight" {
            continue;
        }
        if step.parent_key.is_some()
            || step.status != ActionStepStatus::Skipped
            || step.started_at_ms.is_some()
            || step.finished_at_ms.is_none()
            || step.diagnostic.is_some()
        {
            return false;
        }
        step.status = ActionStepStatus::Pending;
    }
    validate_execution(&plan).is_ok()
}

pub fn is_safely_settled_compensated_startup(action: &ActionExecution) -> bool {
    if !matches!(
        action.kind,
        ActionKey::ApproveAndRun | ActionKey::ResumeChange
    ) || action.actor != super::ActionActor::Human
        || action.status != ActionStatus::Cancelled
        || action.recoverable
        || action
            .source_command_id
            .as_deref()
            .is_none_or(|value| value.trim().is_empty())
        || action.change_id.is_none()
        || !action.outputs.is_empty()
        || action.error_code.is_none()
    {
        return false;
    }
    let Some(summary) = action.result_summary.as_ref() else {
        return false;
    };
    if summary.get("startupResult").is_some() {
        return false;
    }
    let Some(request) = summary.get("startupRequest") else {
        return false;
    };
    if request
        .get("expectedRevision")
        .and_then(|value| value.as_u64())
        .is_none()
        || (action.kind == ActionKey::ApproveAndRun
            && request
                .get("expectedCommit")
                .and_then(|value| value.as_str())
                .is_none_or(|value| value.trim().is_empty()))
    {
        return false;
    }
    let mut failed = action
        .steps
        .iter()
        .filter(|step| step.status == ActionStepStatus::Failed);
    let Some(failure) = failed.next() else {
        return false;
    };
    if failed.next().is_some()
        || failure.parent_key.is_some()
        || failure.started_at_ms.is_none()
        || failure.finished_at_ms.is_none()
        || failure.diagnostic.is_none()
    {
        return false;
    }
    let Some(compensation) = summary.get("startupCompensation") else {
        return false;
    };
    let admitted = compensation.get("kind").and_then(serde_json::Value::as_str)
        == Some("agentTurnNotAdmitted");
    let turn = compensation
        .get("turnId")
        .and_then(serde_json::Value::as_str);
    let attempt = compensation
        .get("attemptId")
        .and_then(serde_json::Value::as_str);
    if !admitted
        || turn.is_none_or(|value| value.trim().is_empty())
        || attempt.is_none_or(|value| value.trim().is_empty())
    {
        return false;
    }
    action.steps.iter().all(|step| {
        if step.key == failure.key {
            return true;
        }
        step.parent_key.is_none()
            && matches!(
                step.status,
                ActionStepStatus::Completed | ActionStepStatus::Skipped
            )
            && step.finished_at_ms.is_some()
            && step.diagnostic.is_none()
    })
        && validate(&action.steps).is_ok()
}

pub fn service_key(id: &str) -> String {
    format!("service:{id}")
}

pub fn plan(services: &[ProjectServiceDefinition]) -> Result<Vec<ActionStep>, String> {
    let step = |key: &str, dependencies: Vec<String>, label: Option<String>| ActionStep {
        key: key.into(),
        depends_on: Some(dependencies),
        label,
        ..Default::default()
    };
    let mut steps = vec![
        step("preflight", vec![], None),
        step("managedTools", vec!["preflight".into()], None),
        step("workspacePreparation", vec!["managedTools".into()], None),
        step("runtimeRecovery", vec!["workspacePreparation".into()], None),
    ];
    if !services.is_empty() {
        steps.push(step("tiltStartup", vec!["runtimeRecovery".into()], None));
        for service in services {
            let dependencies = std::iter::once("tiltStartup".into())
                .chain(
                    service
                        .depends_on_service_ids
                        .iter()
                        .map(|id| service_key(id.as_str())),
                )
                .collect();
            steps.push(step(
                &service_key(service.id.as_str()),
                dependencies,
                Some(service.name.clone()),
            ));
        }
    }
    steps.push(step(
        "agentStartup",
        if services.is_empty() {
            vec!["runtimeRecovery".into()]
        } else {
            services
                .iter()
                .map(|service| service_key(service.id.as_str()))
                .collect()
        },
        None,
    ));
    for step in &mut steps {
        step.timeout_seconds = if step.key == "workspacePreparation" {
            Some(WORKSPACE_PREPARATION_TIMEOUT_SECONDS)
        } else {
            services
                .iter()
                .find(|service| service_key(service.id.as_str()) == step.key)
                .map(|service| u64::from(service.timeout_seconds))
        };
    }
    validate(&steps)?;
    Ok(steps)
}

pub fn recovery_plan(services: &[ProjectServiceDefinition]) -> Result<Vec<ActionStep>, String> {
    let mut steps = plan(services)?;
    let recovery = [
        ("workspaceUsers", "preflight"),
        ("workspaceRebuild", "workspaceUsers"),
        ("workspaceCommit", "workspaceRebuild"),
    ]
    .map(|(key, prerequisite)| ActionStep {
        key: key.into(),
        depends_on: Some(vec![prerequisite.into()]),
        ..Default::default()
    });
    steps.splice(1..1, recovery);
    steps
        .iter_mut()
        .find(|step| step.key == "managedTools")
        .expect("startup owns tools")
        .depends_on = Some(vec!["workspaceCommit".into()]);
    validate_execution(&steps)?;
    Ok(steps)
}

pub fn validate(steps: &[ActionStep]) -> Result<(), String> {
    let keys: BTreeSet<_> = steps.iter().map(|step| step.key.as_str()).collect();
    if keys.len() != steps.len() {
        return Err("Duplicate startup dependency".into());
    }
    let mut resolved = BTreeSet::new();
    loop {
        let before = resolved.len();
        for step in steps {
            if step
                .dependencies()
                .iter()
                .all(|key| resolved.contains(key.as_str()))
            {
                resolved.insert(step.key.as_str());
            }
        }
        if resolved.len() == steps.len() {
            return Ok(());
        }
        if resolved.len() == before {
            return Err("Startup dependencies contain a cycle or missing prerequisite".into());
        }
    }
}

pub fn validate_execution(steps: &[ActionStep]) -> Result<(), String> {
    validate(steps)?;
    let services = steps
        .iter()
        .filter(|step| step.key.starts_with("service:"))
        .map(|step| step.key.clone())
        .collect::<BTreeSet<_>>();
    let recovering = steps.iter().any(|step| {
        matches!(
            step.key.as_str(),
            "workspaceUsers" | "workspaceRebuild" | "workspaceCommit"
        )
    });
    if recovering
        && [
            "workspaceUsers",
            "workspaceRebuild",
            "workspaceCommit",
            "managedTools",
        ]
        .iter()
        .any(|key| !steps.iter().any(|step| step.key == *key))
    {
        return Err("Workspace recovery plan is missing a required dependency".into());
    }
    let expected = [
        "preflight",
        "workspacePreparation",
        "runtimeRecovery",
        "agentStartup",
    ];
    if expected
        .iter()
        .any(|key| !steps.iter().any(|step| step.key == *key))
    {
        return Err("Startup plan is missing a required dependency".into());
    }
    for step in steps {
        let actual = step.dependencies().iter().cloned().collect::<BTreeSet<_>>();
        let required: BTreeSet<String> = match step.key.as_str() {
            "preflight" => BTreeSet::new(),
            "workspaceUsers" if recovering => ["preflight".into()].into(),
            "workspaceRebuild" if recovering => ["workspaceUsers".into()].into(),
            "workspaceCommit" if recovering => ["workspaceRebuild".into()].into(),
            "managedTools" => [if recovering {
                "workspaceCommit".into()
            } else {
                "preflight".into()
            }]
            .into(),
            "workspacePreparation" => [if keys_include_tools(steps) {
                "managedTools".into()
            } else {
                "preflight".into()
            }]
            .into(),
            "runtimeRecovery" => ["workspacePreparation".into()].into(),
            "tiltStartup" if !services.is_empty() => ["runtimeRecovery".into()].into(),
            "agentStartup" if services.is_empty() => ["runtimeRecovery".into()].into(),
            "agentStartup" => services.clone(),
            key if services.contains(key) && key.len() > "service:".len() => {
                if !actual.contains("tiltStartup")
                    || actual
                        .iter()
                        .any(|key| key != "tiltStartup" && !services.contains(key))
                {
                    return Err("Invalid Service startup dependencies".into());
                }
                actual.clone()
            }
            _ => return Err("Unknown startup dependency".into()),
        };
        if actual != required || actual.len() != step.dependencies().len() {
            return Err("Invalid startup dependency edges".into());
        }
        let abandoned_skip = step.status == ActionStepStatus::Skipped
            && step.started_at_ms.is_none()
            && steps
                .iter()
                .any(|item| item.key == "preflight" && item.status == ActionStepStatus::Failed)
            && steps
                .iter()
                .filter(|item| item.key != "preflight")
                .all(|item| {
                    item.status == ActionStepStatus::Skipped && item.started_at_ms.is_none()
                });
        if (matches!(
            step.status,
            ActionStepStatus::Active | ActionStepStatus::Completed
        ) || (step.status == ActionStepStatus::Skipped && !abandoned_skip))
            && !step.dependencies().iter().all(|key| {
                steps.iter().any(|prior| {
                    &prior.key == key
                        && matches!(
                            prior.status,
                            ActionStepStatus::Completed | ActionStepStatus::Skipped
                        )
                })
            })
        {
            return Err("Startup consumer has unfinished dependencies".into());
        }
    }
    Ok(())
}

fn keys_include_tools(steps: &[ActionStep]) -> bool {
    steps.iter().any(|step| step.key == "managedTools")
}

pub fn transition(
    steps: &mut [ActionStep],
    key: &str,
    status: ActionStepStatus,
    now: u64,
    detail: Option<String>,
) -> Result<(), String> {
    let index = steps
        .iter()
        .position(|step| step.key == key)
        .ok_or_else(|| format!("Unknown startup step: {key}"))?;
    if steps[index].status == status {
        return Ok(());
    }
    if matches!(
        steps[index].status,
        ActionStepStatus::Completed | ActionStepStatus::Skipped | ActionStepStatus::Failed
    ) {
        return Err(format!("Startup step {key} is already terminal"));
    }
    if matches!(
        status,
        ActionStepStatus::Active | ActionStepStatus::Completed | ActionStepStatus::Skipped
    ) && !steps[index].dependencies().iter().all(|dependency| {
        steps.iter().any(|step| {
            &step.key == dependency
                && matches!(
                    step.status,
                    ActionStepStatus::Completed | ActionStepStatus::Skipped
                )
        })
    }) {
        return Err(format!("Startup step {key} has unfinished dependencies"));
    }
    let step = &mut steps[index];
    if status == ActionStepStatus::Completed && step.status != ActionStepStatus::Active {
        return Err(format!("Startup step {key} has not started"));
    }
    if status == ActionStepStatus::Active {
        step.started_at_ms = Some(now);
    }
    if matches!(
        status,
        ActionStepStatus::Completed | ActionStepStatus::Skipped | ActionStepStatus::Failed
    ) {
        step.finished_at_ms = Some(now);
    }
    step.status = status;
    step.detail = detail;
    Ok(())
}

#[cfg(test)]
mod tests;
