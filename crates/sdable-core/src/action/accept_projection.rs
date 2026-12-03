use super::*;
use crate::acceptance::{AcceptProgress, AcceptStepState, RECORD_DONE_KEY};

fn domain_roots(steps: &[ActionStep]) -> impl Iterator<Item = &ActionStep> {
    steps
        .iter()
        .filter(|step| step.parent_key.is_none() && step.key != RECORD_DONE_KEY)
}

impl ActionExecution {
    pub fn accept_command_id(&self) -> Option<&str> {
        if self.kind != ActionKey::AcceptChange || self.source_command_id.is_none() {
            return None;
        }
        self.result_summary
            .as_ref()
            .and_then(|summary| summary.get("acceptCommandId"))
            .and_then(serde_json::Value::as_str)
            .or(self.source_command_id.as_deref())
    }

    pub fn observe_accept_progress(&self, progress: &AcceptProgress) -> Option<Self> {
        if self.project_id != progress.project_id
            || self.change_id.as_ref() != Some(&progress.change_id)
            || self.accept_command_id() != Some(progress.command_id.as_str())
        {
            return None;
        }
        if self.status == ActionStatus::Failed
            && self.blocker.as_deref() == Some("actionExecution.interrupted")
            && !progress.done
            && !progress.failed
        {
            return Some(self.clone());
        }
        let mut observed = self.clone();
        observed.status = ActionStatus::Active;
        observed.project_accept_progress(progress);
        if matches!(self.status, ActionStatus::Active | ActionStatus::NeedsInput) {
            return Some(observed);
        }
        let roots_match = domain_roots(&self.steps)
            .zip(domain_roots(&observed.steps))
            .all(|(a, b)| {
                a.key == b.key
                    && a.status == b.status
                    && a.detail == b.detail
                    && a.diagnostic == b.diagnostic
            })
            && domain_roots(&self.steps).count() == progress.steps.len();
        let material_change = self.status == ActionStatus::Cancelled
            && progress.failed
            && self.result_summary.as_ref().is_some_and(|summary| {
                summary.get("status").and_then(serde_json::Value::as_str) == Some("continue")
                    && summary.get("reason").and_then(serde_json::Value::as_str) == Some("basisChanged")
            });
        if roots_match && (self.status == observed.status || material_change) {
            Some(self.clone())
        } else {
            None
        }
    }

