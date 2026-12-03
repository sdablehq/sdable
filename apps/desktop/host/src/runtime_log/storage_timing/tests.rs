#![cfg(test)]
use super::*;

#[test]
fn project_write_uses_only_bounded_metadata_and_observes_contention_or_failure() {
    let mut observation = WriteObservation {
        project_id: "p".into(),
        operation: "session.persist",
        queue_wait: Duration::from_millis(249),
        lease_hold: Duration::from_millis(249),
        attempts: 1,
        outcome: WriteOutcome::Committed,
    };
    assert!(project_write_observation(&observation).is_none());
    for field in 0..4 {
        let mut sample = observation.clone();
        match field {
            0 => sample.queue_wait = Duration::from_millis(250),
            1 => sample.lease_hold = Duration::from_millis(250),
            2 => sample.attempts = 2,
            _ => sample.outcome = WriteOutcome::CommitUnknown,
        }
        let data = project_write_observation(&sample).unwrap();
        assert_eq!(data.as_object().unwrap().len(), 6);
        assert_eq!(data["projectId"], "p");
        assert_eq!(data["operation"], "session.persist");
        assert_eq!(data["outcome"], sample.outcome.as_str());
    }
    observation.project_id = "other".into();
    observation.outcome = WriteOutcome::Closed;
    assert_eq!(
        project_write_observation(&observation).unwrap()["projectId"],
        "other"
    );
}

#[test]
fn storage_observations_are_thresholded_and_contain_only_bounded_metadata() {
    assert!(session_observation("p", Duration::from_millis(249), "committed", false).is_none());
    for (duration, busy) in [(250, false), (1, true)] {
        let data = session_observation(
            "p",
            Duration::from_millis(duration),
            "beginBusyExhausted",
            busy,
        )
        .unwrap();
        assert_eq!(data.as_object().unwrap().len(), 4);
        assert_eq!(data["projectId"], "p");
        assert_eq!(data["durationMs"], duration);
        assert_eq!(data["busy"], busy);
    }
    assert!(guard_observation("p", "session", Duration::from_millis(999)).is_none());
    let data = guard_observation("p", "authority", Duration::from_secs(1)).unwrap();
    assert_eq!(data.as_object().unwrap().len(), 3);
    assert_eq!(data["role"], "authority");
    assert_eq!(data["durationMs"], 1000);
}
