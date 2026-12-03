#![cfg(test)]
use super::*;

#[test]
fn reader_result_survives_a_dropped_observer_and_is_consumed_by_owner() {
    let owner = Arc::new(ProcessWorkers::new(
        "reader fixture",
        "worker-observer-left",
    ));
    let (started, began) = mpsc::channel();
    let (release, wait) = mpsc::channel();
    let (settled, observed) = mpsc::channel();
    owner
        .start(
            "acpReaderProbe",
            true,
            move || {
                started.send(()).unwrap();
                wait.recv().unwrap();
                panic!("reader failed after observer left")
            },
            move |failure| {
                let failure = failure.expect("panic must reach original owner");
                settled
                    .send(failure.error_id().unwrap().to_owned())
                    .unwrap();
            },
        )
        .unwrap();
    began.recv_timeout(Duration::from_secs(2)).unwrap();
    assert!(!owner.readers_complete());
    drop(began);
    release.send(()).unwrap();
    assert!(
        !observed
            .recv_timeout(Duration::from_secs(2))
            .unwrap()
            .is_empty()
    );
    assert!(owner.wait_readers_until(Instant::now() + Duration::from_secs(2)));
}
