#![cfg(test)]
use super::*;

fn family() -> (SessionStore, SessionId, TurnId, SessionId, SessionId) {
    let mut store = SessionStore::default();
    let parent = store
        .open_global_session(
            &crate::ProjectId::from("project:activity".to_owned()),
            SessionSpace::Changes,
            "agent".into(),
            "open".into(),
        )
        .unwrap()
        .id;
    let parent_turn = TurnId::from("parent-turn".to_owned());
    store
        .begin_turn(
            parent_turn.clone(),
            &parent,
            "model".into(),
            None,
            None,
            None,
            "input".into(),
            "parent-event".into(),
            1,
        )
        .unwrap();
    store.mark_turn_running(&parent_turn).unwrap();
    let first = store
        .admit_delegated_session(
            &parent,
            &parent_turn,
            "create:first",
            "first task",
            "agent",
            "model",
            None,
            None,
        )
        .unwrap()
        .session
        .id;
    let second = store
        .admit_delegated_session(
            &parent,
            &parent_turn,
            "create:second",
            "second task",
            "agent",
            "model",
            None,
            None,
        )
        .unwrap()
        .session
        .id;
    store
        .bind_delegated_workspace(&first, std::env::temp_dir().join("sdable-activity-first").to_string_lossy().into_owned())
        .unwrap();
    store
        .bind_delegated_workspace(&second, std::env::temp_dir().join("sdable-activity-second").to_string_lossy().into_owned())
        .unwrap();
    (store, parent, parent_turn, first, second)
}

fn values(store: &SessionStore) -> BTreeMap<SessionId, bool> {
    store.session_activity_values()
}

#[test]
fn root_reports_its_own_active_turn_without_duplicate_phase_changes() {
    let (mut store, parent, parent_turn, _, _) = family();
    let activity = values(&store);
    assert_eq!(activity.get(&parent), Some(&true));

    store
        .finish_turn(&parent_turn, AgentTurnStatus::Completed, None, None, 2)
        .unwrap();
    let activity = values(&store);
    assert_eq!(activity.get(&parent), Some(&true));

    for child in store.children_of(&parent) {
        store
            .mark_delegation_start_failed(&child.id, "launch failed".into())
            .unwrap();
    }
    let activity = values(&store);
    assert_eq!(activity.get(&parent), Some(&false));
}

#[test]
fn root_stays_active_until_the_last_direct_child_ends() {
    let (mut store, parent, parent_turn, first, second) = family();
    store
        .finish_turn(&parent_turn, AgentTurnStatus::Completed, None, None, 2)
        .unwrap();

    let first_turn = initial_delegated_turn_id(&first);
    store
        .begin_turn(
            first_turn.clone(),
            &first,
            "model".into(),
            None,
            None,
            None,
            "first".into(),
            "first-event".into(),
            3,
        )
        .unwrap();
    store.mark_turn_running(&first_turn).unwrap();
    store
        .finish_turn(&first_turn, AgentTurnStatus::Completed, None, None, 4)
        .unwrap();

    let activity = values(&store);
    assert_eq!(activity.get(&first), Some(&false));
    assert_eq!(activity.get(&second), Some(&true));
    assert_eq!(activity.get(&parent), Some(&true));

    store
        .mark_delegation_start_failed(&second, "launch failed".into())
        .unwrap();
    let activity = values(&store);
    assert_eq!(activity.get(&second), Some(&false));
    assert_eq!(activity.get(&parent), Some(&false));
}

#[test]
fn failed_child_and_pending_followup_follow_committed_points() {
    let (mut store, parent, _, child, _) = family();
    assert_eq!(values(&store).get(&child), Some(&true));

    store
        .mark_delegation_start_failed(&child, "launch failed".into())
        .unwrap();
    assert_eq!(values(&store).get(&child), Some(&false));

    let parent_turn = TurnId::from("parent-turn".to_owned());
    store
        .admit_delegated_followup(&parent, &parent_turn, &child, "followup:first", "retry")
        .unwrap();
    assert_eq!(values(&store).get(&child), Some(&true));
    assert_eq!(values(&store).get(&parent), Some(&true));
}

#[test]
fn requested_stop_stays_active_until_the_child_turn_settles() {
    let (mut store, parent, parent_turn, child, other) = family();
    store
        .finish_turn(&parent_turn, AgentTurnStatus::Completed, None, None, 2)
        .unwrap();
    store
        .mark_delegation_start_failed(&other, "launch failed".into())
        .unwrap();
    let child_turn = initial_delegated_turn_id(&child);
    store
        .begin_turn(
            child_turn.clone(),
            &child,
            "model".into(),
            None,
            None,
            None,
            "first".into(),
            "first-event".into(),
            3,
        )
        .unwrap();
    store.mark_turn_running(&child_turn).unwrap();
    store.mark_turn_cancelling(&child_turn).unwrap();

    let activity = values(&store);
    assert_eq!(activity.get(&child), Some(&true));
    assert_eq!(activity.get(&parent), Some(&true));

    store
        .finish_turn(&child_turn, AgentTurnStatus::Interrupted, None, None, 4)
        .unwrap();
    let activity = values(&store);
    assert_eq!(activity.get(&child), Some(&false));
    assert_eq!(activity.get(&parent), Some(&false));
}

#[test]
fn unrelated_family_keeps_its_activity() {
    let (mut store, parent, parent_turn, first, second) = family();
    let other = store
        .open_global_session(
            &crate::ProjectId::from("project:activity".to_owned()),
            SessionSpace::Changes,
            "agent".into(),
            "other".into(),
        )
        .unwrap()
        .id;
    store
        .begin_turn(
            TurnId::from("other-turn".to_owned()),
            &other,
            "model".into(),
            None,
            None,
            None,
            "other".into(),
            "other-event".into(),
            5,
        )
        .unwrap();

    store
        .finish_turn(&parent_turn, AgentTurnStatus::Completed, None, None, 6)
        .unwrap();
    store
        .mark_delegation_start_failed(&first, "launch failed".into())
        .unwrap();
    store
        .mark_delegation_start_failed(&second, "launch failed".into())
        .unwrap();

    let activity = values(&store);
    assert_eq!(activity.get(&parent), Some(&false));
    assert_eq!(activity.get(&other), Some(&true));
}
