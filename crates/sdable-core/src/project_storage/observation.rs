use std::{sync::OnceLock, time::Duration};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WriteOutcome {
    Committed,
    RolledBack,
    BeginBusyExhausted,
    Failed,
    Closed,
    Reentrant,
    Saturated,
    CommitUnknown,
}

impl WriteOutcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Committed => "committed",
            Self::RolledBack => "rolledBack",
            Self::BeginBusyExhausted => "beginBusyExhausted",
            Self::Failed => "failed",
            Self::Closed => "closed",
            Self::Reentrant => "reentrant",
            Self::Saturated => "saturated",
            Self::CommitUnknown => "commitUnknown",
        }
    }
}

#[derive(Clone, Debug)]
pub struct WriteObservation {
    pub project_id: String,
    pub operation: &'static str,
    pub queue_wait: Duration,
    pub lease_hold: Duration,
    pub attempts: usize,
    pub outcome: WriteOutcome,
}

static OBSERVER: OnceLock<fn(&WriteObservation)> = OnceLock::new();

pub fn install_write_observer(observer: fn(&WriteObservation)) {
    let _ = OBSERVER.set(observer);
}

pub(super) fn record(observation: &WriteObservation) {
    if let Some(observer) = OBSERVER.get() {
        observer(observation);
    }
}
