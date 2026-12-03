use super::*;
use crate::control_plane::change::ProjectAuthorityRegistry;
use sdable_core::authority::Stage;
use sdable_core::work_round::WorkflowControl;
use std::sync::Mutex;

#[cfg(test)]
#[path = "human_work_tests.rs"]
mod reconciliation_tests;

pub(super) fn reconcile(
    authority: &ProjectAuthorityRegistry,
    slots: &Mutex<BTreeMap<ProjectId, DriverSlot>>,
    project: &ProjectId,
    observed: &OrchestrationOperation,
    change: &sdable_core::authority::ChangeLifecycleObservation,
    workflow: Option<&WorkflowControl>,
    round_live: bool,
) -> Result<bool, ErrorInput> {
    authority.write_owned(project, |repository| {
        if worker::worker_in_flight(slots, project, |key| {
            key == &WorkerKey::HumanPlay(change.id.clone())
        })? {
            return Ok(false);
        }
        let current = repository
            .orchestration_read()
            .orchestration_operation(&observed.id)?
            .ok_or("Original Human start operation missing")?;
        let current_change = repository.observe_change_lifecycle(project, &change.id)?;
        let current_control = repository.read_workflow_control(project, &change.id)?;
        if current != *observed
            || !current.state.unsettled()
            || current_change.revision != change.revision
            || current_change.stage != change.stage
            || current_control.as_ref() != workflow
        {
            return Ok(false);
        }
        if current_change.stage == Stage::Running
            && (current.state == OperationState::Recorded
                || current.result.as_ref().and_then(|r| r.get("controlBefore"))
                    == Some(&serde_json::to_value(&current_control)?))
        {
            return Ok(false);
        }
        let Some(reason) = ended(current_change.stage, current_control.as_ref(), round_live) else {
            return Ok(false);
        };
        let outcome = match reason {
            "workerUnavailable" | "reviewerUnavailable" | "readyCommandFailed" => {
                OperationState::Failed
            }
            _ => OperationState::Succeeded,
        };
        repository.orchestration().settle_orchestration_operation(
            project,
            &current.id,
            outcome,
            Some(
                serde_json::json!({"reason":reason,"changeRevision":current_change.revision,
                "workflowControl":current_control,"startResult":current.result}),
            ),
        )?;
        Ok(true)
    })
}

pub(super) fn ended(
    stage: Stage,
    control: Option<&WorkflowControl>,
    round_live: bool,
) -> Option<&str> {
    match stage {
        Stage::Ready => return Some("ready"),
        Stage::Done => return Some("done"),
        Stage::Cancelled => return Some("cancelled"),
        _ => {}
    }
    let control = control?;
    if control.playing || round_live {
        return None;
    }
    match control.reason.as_deref() {
        None | Some("hostRestart" | "migratedManagedControl") => None,
        Some(reason) => Some(reason),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn restart_preserves_capacity_and_real_loop_end_settles_it() {
        let change = sdable_core::authority::ChangeId::from("human-work".to_owned());
        for reason in ["hostRestart", "migratedManagedControl"] {
            let control = WorkflowControl::paused(change.clone(), reason, 1);
            assert_eq!(ended(Stage::Running, Some(&control), false), None);
        }
        for reason in [
            "humanPaused",
            "changeStopped",
            "humanGate",
            "noProgress",
            "workerUnavailable",
        ] {
            let control = WorkflowControl::paused(change.clone(), reason, 2);
            assert_eq!(ended(Stage::Running, Some(&control), false), Some(reason));
            assert_eq!(ended(Stage::Running, Some(&control), true), None);
        }
        for (stage, reason) in [
            (Stage::Ready, "ready"),
            (Stage::Done, "done"),
            (Stage::Cancelled, "cancelled"),
        ] {
            assert_eq!(ended(stage, None, true), Some(reason));
        }
        assert_eq!(ended(Stage::Running, None, false), None);
    }
}
