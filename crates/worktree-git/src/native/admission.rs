//! One execution budget per runtime family. Queue writes and barriers in
//! arrival order even if a higher-priority read can take a free process slot.
use super::*;
use std::collections::VecDeque;

#[derive(Clone, Copy, Debug, Default, Eq, Ord, PartialOrd, PartialEq)]
pub enum Priority {
    Interactive,
    #[default]
    Normal,
    Background,
}

#[derive(Default)]
struct State {
    active: usize,
    background: usize,
    sequence: u64,
    pending: VecDeque<(Priority, u64)>,
}

pub struct Budget {
    maximum: usize,
    background_limit: usize,
    state: Mutex<State>,
}

impl Budget {
    pub fn new(maximum: usize, background_limit: usize) -> Self {
        Self {
            maximum: maximum.max(1),
            background_limit: background_limit.max(1),
            state: Mutex::default(),
        }
    }
    pub fn pending(&self) -> usize {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .pending
            .len()
    }
    pub(super) fn admit(&self, r: &Runtime, start: Instant) -> Result<Slot<'_>> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| invalid("admission unavailable"))?;
        let request = (r.priority, state.sequence);
        state.sequence = state.sequence.wrapping_add(1);
        state.pending.push_back(request);
        loop {
            let first = state.pending.iter().min().copied();
            let stop = r.stop(start);
            if stop.is_some()
                || (first == Some(request)
                    && state.active < self.maximum
                    && (r.priority != Priority::Background
                        || state.background < self.background_limit))
            {
                state.pending.retain(|i| *i != request);
                if let Some(reason) = stop {
                    return Err(Failure::Interrupted {
                        reason,
                        dispatched: false,
                    });
                }
                state.active += 1;
                state.background += usize::from(r.priority == Priority::Background);
                return Ok(Slot(self, r.priority));
            }
            drop(state);
            thread::sleep(Duration::from_millis(5));
            state = self
                .state
                .lock()
                .map_err(|_| invalid("admission unavailable"))?;
        }
    }
}
pub(super) struct Slot<'a>(&'a Budget, Priority);
impl Drop for Slot<'_> {
    fn drop(&mut self) {
        let mut state = self.0.state.lock().unwrap_or_else(|e| e.into_inner());
        state.active -= 1;
        state.background -= usize::from(self.1 == Priority::Background);
    }
}

impl Repository {
    pub fn prioritized(&self, priority: Priority) -> Self {
        let mut repo = self.clone();
        repo.runtime.priority = priority;
        repo
    }
    pub(super) fn acquire(&self) -> Result<Guard> {
        let start = Instant::now();
        let mut queue = self
            .gate
            .queue
            .lock()
            .map_err(|_| invalid("write queue unavailable"))?;
        let ticket = self.gate.sequence.fetch_add(1, Ordering::Relaxed);
        queue.push_back(ticket);
        self.gate.waiting.fetch_add(1, Ordering::Relaxed);
        loop {
            if let Some(reason) = self.runtime.stop(start) {
                queue.retain(|t| *t != ticket);
                self.gate.waiting.fetch_sub(1, Ordering::Relaxed);
                return Err(Failure::Interrupted {
                    reason,
                    dispatched: false,
                });
            }
            if queue.front() == Some(&ticket) && !self.gate.held.swap(true, Ordering::AcqRel) {
                queue.pop_front();
                self.gate.waiting.fetch_sub(1, Ordering::Relaxed);
                return Ok(Guard(self.gate.clone()));
            }
            drop(queue);
            thread::sleep(Duration::from_millis(5));
            queue = self
                .gate
                .queue
                .lock()
                .map_err(|_| invalid("write queue unavailable"))?;
        }
    }
}
