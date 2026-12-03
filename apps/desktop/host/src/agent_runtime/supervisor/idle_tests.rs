#![cfg(test)]
use super::*;

#[test]
fn long_work_starts_idle_time_when_the_last_worker_finishes() {
    let mut window = RecentSessionWindow::default();
    window.begin_turn("long");
    window.sessions.get_mut("long").unwrap().last_touched =
        Instant::now() - RECENT_SESSION_TTL - Duration::from_secs(1);
    let finished = Instant::now();
    window.end_turn("long");
    assert!(window.sessions["long"].last_touched >= finished);
}

#[test]
fn selecting_expired_resources_does_not_remove_their_runtime_ownership() {
    let mut window = RecentSessionWindow::default();
    window.begin_turn("expired");
    window.end_turn("expired");
    window.sessions.get_mut("expired").unwrap().last_touched = Instant::now() - RECENT_SESSION_TTL;
    assert_eq!(
        window
            .candidates(&BTreeMap::from([("expired".into(), None)]), Instant::now())
            .len(),
        1
    );
    assert!(window.sessions.contains_key("expired"));
}

#[test]
fn only_eligible_idle_resources_count_toward_capacity() {
    let mut window = RecentSessionWindow::default();
    let mut eligible = BTreeMap::new();
    for index in 0..14 {
        let id = format!("session-{index:02}");
        window.begin_turn(&id);
        window.end_turn(&id);
        if index < 12 {
            eligible.insert(id, None);
        }
    }
    window.begin_turn("session-00");
    let candidates = window.candidates(&eligible, Instant::now());
    assert_eq!(
        candidates
            .iter()
            .map(|item| item.0.as_str())
            .collect::<Vec<_>>(),
        vec!["session-01"]
    );
    assert_eq!(window.sessions.len(), 14);
}

#[test]
fn tool_completion_and_new_use_invalidate_old_idle_selection() {
    let mut window = RecentSessionWindow::default();
    window.begin_turn("tools");
    window.end_turn("tools");
    let old = Instant::now() - RECENT_SESSION_TTL;
    window.sessions.get_mut("tools").unwrap().last_touched = old;
    let ended = Instant::now();
    assert!(
        window
            .candidates(&BTreeMap::from([("tools".into(), Some(ended))]), ended)
            .is_empty()
    );
    window.begin_turn("tools");
    assert!(!window.is_idle_at("tools", old));
    window.end_turn("tools");
    assert!(!window.is_idle_at("tools", old));
}
