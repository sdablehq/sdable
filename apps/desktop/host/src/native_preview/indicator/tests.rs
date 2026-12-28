#![cfg(test)]
use super::*;

fn scope() -> Value {
    json!({"pid":42,"startedAt":"start","supervisorPid":43,"supervisorStartedAt":"parent","executablePath":"/fixture/app"})
}
fn observation() -> Value {
    let mut target = scope();
    target["windowId"] = json!(7);
    target["instanceKey"] = json!("attempt::desktop");
    target["observedAtMs"] = json!(1);
    json!({"targetObservation":target,"url":"tauri://pid/42/window/7","revision":1,"outputPath":"/fixture/observation.png"})
}

#[test]
fn observation_must_match_the_current_instance_and_process_generation() {
    let request = json!({"action":"computer"});
    let value = observation();
    assert_eq!(
        observed_target(&request, &value, &scope(), "attempt::desktop").unwrap(),
        Some(WindowTarget {
            pid: 42,
            window_id: 7
        })
    );
    assert!(observed_target(&request, &value, &scope(), "other::desktop").is_err());
    for key in [
        "pid",
        "startedAt",
        "supervisorPid",
        "supervisorStartedAt",
        "executablePath",
    ] {
        let mut stale = scope();
        stale[key] = json!("replaced");
        assert!(
            observed_target(&request, &value, &stale, "attempt::desktop").is_err(),
            "{key}"
        );
    }
    let mut wrong_window = value;
    wrong_window["targetObservation"]["windowId"] = json!(8);
    assert!(observed_target(&request, &wrong_window, &scope(), "attempt::desktop").is_err());
}

#[test]
fn only_successful_window_observations_select_a_new_panel_target() {
    let mut request = json!({"action":"nativeTool","arguments":{"name":"get_window_state","arguments":{"window_id":8}}});
    let success =
        json!({"structuredContent":{"window_id":8,"pid":42},"content":[],"isError":false});
    #[cfg(windows)]
    for other in [
        json!({"window_id":8}),
        json!({"pid":43,"window_id":8}),
        json!({"pid":42,"window_id":9}),
    ] {
        let mut stale = success.clone();
        stale["structuredContent"] = other;
        assert!(observed_target(&request, &stale, &scope(), "attempt::desktop").is_err());
    }
    assert_eq!(
        observed_target(&request, &success, &scope(), "attempt::desktop").unwrap(),
        Some(WindowTarget {
            pid: 42,
            window_id: 8
        })
    );
    let error = json!({"isError":true,"structuredContent":{"error":"stale reference"}});
    assert_eq!(
        observed_target(&request, &error, &scope(), "attempt::desktop").unwrap(),
        None
    );
    request["arguments"]["arguments"]["pid"] = json!(99);
    assert!(observed_target(&request, &success, &scope(), "attempt::desktop").is_err());
    request["arguments"]["name"] = json!("click");
    assert_eq!(
        observed_target(&request, &success, &scope(), "attempt::desktop").unwrap(),
        None
    );
}

#[cfg(unix)]
fn helper(root: &Path, reject: bool) -> std::path::PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let path = root.join("indicator");
    let script = format!(
        r#"#!/usr/bin/env python3
import json,sys,os
for line in sys.stdin:
    value=json.loads(line)
    with open({:?},'w') as f: json.dump(value,f)
    print(json.dumps({{'version':1,'ready':{},'windowId':value['target']['windowId'],'error':'fixture rejection'}}),flush=True)
"#,
        root.join("snapshot.json").to_str().unwrap(),
        if reject { "False" } else { "True" }
    );
    std::fs::write(&path, script).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path
}

#[test]
#[cfg(unix)]
fn private_helper_receives_host_title_and_drop_reaps_it() {
    let root = tempfile::tempdir().unwrap();
    let path = helper(root.path(), false);
    let name = "连接标识 🧪 \"quoted\"\nsecond line";
    let mut indicator = NativeIndicator::start(
        &path,
        WindowTarget {
            pid: 42,
            window_id: 7,
        },
        name,
        [51, 52],
        None,
    )
    .unwrap();
    let pid = indicator.child.as_ref().unwrap().id();
    let read = || {
        serde_json::from_slice::<Value>(&std::fs::read(root.path().join("snapshot.json")).unwrap())
            .unwrap()
    };
    assert_eq!(read()["changeName"], name);
    assert_eq!(read()["watchPids"], json!([51, 52]));
    indicator
        .observe(WindowTarget {
            pid: 42,
            window_id: 8,
        })
        .unwrap();
    assert_eq!(read()["target"]["windowId"], 8);
    assert!(
        indicator
            .observe(WindowTarget {
                pid: 99,
                window_id: 8
            })
            .is_err()
    );
    drop(indicator);
    assert_eq!(unsafe { libc::kill(pid as i32, 0) }, -1);
}

#[test]
#[cfg(unix)]
fn rejected_or_dead_helper_cannot_claim_a_live_connection() {
    let root = tempfile::tempdir().unwrap();
    let target = WindowTarget {
        pid: 42,
        window_id: 7,
    };
    let rejected = helper(root.path(), true);
    assert!(NativeIndicator::start(&rejected, target, "Change", [51, 52], None).is_err());
    let path = helper(root.path(), false);
    let mut indicator = NativeIndicator::start(&path, target, "Change", [51, 52], None).unwrap();
    indicator.child.as_mut().unwrap().kill().unwrap();
    indicator.child.as_mut().unwrap().wait().unwrap();
    assert!(
        indicator
            .ensure_alive()
            .unwrap_err()
            .as_error()
            .to_string()
            .contains("reconnect")
    );
    assert!(indicator.observe(target).is_err());
    assert!(
        NativeIndicator::start(
            &root.path().join("missing"),
            target,
            "Change",
            [51, 52],
            None
        )
        .is_err()
    );
}

#[test]
#[cfg(unix)]
fn invalid_helper_acknowledgement_retains_the_reader_cause_and_reaps_child() {
    use std::os::unix::fs::PermissionsExt;
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("invalid-indicator");
    let marker = root.path().join("pid");
    std::fs::write(&path, format!(
        "#!/bin/sh\necho $$ > {:?}\nIFS= read -r request\nprintf '\\377\\n'\nwhile IFS= read -r request; do :; done\n", marker,
    )).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    let error = NativeIndicator::start(
        &path,
        WindowTarget {
            pid: 42,
            window_id: 7,
        },
        "Host title",
        [51, 52],
        None,
    )
    .err()
    .expect("invalid reader result must reject the connection");
    assert_eq!(
        error.find_source::<std::io::Error>().unwrap().kind(),
        std::io::ErrorKind::InvalidData
    );
    let pid: i32 = std::fs::read_to_string(marker)
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    assert_eq!(
        unsafe { libc::kill(pid, 0) },
        -1,
        "failed reader must leave its Child with the existing reaper"
    );
}
