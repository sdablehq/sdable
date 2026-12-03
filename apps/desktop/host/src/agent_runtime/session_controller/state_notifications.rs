use super::*;
use crate::control_plane::session_realtime::{SessionStateChange, entry_session};
use sdable_core::authority::ChangeId;
use std::{collections::BTreeSet, sync::OnceLock};

type StateListener = Arc<dyn Fn(&SessionStateChange) + Send + Sync>;
type HumanGateListener = Arc<dyn Fn(&ProjectId, &ChangeId) + Send + Sync>;

#[derive(Default)]
pub(super) struct StateNotifications {
    state: OnceLock<StateListener>,
    human_gate_changed: OnceLock<HumanGateListener>,
    human_gates: parking_lot::Mutex<BTreeMap<ProjectId, BTreeMap<ChangeId, BTreeSet<String>>>>,
}

impl StateNotifications {
    pub(super) fn publish(&self, change: SessionStateChange) {
        if let Some(listener) = self.state.get() {
            listener(&change);
        }
    }

    pub(super) fn seed_human_gates(&self, project: &ProjectId, store: &SessionStore) {
        let mut scoped = BTreeMap::<_, BTreeSet<_>>::new();
        for (change, id) in store.unresolved_human_gates(project) {
            scoped
                .entry(change.clone())
                .or_default()
                .insert(id.to_owned());
        }
        self.human_gates.lock().insert(project.clone(), scoped);
    }

    pub(super) fn remove_human_gates(&self, project: &ProjectId) {
        self.human_gates.lock().remove(project);
    }

    pub(super) fn publish_human_gate_changes(&self, project: &ProjectId, store: &mut SessionStore) {
        let changes = store.take_human_gate_changes();
        if changes.is_empty() {
            return;
        }
        let mut affected = BTreeMap::new();
        {
            let mut gates = self.human_gates.lock();
            let scoped = gates.entry(project.clone()).or_default();
            for ((change, id), waiting) in changes {
                affected
                    .entry(change.clone())
                    .or_insert_with(|| scoped.contains_key(&change));
                if waiting {
                    scoped.entry(change.clone()).or_default().insert(id);
                } else if let Some(ids) = scoped.get_mut(&change) {
                    ids.remove(&id);
                    if ids.is_empty() {
                        scoped.remove(&change);
                    }
                }
            }
            affected.retain(|change, was_waiting| *was_waiting != scoped.contains_key(change));
        }
        if let Some(listener) = self.human_gate_changed.get() {
            for change in affected.into_keys() {
                listener(project, &change);
            }
        }
    }
}

impl SessionController {
    pub(crate) fn has_committed_human_gate(&self, project: &ProjectId, change: &ChangeId) -> bool {
        self.state_notifications
            .human_gates
            .lock()
            .get(project)
            .is_some_and(|gates| gates.contains_key(change))
    }

    pub(crate) fn observe_human_gates(
        &self,
        listener: impl Fn(&ProjectId, &ChangeId) + Send + Sync + 'static,
    ) {
        assert!(
            self.state_notifications
                .human_gate_changed
                .set(Arc::new(listener))
                .is_ok()
        );
    }

    pub(crate) fn observe_state_changes(
        &self,
        listener: impl Fn(&SessionStateChange) + Send + Sync + 'static,
    ) {
        assert!(
            self.state_notifications
                .state
                .set(Arc::new(listener))
                .is_ok()
        );
    }

    pub(super) fn notify_interaction_change(
        &self,
        owner: &sdable_core::session::AgentSession,
        interaction: InteractionRequest,
    ) {
        self.state_notifications
            .publish(SessionStateChange::interaction(
                owner.project_id.clone(),
                entry_session(owner).clone(),
                owner.change_id().cloned(),
                interaction,
            ));
    }

    pub(crate) fn publish_interaction(
        &self,
        owner: &sdable_core::session::AgentSession,
        request_id: &str,
    ) {
        match self.interaction_for_source(&owner.id, request_id) {
            Ok(Some(request)) => self.notify_interaction_change(owner, request),
            Ok(None) => {}
            Err(error) => {
                let mut failure =
                    sdable_core::error::ErrorScope::named("get_agent_interaction").capture(error);
                crate::runtime_log::host_diagnostics::record(&mut failure);
            }
        }
    }

    pub(crate) fn publish_interactions_for_turn(
        &self,
        session_id: &sdable_core::session::SessionId,
        turn_id: &sdable_core::session::TurnId,
    ) {
        let Ok(store) = self.read_session(session_id) else {
            return;
        };
        let owner = store.session(session_id);
        let ids = store
            .interactions_for_session(session_id)
            .into_iter()
            .filter(|item| item.origin_turn_id.as_ref() == Some(turn_id))
            .map(|item| item.interaction_id)
            .collect::<Vec<_>>();
        drop(store);
        if let Some(owner) = owner {
            for id in ids {
                self.publish_interaction(&owner, &id);
            }
        }
    }

    pub(crate) fn notify_queue_change_by_id(&self, session_id: &sdable_core::session::SessionId) {
        let Ok(store) = self.read_session(session_id) else {
            return;
        };
        let Some(owner) = store.session(session_id) else {
            return;
        };
        drop(store);
        self.state_notifications.publish(SessionStateChange::queue(
            owner.project_id.clone(),
            session_id.clone(),
            owner.change_id().cloned(),
        ));
    }

    pub(super) fn notify_permission_change(&self, owner: &sdable_core::session::AgentSession) {
        self.state_notifications
            .publish(SessionStateChange::permission(
                owner.project_id.clone(),
                entry_session(owner).clone(),
                owner.change_id().cloned(),
            ));
    }
}
