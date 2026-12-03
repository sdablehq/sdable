#![cfg(test)]
use super::*;
use std::{
    collections::BTreeMap,
    process::Command,
    sync::Mutex,
    thread,
    time::{Duration, Instant},
};

static FAILURES: Mutex<BTreeMap<i32, i32>> = Mutex::new(BTreeMap::new());

pub(crate) fn injected_error(pid: i32) -> Option<i32> {
    FAILURES.lock().unwrap().get(&pid).copied()
}

pub(crate) fn with_failure<T>(pid: i32, code: i32, run: impl FnOnce() -> T) -> T {
    struct Reset {
        pid: i32,
        previous: Option<i32>,
    }
    impl Drop for Reset {
        fn drop(&mut self) {
            let mut failures = FAILURES.lock().unwrap();
            if let Some(code) = self.previous {
                failures.insert(self.pid, code);
            } else {
                failures.remove(&self.pid);
            }
        }
    }
    let _reset = Reset {
        pid,
        previous: FAILURES.lock().unwrap().insert(pid, code),
    };
    run()
}

fn record() -> NativeObservation {
    NativeObservation {
        pid: 42,
        parent: 2,
        group: 42,
        status: libc::SRUN as i32,
        seconds: 123,
        micros: 456,
        read_size: 648,
        record_size: 648,
    }
}

#[test]
fn native_results_distinguish_absence_failure_and_invalid_success() {
    let member = decode(42, record(), 0).unwrap().unwrap();
    assert_eq!(
        (member.identity.seconds, member.identity.micros),
        (123, 456)
    );
    assert!(
        decode(42, NativeObservation::default(), 0)
            .unwrap()
            .is_none()
    );
    for code in [libc::EPERM, libc::ESRCH, libc::EIO] {
        let error = decode(42, record(), code).unwrap_err();
        assert_eq!(
            error
                .find_source::<std::io::Error>()
                .unwrap()
                .raw_os_error(),
            Some(code)
        );
    }
    let mut short = record();
    short.read_size -= 1;
    let error = decode(42, short, 0).unwrap_err();
    let source = error.find_source::<std::io::Error>().unwrap();
    assert_eq!(source.kind(), std::io::ErrorKind::InvalidData);
    assert_eq!(source.raw_os_error(), None);
    assert!(decode(43, record(), 0).is_err());
    let mut invalid_birth = record();
    invalid_birth.micros = 1_000_000;
    assert!(decode(42, invalid_birth, 0).is_err());
}

#[test]
fn native_observation_retains_zombie_creation_identity_until_reap() {
    use std::io::Write;
    let mut child = Command::new("/bin/sh")
        .args(["-c", "read gate; exit 0"])
        .stdin(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let pid = child.id() as i32;
    let running = observe(pid).unwrap().unwrap();
    child.stdin.take().unwrap().write_all(b"exit\n").unwrap();
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        let exited = observe(pid).unwrap().unwrap();
        assert_eq!(exited.identity, running.identity);
        if exited.status == libc::SZOMB {
            break;
        }
        assert!(Instant::now() < deadline);
        thread::sleep(Duration::from_millis(5));
    }
    assert!(child.wait().unwrap().success());
    assert!(observe(pid).unwrap().is_none());
}

#[test]
#[ignore = "requires an unprivileged macOS user and the system setuid ps executable"]
fn native_setuid_child_retains_readable_creation_identity() {
    use std::{mem, process::Stdio};
    assert_ne!(unsafe { libc::geteuid() }, 0);
    let columns = std::iter::repeat_n("command=", 32)
        .collect::<Vec<_>>()
        .join(",");
    let mut child = Command::new("/bin/ps")
        .args(["-A", "-o", &columns])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let pid = child.id() as i32;
    let deadline = Instant::now() + Duration::from_secs(2);
    let observed = loop {
        let mut short: libc::proc_bsdshortinfo = unsafe { mem::zeroed() };
        let size = mem::size_of_val(&short) as i32;
        let read = unsafe {
            libc::proc_pidinfo(
                pid,
                libc::PROC_PIDT_SHORTBSDINFO,
                1,
                (&mut short as *mut libc::proc_bsdshortinfo).cast(),
                size,
            )
        };
        if read == size && short.pbsi_uid == 0 && short.pbsi_status != libc::SZOMB {
            let observation = observe(pid);
            break observation.map(|member| (member.unwrap(), short.pbsi_uid, short.pbsi_ruid));
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            break Err("System setuid transition was not observed".into());
        }
        thread::sleep(Duration::from_millis(1));
    };
    let output = child.wait_with_output().unwrap();
    let (member, effective, real) = observed.unwrap();
    assert!(output.status.success());
    assert_eq!(real, unsafe { libc::getuid() });
    assert_ne!(effective, real);
    assert_ne!(member.status, libc::SZOMB);
    assert!(observe(pid).unwrap().is_none());
    println!(
        "{}",
        serde_json::json!({"case":"setuid-process-identity", "pid":pid,
        "effectiveUid":effective,"realUid":real,"birthSeconds":member.identity.seconds,
        "birthMicros":member.identity.micros,"reaped":true})
    );
}
