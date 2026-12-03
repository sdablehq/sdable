#![cfg(test)]
use super::*;

#[test]
fn write_queue_saturation_returns_typed_backpressure_without_dropping_accepted_work() {
    let (_dir, path, mut db) = database();
    let tx = begin_write(&mut db, BeginWritePolicy::ORDINARY).unwrap();
    let service = service(&path).unwrap();
    let mut workers = Vec::new();
    for value in 1..=MAX_PENDING_WRITES {
        let path = path.clone();
        workers.push(std::thread::spawn(move || {
            let mut db = Connection::open(path).unwrap();
            let tx = begin_write(&mut db, BeginWritePolicy::ORDINARY).unwrap();
            tx.execute("INSERT INTO facts VALUES(?1)", [value as i64])
                .unwrap();
            tx.commit().unwrap();
        }));
        queued(&service, value);
    }
    let rejected_path = path.clone();
    let (reported, observed) = mpsc::channel();
    std::thread::spawn(move || {
        let mut rejected = Connection::open(rejected_path).unwrap();
        let error = begin_write(&mut rejected, BeginWritePolicy::ORDINARY).unwrap_err();
        reported.send(error).unwrap();
    });
    let error = observed.recv_timeout(Duration::from_secs(2)).unwrap();
    assert!(
        error
            .find_source::<WriteAdmissionError>()
            .is_some_and(|error| matches!(error, WriteAdmissionError::Saturated))
    );
    tx.commit().unwrap();
    for worker in workers {
        worker.join().unwrap();
    }
    let read =
        Connection::open_with_flags(&path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    assert_eq!(
        read.query_row("SELECT count(*) FROM facts", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        MAX_PENDING_WRITES as i64
    );
    close_project_storage(&path).unwrap();
}
