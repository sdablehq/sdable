//! A source owns its pending facts. The runtime owns when and where to offer them.
use sdable_core::session_context::AgentInput;
use serde_json::Value;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::time::{Duration, Instant};

mod delivery;
#[cfg(test)]
mod tests;
pub(super) use delivery::METHOD;
pub(super) use delivery::Window;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Timing {
    NextTurn,
    Earliest,
}

/// The field and guidance are Host constants. Untrusted material goes only in data.
/// A revision identifies a batch or snapshot within this source and recipient.
pub(crate) struct Notification<R> {
    pub field: &'static str,
    pub revision: R,
    pub data: Value,
    pub guidance: &'static str,
    pub timing: Timing,
}

/// Called off the transport reader, only for a live, bound turn.
/// Sources must recheck eligibility. Returning a notification never acknowledges it.
pub(crate) type Source = Arc<dyn Fn(Probe) -> Option<Notification<String>> + Send + Sync>;

#[derive(Clone)]
pub(crate) struct Probe {
    cancelled: Arc<AtomicBool>,
    deadline: Instant,
}

impl Probe {
    fn new(wait: Duration) -> Self {
        Self {
            cancelled: Arc::new(AtomicBool::new(false)),
            deadline: Instant::now() + wait,
        }
    }

    pub(crate) fn remaining(&self) -> Duration {
        self.deadline.saturating_duration_since(Instant::now())
    }

    pub(crate) fn active(&self) -> bool {
        !self.cancelled.load(Ordering::Acquire) && Instant::now() < self.deadline
    }
}

/// Reuse the same fact on providers without a running-turn channel. If the natural
/// prompt already includes it, do not offer it again on this dispatch.
pub(crate) async fn prepare(source: Source, input: &mut AgentInput) -> Source {
    let initial = Arc::clone(&source);
    let wait = Duration::from_millis(500);
    let probe = Probe::new(wait);
    let check = probe.clone();
    let work = crate::control_plane::blocking::run("prepare notifications", move || {
        Ok(check.active().then(|| initial(check)).flatten())
    });
    let offered = match tokio::time::timeout(wait, work).await {
        Ok(Ok(Some(n))) if probe.active() => {
            let field = n.field;
            n.offer(input, Timing::NextTurn)
                .map(|revision| (field, revision))
        }
        _ => None,
    };
    Arc::new(move |probe| {
        source(probe).filter(|n| {
            !offered
                .as_ref()
                .is_some_and(|(field, revision)| n.field == *field && n.revision == *revision)
        })
    })
}

impl<R> Notification<R> {
    pub(crate) fn offer(self, input: &mut AgentInput, opportunity: Timing) -> Option<R> {
        if opportunity == Timing::Earliest && self.timing == Timing::NextTurn {
            return None;
        }
        input.context[self.field] = self.data;
        input.instructions.push('\n');
        input.instructions.push_str(self.guidance);
        Some(self.revision)
    }
}
