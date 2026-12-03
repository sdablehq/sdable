#![cfg(test)]
use super::*;

#[test]
fn preset_time_kind_survives_fast_and_slow_success_failure_and_cancel() {
    let cases = [
        (ActionKey::DefineChange, HistoryTimeKind::LongRunning),
        (ActionKey::AdmitEvidence, HistoryTimeKind::Instant),
    ];
    let outcomes = [
        (ActionStatus::Completed, HistoryResult::Succeeded),
        (ActionStatus::Failed, HistoryResult::Failed),
        (ActionStatus::Cancelled, HistoryResult::Cancelled),
    ];
    for (key, expected_kind) in cases {
        for (end, expected_duration) in [(11, 1), (10_000, 9_990)] {
            for (status, expected_result) in outcomes {
                let events = [
                    started(1, key, Some(10)),
                    settled(2, key, status, Some(end)),
                ];
                let nodes = project(&events);
                if key == ActionKey::AdmitEvidence && status == ActionStatus::Completed {
                    assert!(nodes.is_empty(), "normal detail action must not enter main");
                    continue;
                }
                assert_eq!(nodes.len(), 1, "{key:?} {status:?} end={end}");
                let node = &nodes[0];
                assert_eq!(node.time_kind, expected_kind);
                assert_eq!(node.result, expected_result);
                assert!(node.end_recorded);
                assert_eq!(node.end_at_ms, Some(end));
                assert_eq!(
                    node.duration_ms,
                    (expected_kind == HistoryTimeKind::LongRunning).then_some(expected_duration)
                );
            }
        }
    }
}

#[test]
fn missing_or_reversed_times_never_become_elapsed_time() {
    let cases = [
        (Some(100), Some(90), Some(90)),
        (None, Some(90), Some(90)),
        (Some(100), None, None),
    ];
    for (start, finish, expected_end) in cases {
        let events = [
            started(1, ActionKey::DefineChange, start),
            step(2, ActionStepStatus::Completed, start, finish),
            settled(3, ActionKey::DefineChange, ActionStatus::Failed, finish),
        ];
        let db = materialize(&events);
        let node = main(&db).pop().unwrap();
        let lines = step_page(&db, &node.id);
        assert_eq!(node.time_kind, HistoryTimeKind::LongRunning);
        assert!(node.end_recorded);
        assert_eq!(node.end_at_ms, expected_end);
        assert_eq!(node.duration_ms, None);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].time_kind, HistoryTimeKind::LongRunning);
        assert!(lines[0].end_recorded);
        assert_eq!(lines[0].end_at_ms, finish);
        assert_eq!(lines[0].duration_ms, None);
    }
    let incomplete = project(&[started(1, ActionKey::DefineChange, Some(100))]);
    assert_eq!(incomplete.len(), 1);
    assert_eq!(incomplete[0].time_kind, HistoryTimeKind::LongRunning);
    assert!(!incomplete[0].end_recorded);
    assert_eq!(incomplete[0].end_at_ms, None);
    assert_eq!(incomplete[0].duration_ms, None);
}

#[test]
fn repeated_step_key_uses_recorded_cycle_and_keeps_orphan_completion() {
    let events = [
        started(1, ActionKey::DefineChange, Some(1)),
        step(2, ActionStepStatus::Active, Some(10), None),
        step(3, ActionStepStatus::Completed, Some(10), Some(11)),
        step(4, ActionStepStatus::Active, Some(20), None),
        step(5, ActionStepStatus::Completed, Some(20), Some(23)),
        step(6, ActionStepStatus::Completed, None, Some(30)),
        settled(
            7,
            ActionKey::DefineChange,
            ActionStatus::Completed,
            Some(31),
        ),
    ];
    let db = materialize(&events);
    let node = main(&db).pop().unwrap();
    let lines = step_page(&db, &node.id);
    assert_eq!(lines.len(), 3);
    assert_eq!(
        lines.iter().map(|s| s.first_sequence).collect::<Vec<_>>(),
        vec![2, 4, 6]
    );
    assert_eq!(lines[0].duration_ms, Some(1));
    assert_eq!(lines[1].duration_ms, Some(3));
    assert!(lines[2].fragment);
    assert!(lines[2].end_recorded);
    assert_eq!(lines[2].end_at_ms, Some(30));
    assert_eq!(lines[2].duration_ms, None);
}