    pub fn project_accept_progress(&mut self, progress: &AcceptProgress) {
        if self.status != ActionStatus::Active
            || self.project_id != progress.project_id
            || self.change_id.as_ref() != Some(&progress.change_id)
            || self.accept_command_id() != Some(progress.command_id.as_str())
        {
            return;
        }
        let checking_recovery = self.result_reason.as_deref() == Some("accept.checking")
            && self.source_command_id.as_deref() != Some(progress.command_id.as_str());
        let children = self
            .steps
            .iter()
            .filter(|step| step.parent_key.is_some())
            .cloned()
            .collect::<Vec<_>>();
        let prior_record_done = self
            .steps
            .iter()
            .find(|step| step.key == RECORD_DONE_KEY)
            .cloned();
        self.steps = progress
            .steps
            .iter()
            .map(|item| ActionStep {
                key: item.step.key().into(),
                status: match item.state {
                    AcceptStepState::Pending => ActionStepStatus::Pending,
                    AcceptStepState::Active => ActionStepStatus::Active,
                    AcceptStepState::Completed => ActionStepStatus::Completed,
                    AcceptStepState::Skipped => ActionStepStatus::Skipped,
                    AcceptStepState::Failed => ActionStepStatus::Failed,
                },
                detail: item.error.clone().or_else(|| item.result.clone()),
                diagnostic: if progress.failed || item.state == AcceptStepState::Failed {
                    item.diagnostic.clone()
                } else {
                    None
                },
                depends_on: if checking_recovery {
                    None
                } else {
                    self.steps
                        .iter()
                        .find(|step| step.key == item.step.key())
                        .and_then(|step| step.depends_on.clone())
                },
                ..self
                    .steps
                    .iter()
                    .find(|step| step.key == item.step.key())
                    .cloned()
                    .unwrap_or_default()
            })
            .collect();
        let record_done_status = if progress.done {
            ActionStepStatus::Completed
        } else if progress.finalization_started_at_ms.is_some()
            || progress.external_effects_complete()
        {
            ActionStepStatus::Active
        } else {
            ActionStepStatus::Pending
        };
        let mut record_done = prior_record_done.unwrap_or_else(|| ActionStep {
            key: RECORD_DONE_KEY.into(),
            depends_on: Some(vec!["cleanupWorktree".into()]),
            ..Default::default()
        });
        if checking_recovery {
            record_done.depends_on = None;
        }
        record_done.status = record_done_status;
        if record_done_status == ActionStepStatus::Active {
            record_done.finished_at_ms = None;
        }
        if record_done_status == ActionStepStatus::Pending {
            record_done.started_at_ms = None;
            record_done.finished_at_ms = None;
        }
        self.steps.push(record_done);
        self.steps.extend(children);
        self.result_reason = if progress.done {
            None
        } else if progress.external_effects_complete() {
            Some("accept.finalizing".into())
        } else {
            Some("accept.executing".into())
        };
        if progress.done {
            self.status = ActionStatus::Completed;
            self.error_code = None;
            self.blocker = None;
            self.recoverable = false;
        }
        let closing_state = progress.closing_state();
        if closing_state == crate::acceptance::AcceptClosingState::Observing {
            self.status = ActionStatus::Active;
            self.error_code = None;
            self.blocker = None;
            self.recoverable = false;
        }
        if matches!(
            closing_state,
            crate::acceptance::AcceptClosingState::AwaitingDecision
                | crate::acceptance::AcceptClosingState::Failed
        ) {
            self.status = if progress.failed {
                ActionStatus::Failed
            } else {
                ActionStatus::NeedsInput
            };
            self.blocker = Some(
                progress
                    .closing
                    .as_ref()
                    .unwrap()
                    .remaining
                    .iter()
                    .map(|item| item.reason.as_str())
                    .collect::<Vec<_>>()
                    .join("; "),
            );
            if self.blocker.as_deref() == Some("") {
                self.blocker = progress
                    .step(crate::acceptance::AcceptStep::StopChangeSessions)
                    .and_then(|step| {
                        step.result.clone().or_else(|| {
                            step.diagnostic.as_ref().and_then(|value| {
                                value
                                    .get("message")
                                    .and_then(serde_json::Value::as_str)
                                    .map(str::to_owned)
                            })
                        })
                    });
            }
            self.recoverable = true;
            self.result_reason = Some(
                if progress.failed {
                    "accept.failed"
                } else {
                    "accept.closePending"
                }
                .into(),
            );
            self.error_code = progress
                .closing
                .as_ref()
                .unwrap()
                .remaining
                .iter()
                .filter_map(|item| item.diagnostic.as_ref())
                .find_map(|value| {
                    value
                        .get("code")
                        .cloned()
                        .and_then(|code| serde_json::from_value::<ErrorCode>(code).ok())
                });
            if self.error_code.is_none() {
                self.error_code = progress
                    .step(crate::acceptance::AcceptStep::StopChangeSessions)
                    .and_then(|step| step.diagnostic.as_ref())
                    .and_then(|value| value.get("code").cloned())
                    .and_then(|code| serde_json::from_value::<ErrorCode>(code).ok());
            }
            if !progress.failed {
                self.error_code = None;
            }
            if self.status == ActionStatus::Failed {
                if self.error_code.is_none() {
                    self.status = ActionStatus::NeedsInput;
                } else {
                    self.project_accept_failure_status(progress);
                }
            }
            return;
        }
        if progress.failed && !progress.done && checking_recovery {
            self.result_reason = Some("accept.checking".into());
            return;
        }
        if progress.failed && !progress.done {
            self.error_code = progress
                .steps
                .iter()
                .filter_map(|step| step.diagnostic.as_ref())
                .find_map(|value| {
                    value
                        .get("code")
                        .cloned()
                        .and_then(|code| serde_json::from_value::<ErrorCode>(code).ok())
                })
                .or(self.error_code);
            self.blocker = progress.failure.clone();
            self.recoverable = true;
            if self.error_code.is_some() {
                self.result_reason = Some("accept.failed".into());
                self.project_accept_failure_status(progress);
            } else {
                self.status = ActionStatus::NeedsInput;
                self.result_reason = Some("accept.resultUnknown".into());
            }
        }
    }

