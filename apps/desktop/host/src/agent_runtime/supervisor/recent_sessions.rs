use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};
pub(crate) const RECENT_SESSION_CAPACITY: usize = 10;
pub(crate) const RECENT_SESSION_TTL: Duration = Duration::from_secs(30 * 60);

#[derive(Debug, Clone)]
pub(crate) struct HotSession {
    pub(crate) last_touched: Instant,
    pub(crate) active_turns: u32,
    pub(crate) retention_reason: Option<String>,
}

#[derive(Default)]
pub(crate) struct RecentSessionWindow {
    pub(crate) sessions: BTreeMap<String, HotSession>,
}

impl RecentSessionWindow {
    pub(crate) fn active_session_ids(&self) -> Vec<String> {
        self.sessions
            .iter()
            .filter(|(_, entry)| entry.active_turns > 0)
            .map(|(id, _)| id.clone())
            .collect()
    }

    pub(crate) fn begin_turn(&mut self, session_id: &str) {
        let entry = self
            .sessions
            .entry(session_id.to_owned())
            .or_insert(HotSession {
                last_touched: Instant::now(),
                active_turns: 0,
                retention_reason: None,
            });
        entry.last_touched = Instant::now();
        entry.active_turns = entry.active_turns.saturating_add(1);
    }

    pub(crate) fn end_turn(&mut self, session_id: &str) {
        if let Some(entry) = self.sessions.get_mut(session_id) {
            let was_active = entry.active_turns > 0;
            entry.active_turns = entry.active_turns.saturating_sub(1);
            if was_active && entry.active_turns == 0 {
                entry.last_touched = Instant::now();
            }
        }
    }

    pub(crate) fn remove(&mut self, session_id: &str) -> bool {
        if self
            .sessions
            .get(session_id)
            .is_some_and(|entry| entry.active_turns > 0)
        {
            return false;
        }
        self.sessions.remove(session_id).is_some()
    }

    pub(crate) fn candidates(
        &self,
        eligible: &BTreeMap<String, Option<Instant>>,
        now: Instant,
    ) -> Vec<(String, Instant)> {
        let mut ordinary = self
            .sessions
            .iter()
            .filter(|(_, entry)| entry.active_turns == 0)
            .filter_map(|(session_id, entry)| {
                eligible.get(session_id).map(|tool_finished| {
                    (
                        session_id.clone(),
                        tool_finished.map_or(entry.last_touched, |at| at.max(entry.last_touched)),
                    )
                })
            })
            .collect::<Vec<_>>();
        ordinary.sort_by_key(|(_, touched)| *touched);
        let overflow = ordinary.len().saturating_sub(RECENT_SESSION_CAPACITY);
        ordinary
            .into_iter()
            .enumerate()
            .filter_map(|(index, item)| {
                (index < overflow || now.saturating_duration_since(item.1) >= RECENT_SESSION_TTL)
                    .then_some(item)
            })
            .collect()
    }

    pub(crate) fn is_idle_at(&self, session_id: &str, selected_at: Instant) -> bool {
        self.sessions
            .get(session_id)
            .is_some_and(|entry| entry.active_turns == 0 && entry.last_touched <= selected_at)
    }
}

#[cfg(test)]
#[path = "idle_tests.rs"]
mod tests;
