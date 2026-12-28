#![cfg(test)]
use super::*;
use serde_json::json;
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    thread,
    time::{Duration, Instant},
};

struct Fixture {
    sessions: NativeSessions,
    root: tempfile::TempDir,
    binding: AttemptServiceBinding,
    scope: Value,
    resource_scope: ResourceScope,
}

impl Fixture {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let native = root.path().join("preview-tauri");
        fs::create_dir(&native).unwrap();
        let driver = format!(
            r#"#!/usr/bin/env python3
import os,socket,sys
with open({:?},'a') as f: f.write(str(os.getpid())+'\n')
s=socket.socket(socket.AF_UNIX)
s.bind(sys.argv[sys.argv.index('--socket')+1]);s.listen()
sys.stdin.buffer.read()
"#,
            root.path().join("driver-pids").to_str().unwrap()
        );
        executable(&root.path().join("cua-driver"), &driver);
        fs::write(
            native.join("worker.mjs"),
            r#"import fs from 'node:fs';
import path from 'node:path';
import {fileURLToPath} from 'node:url';
import readline from 'node:readline';
const root=path.dirname(path.dirname(fileURLToPath(import.meta.url)));
fs.appendFileSync(path.join(root,'worker-pids'),String(process.pid)+'\n');
for await(const line of readline.createInterface({input:process.stdin})) {
  const request=JSON.parse(line);
  fs.appendFileSync(path.join(root,'worker-calls'),JSON.stringify({pid:process.pid,request})+'\n');
  const response=JSON.parse(fs.readFileSync(path.join(root,'response.json'),'utf8'));
  console.log(JSON.stringify(response));
  if(response.fatal) break;
}
"#,
        )
        .unwrap();
        executable(
            &native.join("preview-agent-indicator"),
            &format!(
                r#"#!/usr/bin/env python3
import json,os,sys
root={:?}
with open(os.path.join(root,'helper-pids'),'a') as f: f.write(str(os.getpid())+'\n')
for line in sys.stdin:
    value=json.loads(line)
    with open(os.path.join(root,'helper-snapshots'),'a') as f: f.write(json.dumps({{'pid':os.getpid(),'snapshot':value}})+'\n')
    if os.path.exists(os.path.join(root,'exit-helper')): sys.exit(7)
    ready=not os.path.exists(os.path.join(root,'reject-helper'))
    print(json.dumps({{'version':1,'ready':ready,'windowId':value['target']['windowId'],'error':'fixture rejected target'}}),flush=True)
"#,
                root.path().to_str().unwrap()
            ),
        );
        let binding = crate::preview_provider::tests::binding(root.path(), "indicator-session");
        let resource_scope = super::tests::prepared_scope(root.path(), &binding);
        Self {
            sessions: NativeSessions::default(),
            root,
            binding,
            resource_scope,
            scope: json!({
                "pid":42,"startedAt":"generation-one","supervisorPid":43,
                "supervisorStartedAt":"supervisor-one","executablePath":"/fixture/preview"
            }),
        }
    }

    fn key(&self) -> String {
        format!(
            "{}::{}",
            self.binding.attempt_id.as_str(),
            self.binding.service_id
        )
    }

    fn guard(&self) -> ServiceUseGuard {
        crate::preview_bundle::PreviewBundleRegistry::from_configuration(
            self.root.path().join("bundles"),
            crate::application_configuration::test_preview_configuration(),
        )
        .service_guard(false)
        .unwrap()
    }

    fn authorize(&self, lease: &str, title: &str) {
        self.sessions
            .authorize(
                crate::base_component::cua::Driver::fixture(self.root.path().join("cua-driver")),
                self.root.path(),
                Path::new("node"),
                &self.binding,
                &self.resource_scope,
                crate::native_preview::ConnectionApproval::fixture(
                    lease,
                    &self.scope,
                    &json!({"version":3}),
                    title,
                ),
                self.guard(),
            )
            .unwrap();
    }

    fn call(
        &self,
        lease: &str,
        action: &str,
        mut arguments: Value,
        response: Value,
    ) -> Result<Value, sdable_core::error::ErrorInput> {
        fs::write(
            self.root.path().join("response.json"),
            serde_json::to_vec(&response).unwrap(),
        )
        .unwrap();
        arguments["controlLease"] = json!(lease);
        self.sessions.call(
            self.root.path(),
            Path::new("node"),
            &self.binding,
            &self.resource_scope,
            json!({"protocolVersion":1,"bundleId":"tauri","action":action,"arguments":arguments}),
            self.guard(),
        )
    }

    fn observation(&self, window_id: u32) -> Value {
        let mut target = self.scope.clone();
        target["windowId"] = json!(window_id);
        target["instanceKey"] = json!(self.key());
        target["observedAtMs"] = json!(1);
        json!({"targetObservation":target,"url":format!("tauri://pid/42/window/{window_id}"),
            "revision":1,"outputPath":"/fixture/observation.png"})
    }

    fn observe(&self, lease: &str) -> Value {
        self.call(
            lease,
            "computer",
            json!({"action":"screenshot"}),
            json!({"protocolVersion":1,"result":self.observation(7)}),
        )
        .unwrap()
    }

    fn records(&self, name: &str) -> Vec<Value> {
        fs::read_to_string(self.root.path().join(name))
            .unwrap_or_default()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    fn pids(&self, name: &str) -> Vec<i32> {
        fs::read_to_string(self.root.path().join(name))
            .unwrap_or_default()
            .lines()
            .map(|line| line.parse().unwrap())
            .collect()
    }

    fn all_pids(&self) -> Vec<i32> {
        ["helper-pids", "worker-pids", "driver-pids"]
            .into_iter()
            .flat_map(|name| self.pids(name))
            .collect()
    }

    fn session_is_empty(&self) -> bool {
        self.sessions
            .0
            .lock()
            .unwrap()
            .get(&self.key())
            .is_none_or(|slot| slot.lock().unwrap().is_none())
    }

    fn wait_for_helper_exit(&self) {
        let slot = self
            .sessions
            .0
            .lock()
            .unwrap()
            .get(&self.key())
            .unwrap()
            .clone();
        let deadline = Instant::now() + Duration::from_secs(2);
        while Instant::now() < deadline {
            let mut session = slot.lock().unwrap();
            if session
                .as_mut()
                .unwrap()
                .indicator
                .as_mut()
                .unwrap()
                .ensure_alive()
                .is_err()
            {
                return;
            }
            drop(session);
            thread::sleep(Duration::from_millis(10));
        }
        panic!("The killed fixture helper did not exit");
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        self.sessions.clear();
    }
}