    fn project_accept_failure_status(&mut self, progress: &AcceptProgress) {
        let unresolved = self.has_unresolved_accept_owners(progress);
        self.status = if unresolved {
            ActionStatus::NeedsInput
        } else {
            ActionStatus::Failed
        };
        if !unresolved {
            for step in &mut self.steps {
                if step.parent_key.is_none()
                    && step.key != RECORD_DONE_KEY
                    && step.status == ActionStepStatus::Active
                {
                    step.status = ActionStepStatus::Failed;
                }
            }
        }
    }

    pub fn has_unresolved_accept_owners(&self, progress: &AcceptProgress) -> bool {
        self.project_id == progress.project_id
            && self.change_id.as_ref() == Some(&progress.change_id)
            && self.accept_command_id() == Some(progress.command_id.as_str())
            && (progress
                .closing
                .as_ref()
                .is_some_and(|closing| !closing.remaining.is_empty())
                || self.steps.iter().any(|step| {
                    step.parent_key.is_some() && step.status == ActionStepStatus::Active
                }))
    }
}

impl ActionStore {
    pub fn project_accept_progress(&mut self, progress: &AcceptProgress) {
        for execution in self.executions.values_mut() {
            execution.project_accept_progress(progress);
        }
    }
}

#[cfg(test)]
#[path = "accept_projection/closing_tests.rs"]
mod closing_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::acceptance::{ACTION_STEP_KEYS, AcceptStep};
    #[test]
    fn exact_receipt_drives_steps_and_only_done_confirms_success() {
        let mut action = test_support::sample_execution();
        let definition = ActionDefinition::registered(ActionKey::AcceptChange);
        action.kind = definition.key;
        action.domain = definition.domain;
        action.presentation = definition.presentation;
        action.source_command_id = Some("human:accept".into());
        let mut progress = AcceptProgress::new(
            action.project_id.clone(),
            action.change_id.clone().unwrap(),
            4,
            "human:accept".into(),
        );
        for item in &mut progress.steps {
            item.state = AcceptStepState::Completed;
        }
        action.project_accept_progress(&progress);
        assert_eq!(action.status, ActionStatus::Active);
        assert_eq!(action.result_reason.as_deref(), Some("accept.finalizing"));
        assert_eq!(
            action
                .steps
                .iter()
                .map(|step| step.key.as_str())
                .collect::<Vec<_>>(),
            ACTION_STEP_KEYS
        );
        assert_eq!(
            action
                .steps
                .iter()
                .find(|step| step.key == crate::acceptance::RECORD_DONE_KEY)
                .map(|step| step.status),
            Some(ActionStepStatus::Active)
        );
        progress.done = true;
        action.project_accept_progress(&progress);
        assert_eq!(action.status, ActionStatus::Completed);
        assert_eq!(
            action
                .steps
                .iter()
                .find(|step| step.key == crate::acceptance::RECORD_DONE_KEY)
                .map(|step| step.status),
            Some(ActionStepStatus::Completed)
        );
        let before = action.clone();
        progress.command_id = "other:command".into();
        progress.done = false;
        action.project_accept_progress(&progress);
        assert_eq!(action, before);
    }
    #[test]
    fn plan_order_and_dependency_survive_closing_and_completion_without_rewriting_history() {
        let mut action = test_support::sample_execution();
        action.kind = ActionKey::AcceptChange;
        action.source_command_id = Some("accept".into());
        action.steps = ActionDefinition::registered(ActionKey::AcceptChange).initial_steps();
        let mut progress = AcceptProgress::new(
            action.project_id.clone(),
            action.change_id.clone().unwrap(),
            1,
            "accept".into(),
        );
        for state in [
            AcceptStepState::Pending,
            AcceptStepState::Active,
            AcceptStepState::Completed,
        ] {
            progress
                .step_mut(AcceptStep::CleanupWorktree)
                .unwrap()
                .state = state;
            action.project_accept_progress(&progress);
            assert_eq!(
                action
                    .steps
                    .iter()
                    .map(|step| step.key.as_str())
                    .collect::<Vec<_>>(),
                ACTION_STEP_KEYS
            );
            assert_eq!(
                action
                    .steps
                    .iter()
                    .find(|step| step.key == crate::acceptance::RECORD_DONE_KEY)
                    .and_then(|step| step.depends_on.clone()),
                Some(vec!["cleanupWorktree".into()])
            );
            progress.closing = Some(crate::acceptance::AcceptClosing {
                remaining: vec![],
                observed_at_ms: 1,
            });
        }
        for step in &mut action.steps {
            step.depends_on = None;
        }
        progress.steps.swap(3, 4);
        action.project_accept_progress(&progress);
        assert_eq!(action.steps[3].key, "cleanupWorktree");
        assert_eq!(action.steps[3].status, ActionStepStatus::Completed);
        assert!(action.steps[3].depends_on.is_none());
        assert_eq!(action.steps[4].key, "stopChangeSessions");
    }

    #[test]
    fn previous_five_step_accept_plan_stays_readable() {
        let definition = ActionDefinition::registered(ActionKey::AcceptChange);
        let mut action = test_support::sample_execution();
        action.kind = definition.key;
        action.domain = definition.domain;
        action.presentation = definition.presentation;
        action.source_command_id = Some("human:accept".into());
        action.steps = [
            "archiveOpenSpec",
            "commitWorktree",
            "fastForwardDestination",
            "stopChangeSessions",
            "cleanupWorktree",
        ]
        .into_iter()
        .map(|key| ActionStep {
            key: key.into(),
            ..Default::default()
        })
        .collect();
        action.validate().unwrap();
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("actions.json");
        let mut store = ActionStore::default();
        let stored = store.put(action).unwrap();
        store.persist(&path).unwrap();
        assert_eq!(
            ActionStore::load(&path).unwrap().execution(&stored.id),
            Some(&stored)
        );
        assert_eq!(stored.steps.len(), 5);
    }

    #[test]
    fn recovery_does_not_apply_current_registration_to_historical_plan() {
        let mut action = test_support::sample_execution();
        action.kind = ActionKey::AcceptChange;
        action.source_command_id = Some("recovery".into());
        action.result_reason = Some("accept.checking".into());
        action.result_summary = Some(serde_json::json!({"acceptCommandId":"original"}));
        action.steps = ActionDefinition::registered(ActionKey::AcceptChange).initial_steps();
        let progress = AcceptProgress::new(
            action.project_id.clone(),
            action.change_id.clone().unwrap(),
            1,
            "original".into(),
        );
        action.project_accept_progress(&progress);
        assert!(action.steps.iter().all(|step| step.depends_on.is_none()));
        action.project_accept_progress(&progress);
        assert!(action.steps.iter().all(|step| step.depends_on.is_none()));
    }

    #[test]
    fn historical_action_is_not_paired_by_change() {
        let mut action = test_support::sample_execution();
        action.kind = ActionKey::AcceptChange;
        let before = action.clone();
        let progress = AcceptProgress::new(
            action.project_id.clone(),
            action.change_id.clone().unwrap(),
            4,
            "old".into(),
        );
        action.project_accept_progress(&progress);
        assert_eq!(action, before);
    }
    #[test]
    fn interrupted_action_keeps_original_identity_only_for_matching_receipt() {
        let mut action = test_support::sample_execution();
        action.kind = ActionKey::AcceptChange;
        action.source_command_id = Some("original".into());
        action.status = ActionStatus::Failed;
        action.blocker = Some("actionExecution.interrupted".into());
        let progress = AcceptProgress::new(
            action.project_id.clone(),
            action.change_id.clone().unwrap(),
            1,
            "original".into(),
        );
        assert_eq!(
            action.observe_accept_progress(&progress),
            Some(action.clone())
        );
        let mut unrelated = progress.clone();
        unrelated.command_id = "other".into();
        assert!(action.observe_accept_progress(&unrelated).is_none());
        action.blocker = None;
        assert!(action.observe_accept_progress(&progress).is_none());
    }
    #[test]
    fn waiting_turns_and_resource_failure_have_distinct_valid_observations() {
        let mut action = test_support::sample_execution();
        let definition = ActionDefinition::registered(ActionKey::AcceptChange);
        action.kind = definition.key;
        action.domain = definition.domain;
        action.presentation = definition.presentation;
        action.source_command_id = Some("human:close".into());
        let mut progress = AcceptProgress::new(
            action.project_id.clone(),
            action.change_id.clone().unwrap(),
            4,
            "human:close".into(),
        );
        progress.closing = Some(crate::acceptance::AcceptClosing {
            remaining: vec![],
            observed_at_ms: 1,
        });
        let step = progress.step_mut(AcceptStep::StopChangeSessions).unwrap();
        step.state = AcceptStepState::Active;
        step.result = Some("Waiting for original Turns".into());
        let pending = action.observe_accept_progress(&progress).unwrap();
        assert_eq!(pending.status, ActionStatus::NeedsInput);
        assert!(pending.error_code.is_none());
        assert!(pending.validate().is_ok());
        assert!(!progress.workspace_cleanup_admissible());
        progress.failed = true;
        progress.failure = Some("Actual Attempt close failure".into());
        let step = progress.step_mut(AcceptStep::StopChangeSessions).unwrap();
        step.result = None;
        step.diagnostic = Some(
            serde_json::json!({"code":50103,"data":{"errorId":"original-resource-error"},"message":"Actual Attempt close failure"}),
        );
        let failed = pending.observe_accept_progress(&progress).unwrap();
        assert_eq!(failed.status, ActionStatus::Failed);
        assert_eq!(failed.error_code, Some(ErrorCode::new(50103)));
        assert!(failed.validate().is_ok());
        assert_eq!(
            failed
                .steps
                .iter()
                .find(|step| step.key == "stopChangeSessions")
                .unwrap()
                .diagnostic
                .as_ref()
                .unwrap()["data"]["errorId"],
            "original-resource-error"
        );
        progress
            .step_mut(AcceptStep::StopChangeSessions)
            .unwrap()
            .state = AcceptStepState::Completed;
        progress.failed = false;
        assert!(failed.observe_accept_progress(&progress).is_none());
    }
    #[test]
    fn initial_close_scope_and_retry_diagnostics_do_not_request_human_input() {
        let mut action = test_support::sample_execution();
        let definition = ActionDefinition::registered(ActionKey::AcceptChange);
        action.kind = definition.key;
        action.domain = definition.domain;
        action.presentation = definition.presentation;
        action.source_command_id = Some("human:observing".into());
        let mut progress = AcceptProgress::new(
            action.project_id.clone(),
            action.change_id.clone().unwrap(),
            4,
            "human:observing".into(),
        );
        progress.closing = Some(crate::acceptance::AcceptClosing {
            remaining: vec![crate::acceptance::AcceptClosingRemaining {
                session_id: "session:observing".into(),
                instance_id: "instance:observing".into(),
                observation_id: "observation:observing".into(),
                phase: crate::acceptance::AcceptClosingPhase::ProtocolNotification,
                reason: "Normal close in progress".into(),
                diagnostic: None,
            }],
            observed_at_ms: 1,
        });
        progress
            .step_mut(AcceptStep::StopChangeSessions)
            .unwrap()
            .state = AcceptStepState::Active;
        progress
            .step_mut(AcceptStep::StopChangeSessions)
            .unwrap()
            .diagnostic = Some(
            serde_json::json!({"code":50103,"data":{"errorId":"old-error"},"message":"Historical attempt failed"}),
        );
        progress.begin_closing_observation();
        let observed = action.observe_accept_progress(&progress).unwrap();
        assert_eq!(observed.status, ActionStatus::Active);
        assert!(observed.blocker.is_none());
        assert!(observed.error_code.is_none());
        assert!(!observed.recoverable);
        assert!(
            observed
                .steps
                .iter()
                .find(|step| step.key == "stopChangeSessions")
                .unwrap()
                .diagnostic
                .is_none()
        );
        progress
            .step_mut(AcceptStep::StopChangeSessions)
            .unwrap()
            .result = Some("Bounded observation ended with remaining owners".into());
        let pending = action.observe_accept_progress(&progress).unwrap();
        assert_eq!(pending.status, ActionStatus::NeedsInput);
        assert!(pending.error_code.is_none());
    }
}
