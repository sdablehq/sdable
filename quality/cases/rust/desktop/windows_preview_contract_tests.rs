#![cfg(test)]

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
    private: bool,
    mut check: impl FnMut(&process_supervisor::Group, Value) -> Value,
) -> usize {
    let node = std::env::var_os("SDABLE_TEST_NODE").unwrap();
    assert!(Path::new(&node).is_absolute());
    let mut cmd = Command::new(node);
    cmd.current_dir(repository_root())
        .args([script, "--host-check"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped());
    if private {
        cmd.arg("--private");
    }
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
    let count = fixture(
        "quality/fixtures/native/windows-cua.mjs",
        false,
        |job, body| {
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
        },
    );
    assert_eq!(count, 2);
}

#[test]
#[ignore = "requires a dedicated WSL Docker fixture"]
fn windows_isolated_web_job() {
    let mut ports = std::collections::BTreeSet::new();
    let count = fixture(
        "quality/fixtures/native/windows-isolated-web.mjs",
        false,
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
#[test]
#[ignore = "requires interactive Windows and staged CUA"]
fn windows_private_control() {
    use super::windows_runtime::{Revoke, Runtime};
    let count = fixture(
        "quality/fixtures/native/windows-cua.mjs",
        true,
        |job, body| {
            let pid = body["pid"].as_u64().unwrap() as u32;
            let root = Path::new(body["root"].as_str().unwrap());
            let output = Path::new(body["output"].as_str().unwrap());
            let node = std::env::var_os("SDABLE_TEST_NODE").unwrap();
            let scope=capabilities::bind_window(json!({"pid":pid,"startedAt":process_supervisor::live_birth(pid).unwrap().unwrap().to_string(),
            "supervisorPid":job.leader(),"supervisorStartedAt":job.leader_start().unwrap().to_string(),"executablePath":body["exe"]}),job).unwrap();
            assert_eq!(scope["windowId"], body["window_id"]);
            let manifest = capabilities::manifest(&scope, output).unwrap();
            let run_directory = root
                .join("runtime/attempts")
                .join(native_filesystem::run_component("attempt::preview"));
            let workspace = root.join("workspace");
            std::fs::create_dir_all(&workspace).unwrap();
            let resource = crate::resource_owner::ResourceScope {
                record_path: run_directory.join("resource-owner.json"),
                run_directory,
                workspace,
                project_id: "test".into(),
                attempt_id: "attempt".into(),
                service_id: "preview".into(),
                runtime_revision: 1,
                orchestration_directory: None,
                run_generation: Some(uuid::Uuid::new_v4().to_string()),
            };
            let ticket = crate::resource_owner::prepare(resource.clone()).unwrap();
            let revoke = Revoke::default();
            let lost = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
            let notify = lost.clone();
            revoke.on_loss(Box::new(move || {
                notify.store(true, std::sync::atomic::Ordering::Release)
            }));
            let (mut runtime, mut channel) = Runtime::start(
                &root.join("cua-driver.exe"),
                root,
                Path::new(&node),
                &manifest,
                &scope,
                &resource,
                revoke.clone(),
            )
            .unwrap();
            let denied = runtime.test_capture();
            let refused=channel.call(json!({"action":"call","name":"get_window_state","args":{
                "pid":body["siblingPid"],"window_id":body["sibling"],"include_screenshot":true,"screenshot_out_file":denied
            }})).unwrap();
            assert_eq!(refused["isError"], true);
            assert_eq!(
                refused["driverErrorCode"],
                "bounded_resource_outside_manifest"
            );
            assert!(!denied.exists());
            let (driver_pid, driver_start) = runtime.driver_generation();
            let worker_pid = channel.pid();
            let worker_start = process_supervisor::live_birth(worker_pid).unwrap().unwrap();
            let mut indicator = None;
            let mut call = |request| {
                runtime.call(
                    &mut channel,
                    &mut indicator,
                    root,
                    "Windows 控制测试",
                    job,
                    "attempt::preview",
                    request,
                )
            };
            let file = output.join(format!("observation-{}.png", scope["windowId"]));
            let observe = json!({"action":"computer","arguments":{"action":"screenshot","inputMode":"background","outputPath":file}});
            let result = call(observe.clone()).unwrap();
            assert!(result["imageWidth"].as_u64().unwrap() > 0);
            assert!(result["imageHeight"].as_u64().unwrap() > 0);
            let state = &result["nativeState"];
            let edit = state["elements"]
                .as_array()
                .unwrap()
                .iter()
                .find(|e| e["role"] == "Edit")
                .unwrap();
            let write = json!({"action":"nativeTool","arguments":{"name":"set_value","arguments":{"window_id":scope["windowId"],"snapshot_id":state["snapshot_id"],"element_token":edit["element_token"],"value":"sdable-probe"}}});
            assert_ne!(call(write.clone()).unwrap()["isError"], true);
            assert!(call(write).is_err());
            assert!(call(observe).is_err());
            let mut tree = json!({"action":"nativeTool","arguments":{"name":"get_window_state","arguments":{"window_id":body["sibling"],"include_screenshot":false}}});
            assert!(call(tree.clone()).is_err());
            tree["arguments"]["arguments"]["window_id"] = scope["windowId"].clone();
            let response = call(tree.clone()).unwrap();
            let state = &response["structuredContent"];
            assert_eq!(state["pid"], pid);
            let edit = state["elements"]
                .as_array()
                .unwrap()
                .iter()
                .find(|e| e["role"] == "Edit")
                .unwrap();
            let held = json!({"action":"nativeTool","arguments":{"name":"set_value","arguments":{"window_id":scope["windowId"],"snapshot_id":state["snapshot_id"],"element_token":edit["element_token"],"value":"sdable-hold"}}});
            let close = indicator.as_ref().unwrap().disconnect_for_test();
            let modal = body["kind"] == "modal";
            let pending = root.join(if modal {
                "modal.pending"
            } else {
                "main.pending"
            });
            let cancel = revoke.clone();
            let interrupted = std::thread::spawn(move || {
                let deadline = std::time::Instant::now() + Duration::from_secs(8);
                while !pending.is_file() {
                    assert!(
                        std::time::Instant::now() < deadline,
                        "UIA input never arrived"
                    );
                    std::thread::sleep(Duration::from_millis(10));
                }
                let at = std::time::Instant::now();
                if modal {
                    close().unwrap()
                } else {
                    cancel.cancel();
                }
                at
            });
            let mut call = |request| {
                runtime.call(
                    &mut channel,
                    &mut indicator,
                    root,
                    "Windows 控制测试",
                    job,
                    "attempt::preview",
                    request,
                )
            };
            let result = call(held);
            let ended = std::time::Instant::now();
            let at = interrupted.join().unwrap();
            assert!(at <= ended && ended.duration_since(at) < Duration::from_secs(3));
            assert!(result.is_err() && revoke.check().is_err());
            assert!(call(tree).is_err());
            assert!(file.is_file());
            let deadline = std::time::Instant::now() + Duration::from_secs(3);
            for (pid, start) in [(worker_pid, worker_start), (driver_pid, driver_start)] {
                while process_supervisor::live_birth(pid).unwrap() == Some(start) {
                    assert!(
                        std::time::Instant::now() < deadline,
                        "Revoked process still running"
                    );
                    std::thread::sleep(Duration::from_millis(15));
                }
            }
            assert_eq!(lost.load(std::sync::atomic::Ordering::Acquire), modal);
            drop(indicator);
            drop(channel);
            assert!(
                crate::resource_owner::close_helpers(
                    &resource,
                    crate::resource_owner::CloseMode::Explicit
                )
                .unwrap()
            );
            assert!(
                crate::resource_owner::stop(&ticket, crate::resource_owner::CloseMode::Explicit)
                    .unwrap()
            );
            json!({"file":file})
        },
    );
    assert_eq!(count, 2);
}