fn executable(path: &Path, source: &str) {
    fs::write(path, source).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

fn assert_reaped(pids: &[i32]) {
    for pid in pids {
        assert_eq!(
            unsafe { libc::kill(*pid, 0) },
            -1,
            "owned fixture process {pid} must be reaped"
        );
    }
}

fn native_result() -> Value {
    json!({"content":[{"type":"text","text":"confirmed original result"}],
        "structuredContent":{"effect":"confirmed"},"isError":false})
}

#[test]
fn confirmed_observation_starts_one_helper_with_host_title_and_reuses_it_while_connected() {
    let fixture = Fixture::new();
    let title = "真实 Change 🧪 \"quoted\"\nHost title";
    fixture.authorize("lease-a", title);
    assert!(
        fixture.pids("helper-pids").is_empty(),
        "authorization alone is not a connected observation"
    );
    fixture
        .call(
            "lease-a",
            "computer",
            json!({"action":"screenshot","changeName":"Agent spoof","nativeScope":{"pid":99}}),
            json!({"protocolVersion":1,"result":fixture.observation(7)}),
        )
        .unwrap();
    let first = fixture.records("helper-snapshots");
    assert_eq!(first.len(), 1);
    assert_eq!(first[0]["snapshot"]["changeName"], title);
    assert_eq!(
        first[0]["snapshot"]["target"],
        json!({"pid":42,"windowId":7})
    );
    assert_eq!(
        first[0]["snapshot"]["watchPids"],
        json!([
            fixture.pids("driver-pids")[0],
            fixture.pids("worker-pids")[0]
        ])
    );
    assert_eq!(
        fixture.records("worker-calls")[0]["request"]["arguments"]["nativeScope"],
        fixture.scope
    );
    let helper_pid = fixture.pids("helper-pids")[0];
    thread::sleep(Duration::from_millis(40));
    assert_eq!(
        unsafe { libc::kill(helper_pid, 0) },
        0,
        "idle connection retains its projection process"
    );
    assert_eq!(fixture.records("helper-snapshots").len(), 1);
    let original = native_result();
    assert_eq!(
        fixture
            .call(
                "lease-a",
                "nativeTool",
                json!({"name":"click","arguments":{"window_id":7,"x":1,"y":2}}),
                json!({"protocolVersion":1,"result":original})
            )
            .unwrap(),
        original
    );
    assert_eq!(
        fixture.records("helper-snapshots").len(),
        1,
        "input must not synthesize a new observed target"
    );
    let rejected = json!({"isError":true,"content":[{"type":"text","text":"window reference rejected"}],"structuredContent":{"error":"stale"}});
    assert_eq!(
        fixture
            .call(
                "lease-a",
                "nativeTool",
                json!({"name":"get_window_state","arguments":{"window_id":8}}),
                json!({"protocolVersion":1,"result":rejected})
            )
            .unwrap(),
        rejected
    );
    assert_eq!(
        fixture.records("helper-snapshots").len(),
        1,
        "a rejected observation cannot move the indicator"
    );
    for (name, window) in [("get_window_state", 8), ("verify_state", 7)] {
        fixture.call("lease-a", "nativeTool", json!({"name":name,"arguments":{"window_id":window}}),
            json!({"protocolVersion":1,"result":{"structuredContent":{"window_id":window},"content":[],"isError":false}})).unwrap();
        let latest = fixture.records("helper-snapshots").pop().unwrap();
        assert_eq!(latest["pid"], helper_pid);
        assert_eq!(latest["snapshot"]["target"]["windowId"], window);
        assert_eq!(latest["snapshot"]["changeName"], title);
    }
    assert_eq!(fixture.pids("helper-pids"), vec![helper_pid]);
    assert_eq!(fixture.pids("worker-pids").len(), 1);
    let pids = fixture.all_pids();
    fixture.sessions.stop(&fixture.key());
    assert_reaped(&pids);
}

#[test]
fn invalid_first_observation_never_starts_a_helper_and_reaps_the_session() {
    for invalid in ["process", "generation", "instance", "url"] {
        let fixture = Fixture::new();
        fixture.authorize("lease-a", "Host title");
        let mut observation = fixture.observation(7);
        match invalid {
            "process" => {
                observation["targetObservation"]["pid"] = json!(99);
                observation["url"] = json!("tauri://pid/99/window/7");
            }
            "generation" => observation["targetObservation"]["startedAt"] = json!("restarted"),
            "instance" => {
                observation["targetObservation"]["instanceKey"] = json!("another::instance")
            }
            "url" => observation["url"] = json!("tauri://pid/42/window/999"),
            _ => unreachable!(),
        }
        assert!(
            fixture
                .call(
                    "lease-a",
                    "computer",
                    json!({"action":"screenshot"}),
                    json!({"protocolVersion":1,"result":observation})
                )
                .is_err(),
            "{invalid}"
        );
        assert!(fixture.pids("helper-pids").is_empty());
        assert!(fixture.session_is_empty());
        assert_reaped(&fixture.all_pids());
        assert!(
            fixture
                .call(
                    "lease-a",
                    "nativeTool",
                    json!({"name":"click"}),
                    json!({"protocolVersion":1,"result":native_result()})
                )
                .unwrap_err()
                .as_error()
                .to_string()
                .contains("no approved live session")
        );
        assert_eq!(fixture.records("worker-calls").len(), 1);
    }
}

#[test]
fn unavailable_or_rejected_helper_fails_the_first_observation_and_reaps_every_child() {
    for mode in ["missing", "reject-helper", "exit-helper"] {
        let fixture = Fixture::new();
        if mode == "missing" {
            fs::remove_file(
                fixture
                    .root
                    .path()
                    .join("preview-tauri/preview-agent-indicator"),
            )
            .unwrap();
        } else {
            fs::write(fixture.root.path().join(mode), "1").unwrap();
        }
        fixture.authorize("lease-a", "Host title");
        assert!(
            fixture
                .call(
                    "lease-a",
                    "computer",
                    json!({"action":"screenshot"}),
                    json!({"protocolVersion":1,"result":fixture.observation(7)})
                )
                .is_err(),
            "{mode}"
        );
        assert!(fixture.session_is_empty());
        assert_reaped(&fixture.all_pids());
        assert!(
            fixture
                .call(
                    "lease-a",
                    "nativeTool",
                    json!({"name":"click"}),
                    json!({"protocolVersion":1,"result":native_result()})
                )
                .is_err()
        );
        assert_eq!(fixture.records("worker-calls").len(), 1);
    }
}

#[test]
fn replacement_disconnect_and_reconnect_do_not_leave_the_old_projection_alive() {
    let fixture = Fixture::new();
    fixture.authorize("lease-a", "First Host title");
    fixture.observe("lease-a");
    let first_pids = fixture.all_pids();
    fixture.authorize("lease-b", "Second Host title");
    assert_reaped(&first_pids);
    assert_eq!(
        fixture.pids("helper-pids").len(),
        1,
        "replacement authorization still needs an observation"
    );
    fixture.observe("lease-b");
    let helpers = fixture.pids("helper-pids");
    assert_eq!(helpers.len(), 2);
    assert_ne!(helpers[0], helpers[1]);
    assert_eq!(
        fixture.records("helper-snapshots").last().unwrap()["snapshot"]["changeName"],
        "Second Host title"
    );
    fixture.sessions.stop(&fixture.key());
    assert_reaped(&fixture.all_pids());
    let before = fixture.records("worker-calls").len();
    assert!(
        fixture
            .call(
                "lease-b",
                "nativeTool",
                json!({"name":"click"}),
                json!({"protocolVersion":1,"result":native_result()})
            )
            .is_err()
    );
    assert_eq!(fixture.records("worker-calls").len(), before);
    fixture.authorize("lease-c", "Recovered Host title");
    fixture.observe("lease-c");
    assert_eq!(fixture.pids("helper-pids").len(), 3);
}

#[test]
fn channel_failure_removes_the_projection_and_reconnect_uses_fresh_children() {
    let fixture = Fixture::new();
    fixture.authorize("lease-a", "Host title");
    fixture.observe("lease-a");
    let first_pids = fixture.all_pids();
    assert!(
        fixture
            .call(
                "lease-a",
                "nativeTool",
                json!({"name":"click"}),
                json!({"protocolVersion":1,"error":"fixture transport lost","fatal":true,"diagnostics":{"name":"Error","message":"fixture transport lost","causes":[{"name":"Error","message":"original worker cause","code":"EIO"}]}})
            )
            .unwrap_err()
            .as_error().to_string()
            .contains("not replayed")
    );
    assert!(fixture.session_is_empty());
    assert_reaped(&first_pids);
    let before = fixture.records("worker-calls").len();
    assert!(
        fixture
            .call(
                "lease-a",
                "nativeTool",
                json!({"name":"click"}),
                json!({"protocolVersion":1,"result":native_result()})
            )
            .is_err()
    );
    assert_eq!(fixture.records("worker-calls").len(), before);
    fixture.authorize("lease-b", "Recovered Host title");
    fixture.observe("lease-b");
    assert_eq!(fixture.pids("helper-pids").len(), 2);
}

#[test]
fn dead_helper_prevents_the_next_input_from_reaching_the_worker() {
    let fixture = Fixture::new();
    fixture.authorize("lease-a", "Host title");
    fixture.observe("lease-a");
    let pids = fixture.all_pids();
    let helper = fixture.pids("helper-pids")[0];
    assert_eq!(unsafe { libc::kill(helper, libc::SIGKILL) }, 0);
    fixture.wait_for_helper_exit();
    let before = fixture.records("worker-calls").len();
    let error = fixture
        .call(
            "lease-a",
            "nativeTool",
            json!({"name":"click"}),
            json!({"protocolVersion":1,"result":native_result()}),
        )
        .unwrap_err();
    assert!(
        error.as_error().to_string().contains("reconnect"),
        "{error}",
        error = error.as_error()
    );
    assert_eq!(
        fixture.records("worker-calls").len(),
        before,
        "dead projection must fail before sending input"
    );
    assert!(fixture.session_is_empty());
    assert_reaped(&pids);
    fixture.authorize("lease-b", "Recovered Host title");
    fixture.observe("lease-b");
    assert_eq!(fixture.pids("helper-pids").len(), 2);
}

#[test]
fn stale_owner_cleanup_and_calls_cannot_remove_a_new_connections_indicator() {
    let fixture = Fixture::new();
    fixture.authorize("lease-a", "Old Host title");
    fixture.observe("lease-a");
    fixture.authorize("lease-b", "Current Host title");
    fixture.observe("lease-b");
    let current_helper = *fixture.pids("helper-pids").last().unwrap();
    let current_worker = *fixture.pids("worker-pids").last().unwrap();
    let before = fixture.records("worker-calls").len();

    let _ = fixture.sessions.stop_owned(&fixture.key(), "lease-a");
    assert_eq!(unsafe { libc::kill(current_helper, 0) }, 0);
    assert!(!fixture.session_is_empty());
    assert!(
        fixture
            .call(
                "lease-a",
                "nativeTool",
                json!({"name":"click"}),
                json!({"protocolVersion":1,"result":native_result()})
            )
            .is_err()
    );
    assert_eq!(fixture.records("worker-calls").len(), before);
    assert!(!fixture.session_is_empty());

    let mut stale_binding = fixture.binding.clone();
    stale_binding.runtime_revision += 1;
    assert!(fixture.sessions.call(
        fixture.root.path(), Path::new("node"), &stale_binding, &fixture.resource_scope,
        json!({"action":"nativeTool","arguments":{"controlLease":"lease-b","name":"click"}}),
        fixture.guard(),
    ).is_err());
    assert_eq!(fixture.records("worker-calls").len(), before);
    assert!(!fixture.session_is_empty());
    assert_eq!(unsafe { libc::kill(current_helper, 0) }, 0);
    assert_eq!(unsafe { libc::kill(current_worker, 0) }, 0);
    fixture.observe("lease-b");
    assert_eq!(fixture.pids("helper-pids").len(), 2);
    assert_eq!(
        fixture.records("helper-snapshots").last().unwrap()["snapshot"]["changeName"],
        "Current Host title"
    );
    let _ = fixture.sessions.stop_owned(&fixture.key(), "lease-b");
    assert!(fixture.session_is_empty());
    assert_reaped(&fixture.all_pids());
}
