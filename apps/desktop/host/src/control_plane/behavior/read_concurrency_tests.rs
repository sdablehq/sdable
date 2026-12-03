#![cfg(test)]
use super::*;
use std::{
    sync::{Arc, mpsc},
    time::{Duration, Instant},
};

#[test]
fn effective_reads_continue_while_a_project_principle_write_is_queued() {
    let (_directory, controller, first, second) = tests::fixture();
    let original = controller
        .create_principle(
            &first,
            "project",
            PrincipleApplication::Base,
            "Original".into(),
            "committed".into(),
        )
        .unwrap();
    let mut authority = sdable_core::authority_storage::AuthorityRepository::open_project(
        &controller.project_path(&first).unwrap(),
        &first,
    )
    .unwrap();
    let transaction = authority.begin_project(&first, &[], &[]).unwrap();
    let controller = Arc::new(controller);
    let writer_owner = controller.clone();
    let writer_project = first.clone();
    let writer = std::thread::spawn(move || {
        writer_owner.create_principle(
            &writer_project,
            "project",
            PrincipleApplication::Base,
            "Queued".into(),
            "new".into(),
        )
    });
    let deadline = Instant::now() + Duration::from_secs(2);
    while controller.operation.try_lock().is_ok() {
        assert!(
            Instant::now() < deadline,
            "principle mutation did not start"
        );
        std::thread::yield_now();
    }
    let reader_owner = controller.clone();
    let reader_project = first.clone();
    let reader_other = second.clone();
    let (sent, received) = mpsc::channel();
    let reader = std::thread::spawn(move || {
        sent.send((
            reader_owner.snapshot(&reader_project),
            reader_owner.snapshot(&reader_other),
        ))
        .unwrap();
    });
    let observed = received.recv_timeout(Duration::from_secs(2));
    transaction.commit().unwrap();
    writer.join().unwrap().unwrap();
    reader.join().unwrap();
    let (first_view, second_view) = observed.expect("effective read waited for the write queue");
    let first_view = first_view.unwrap();
    assert_eq!(first_view.records().len(), 1);
    assert_eq!(first_view.records()[0].key, original.key);
    assert!(second_view.unwrap().records().is_empty());
    assert_eq!(controller.snapshot(&first).unwrap().records().len(), 2);
}
