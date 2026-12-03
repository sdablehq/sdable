#![cfg(test)]
use super::*;
use std::{
    io,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

fn finish(drain: &mut Drain) {
    let until = Instant::now() + Duration::from_secs(2);
    while !drain.poll() {
        assert!(Instant::now() < until);
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn pipe_success_and_unwind_have_retained_results() {
    let root = tempfile::tempdir().unwrap();
    let mut successful = Drain::start(
        io::Cursor::new(b"real pipe output"),
        root.path().join("success.log"),
        json!({"attemptId":"fixture"}),
    );
    finish(&mut successful);
    assert!(successful.failure().is_none());
    assert_eq!(
        fs::read(root.path().join("success.log")).unwrap(),
        b"real pipe output"
    );
    struct Panicking;
    impl Read for Panicking {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            panic!("injected pipe reader panic")
        }
    }
    let mut failed = Drain::start(
        Panicking,
        root.path().join("panic.log"),
        json!({"attemptId":"fixture", "source":"stdout"}),
    );
    finish(&mut failed);
    let failure = failed.failure().unwrap();
    let identity = failure.error_id().unwrap().to_owned();
    assert_eq!(
        failure.code,
        ErrorScope::named("hostTaskPanicked").descriptor().code
    );
    assert_eq!(failure.context["reader"]["attemptId"], "fixture");
    assert!(failed.poll());
    assert_eq!(
        failed.failure().unwrap().error_id(),
        Some(identity.as_str())
    );
}

#[test]
fn unavailable_log_keeps_consuming_the_pipe_and_retains_io_error() {
    struct Counting {
        remaining: usize,
        consumed: Arc<AtomicUsize>,
    }
    impl Read for Counting {
        fn read(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
            let count = self.remaining.min(bytes.len());
            bytes[..count].fill(b'x');
            self.remaining -= count;
            self.consumed.fetch_add(count, Ordering::Relaxed);
            Ok(count)
        }
    }
    let root = tempfile::tempdir().unwrap();
    let count = Arc::new(AtomicUsize::new(0));
    let mut reader = Drain::start(
        Counting {
            remaining: 32 * 1024,
            consumed: Arc::clone(&count),
        },
        root.path().join("missing/output.log"),
        json!({"source":"stderr"}),
    );
    finish(&mut reader);
    assert_eq!(count.load(Ordering::Relaxed), 32 * 1024);
    assert_eq!(reader.failure().unwrap().context["stage"], "create");
    assert_eq!(
        reader.failure().unwrap().code,
        ErrorScope::named("previewResourceManagementFailed")
            .descriptor()
            .code
    );
}

#[test]
fn reader_diagnostic_is_available_before_pipe_eof() {
    struct Pending { release: std::sync::mpsc::Receiver<()>, entered: std::sync::mpsc::Sender<()> }
    impl Read for Pending {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            self.entered.send(()).unwrap();
            self.release.recv().unwrap();
            Ok(0)
        }
    }
    let root = tempfile::tempdir().unwrap();
    let (release, waiting) = std::sync::mpsc::channel();
    let (entered, started) = std::sync::mpsc::channel();
    let mut reader = Drain::start(
        Pending { release: waiting, entered },
        root.path().join("missing/output.log"),
        json!({"attemptId":"pending-fixture"}),
    );
    let _ = started.recv_timeout(Duration::from_secs(2));
    let observed = reader.failure();
    let pending = !reader.poll();
    release.send(()).unwrap();
    finish(&mut reader);
    let observed = observed.expect("IO failure must be visible while Provider output remains open");
    assert!(pending);
    assert_eq!(observed.error_id(), reader.failure().unwrap().error_id());
}
