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
