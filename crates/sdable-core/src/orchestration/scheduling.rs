use super::*;
impl OrchestrationSnapshot {
    pub fn active_human_start(&self, change: &ChangeId) -> Option<&OrchestrationOperation> {
        self.operations.iter().find(|operation| {
            operation.kind == OperationKind::HumanStart
                && operation.state.unsettled()
                && self
                    .subscriptions
                    .iter()
                    .any(|s| s.id == operation.subscription_id && &s.change_id == change)
        })
    }
    pub fn human_start_count(&self) -> usize {
        self.operations
            .iter()
            .filter(|o| o.kind == OperationKind::HumanStart && o.state.unsettled())
            .count()
    }
    /// A manual advance admitted over the normal work limit owns one temporary slot.
    pub fn holds_temporary_slot(&self, subscription_id: &str) -> bool {
        self.operations.iter().any(|operation| {
            operation.subscription_id == subscription_id
                && operation.state.unsettled()
                && operation
                    .basis
                    .get("temporary")
                    .and_then(serde_json::Value::as_bool)
                    == Some(true)
        })
    }
    /// Temporary slots are counted by Change and survive handover until the loop ends.
    pub fn temporary_count(&self) -> usize {
        self.subscriptions
            .iter()
            .filter(|subscription| {
                !subscription.settled()
                    && (self.has_active_human_start(&subscription.id)
                        || self.holds_temporary_slot(&subscription.id))
            })
            .count()
    }
    pub fn has_active_human_start(&self, subscription_id: &str) -> bool {
        self.operations.iter().any(|o| {
            o.subscription_id == subscription_id
                && o.kind == OperationKind::HumanStart
                && o.state.unsettled()
        })
    }
    pub fn retains_human_start_history(&self, subscription_id: &str) -> bool {
        self.operations.iter().any(|operation| {
            operation.subscription_id == subscription_id
                && operation.kind == OperationKind::HumanStart
                && (operation.state.unsettled()
                    || operation
                        .basis
                        .get("authorizationId")
                        .and_then(serde_json::Value::as_str)
                        == self
                            .configuration
                            .authorization
                            .as_ref()
                            .map(|authorization| authorization.id.as_str()))
        })
    }
    pub fn work_count(&self) -> usize {
        self.subscriptions
            .iter()
            .filter(|subscription| {
                subscription.current()
                    && subscription.group == Group::Work
                    && !self.holds_temporary_slot(&subscription.id)
            })
            .count()
    }
    pub fn blocked_count(&self) -> usize {
        self.subscriptions
            .iter()
            .filter(|subscription| subscription.current() && subscription.group == Group::Blocked)
            .count()
    }
    pub fn refresh_backpressure(&mut self) {
        self.backpressure = has_backpressure(
            self.blocked_count(),
            self.configuration.blocked_limit,
            || {
                self.subscriptions.iter().any(|subscription| {
                    subscription.current()
                        && waits_for_blocked_slot(
                            subscription.group,
                            subscription.waiting_reason.is_some(),
                            subscription.active_operation_id.is_some(),
                            self.has_active_human_start(&subscription.id),
                        )
                })
            },
        );
    }
    pub fn can_observe_prepared_draft(&self) -> bool {
        let mut observation = self.clone();
        observation.rebalance();
        observation.has_prepared_capacity()
    }

    pub(super) fn prepared_authorization(&self) -> Option<&Delegation> {
        if self.backpressure || self.work_count() >= self.configuration.work_limit as usize {
            return None;
        }
        self.configuration.valid_authorization()
    }

    pub(super) fn has_prepared_capacity(&self) -> bool {
        self.prepared_authorization().is_some()
    }

    pub fn rebalance(&mut self) {
        for i in 0..self.subscriptions.len() {
            if !self.subscriptions[i].current()
                || self.subscriptions[i].group != Group::Blocked
                || self.subscriptions[i].waiting_reason.is_some()
                || self.subscriptions[i].handed_over
                || self.has_active_human_start(&self.subscriptions[i].id)
            {
                continue;
            }
            if self.work_count() < self.configuration.work_limit as usize {
                self.subscriptions[i].group = Group::Work;
            } else if let Some(j) = self.subscriptions.iter().position(|subscription| {
                subscription.current()
                    && subscription.group == Group::Work
                    && subscription.waiting_reason.is_some()
                    && subscription.active_operation_id.is_none()
                    && !self.has_active_human_start(&subscription.id)
            }) {
                self.subscriptions[j].group = Group::Blocked;
                self.subscriptions[i].group = Group::Work;
            }
        }
        for i in 0..self.subscriptions.len() {
            if self.blocked_count() >= self.configuration.blocked_limit as usize {
                break;
            }
            if self.has_active_human_start(&self.subscriptions[i].id) {
                continue;
            }
            let subscription = &mut self.subscriptions[i];
            if subscription.current()
                && subscription.group == Group::Work
                && subscription.waiting_reason.is_some()
                && subscription.active_operation_id.is_none()
            {
                subscription.group = Group::Blocked;
            }
        }
        self.refresh_backpressure();
    }
}

pub(super) fn waits_for_blocked_slot(
    group: Group,
    waiting: bool,
    operation_in_flight: bool,
    human_started: bool,
) -> bool {
    group == Group::Work && waiting && !operation_in_flight && !human_started
}

pub(super) fn has_backpressure(
    blocked: usize,
    limit: u32,
    work_waiting: impl FnOnce() -> bool,
) -> bool {
    blocked >= limit as usize && work_waiting()
}
