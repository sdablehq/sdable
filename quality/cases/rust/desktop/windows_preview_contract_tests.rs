//! Opt-in Windows acceptance. Exercise the actual Host and Job
//! policy. The fixture has no production service ticket or user workspace.
use super::{acceptance_resources::repository_root, capabilities};
use process_supervisor::{Launch, spawn};
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Write},
    path::Path,
    process::{Command, Stdio},
    time::Duration,
};

fn fixture(
    script: &str,
    mut check: impl FnMut(&process_supervisor::Group, Value) -> Value,
) -> usize {
    let node = std::env::var_os("SDABLE_TEST_NODE").unwrap();
    assert!(Path::new(&node).is_absolute());
    let mut cmd = Command::new(node);
    cmd.current_dir(repository_root())
        .args([script, "--host-check"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped());
    let Launch::Started(mut child, group) = spawn(&mut cmd).unwrap() else {
        panic!("fixture failed")
    };
    let (tx, rx) = std::sync::mpsc::channel();
    let out = child.stdout.take().unwrap();
    let reader = std::thread::spawn(move || {
        for line in BufReader::new(out).lines() {
            if tx.send(line.unwrap()).is_err() {
                break;
            }
        }
    });
    let mut count = 0;
    loop {
        match rx.recv_timeout(Duration::from_secs(75)) {
            Ok(line) => {
                let body: Value = serde_json::from_str(&line).unwrap();
                let reply = check(&group, body);
                writeln!(child.stdin.as_mut().unwrap(), "{reply}").unwrap();
                count += 1;
            }
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
            Err(e) => panic!("fixture timeout: {e}"),
        }
    }
    drop(child.stdin.take());
    reader.join().unwrap();
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    loop {
        if let Some(exit) = child.try_wait().unwrap() {
            assert!(exit.success());
            break;
        }
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(50));
    }
    count
}

#[test]
#[ignore = "requires interactive Windows and staged CUA"]
fn windows_cua_window_grants() {
    let mut previous = None;
    let count = fixture("quality/fixtures/native/windows-cua.mjs", |job, body| {
        let pid = u32::try_from(body["pid"].as_u64().unwrap()).unwrap();
        let birth = process_supervisor::live_birth(pid).unwrap().unwrap();
        let scope=capabilities::bind_window(json!({
            "pid":pid,"startedAt":birth.to_string(),"supervisorStartedAt":job.leader_start().unwrap().to_string(),
            "executablePath":body["exe"]
        }),job).unwrap();
        assert_eq!(scope["windowId"], body["window_id"]);
        if let Some((old_pid, old_birth, hwnd)) = previous {
            assert_eq!((pid, birth), (old_pid, old_birth));
            assert!(job.verify_input_window(pid, birth, hwnd).is_err());
        }
        previous = Some((pid, birth, scope["windowId"].as_u64().unwrap() as u32));
        capabilities::manifest(&scope, Path::new(body["output"].as_str().unwrap())).unwrap()
    });
    assert_eq!(count, 2);
}

#[test]
#[ignore = "requires a dedicated WSL Docker fixture"]
fn windows_isolated_web_job() {
    let mut ports = std::collections::BTreeSet::new();
    let count = fixture(
        "quality/fixtures/native/windows-isolated-web.mjs",
        |job, body| {
            let port = u16::try_from(body["port"].as_u64().unwrap()).unwrap();
            let (pid, created, image) = job.listener_image(port).unwrap().unwrap();
            assert_ne!(pid, job.leader());
            assert_eq!(process_supervisor::live_birth(pid).unwrap(), Some(created));
            assert_eq!(
                image.canonicalize().unwrap(),
                Path::new(&std::env::var_os("SDABLE_TEST_NODE").unwrap())
                    .canonicalize()
                    .unwrap()
            );
            ports.insert(port);
            json!({"pid":pid, "port":port, "started":created.to_string(),"executablePath":image})
        },
    );
    assert!(count >= 4 && ports.len() >= 2);
}
