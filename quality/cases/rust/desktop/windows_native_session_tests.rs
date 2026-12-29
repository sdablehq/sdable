#![cfg(test)]

use super::*;
use crate::native_preview::capabilities;
use crate::resource_owner::{self, CloseMode};
use serde_json::json;
use std::{fs, path::PathBuf, sync::mpsc, thread};

struct Owned(ResourceScope);
impl Drop for Owned {
    fn drop(&mut self) {
        let helpers = resource_owner::close_helpers(&self.0, CloseMode::Explicit);
        let stopped = resource_owner::stop(&self.0.ticket(), CloseMode::Explicit);
        if !thread::panicking() {
            assert!(helpers.unwrap() && stopped.unwrap());
        }
    }
}

#[test]
#[ignore = "requires staged CUA, a linked Host and the Windows Tauri probe"]
fn windows_tauri_control_lease() {
    let path = |name: &str| PathBuf::from(std::env::var_os(name).unwrap());
    let bundle = path("SDABLE_TEST_CUA_ROOT");
    let root = bundle.join("owned");
    fs::create_dir(&root).unwrap();
    let node = path("SDABLE_TEST_NODE");
    let application = path("SDABLE_TEST_TAURI_PROBE");
    let binding = crate::preview_provider::tests::binding(root.as_path(), "tauri");
    let key = format!("{}::{}", binding.attempt_id.as_str(), binding.service_id);
    let run_directory = root
        .as_path()
        .join("runtime")
        .join("attempts")
        .join(native_filesystem::run_component(&key));
    let scope = ResourceScope {
        record_path: run_directory.join("resource-owner.json"),
        run_directory,
        workspace: binding.worktree_path.clone(),
        project_id: binding.project_id.as_str().into(),
        attempt_id: binding.attempt_id.as_str().into(),
        service_id: binding.service_id.as_str().into(),
        runtime_revision: binding.runtime_revision,
        orchestration_directory: None,
        run_generation: Some(uuid::Uuid::new_v4().to_string()),
    };
    let ticket = resource_owner::prepare(scope.clone()).unwrap();
    let _owned = Owned(scope.clone());
    crate::file_publication::publish_artifact(
        &bundle.join("owner-ticket.json"),
        &serde_json::to_vec(&ticket).unwrap(),
    )
    .unwrap();
    let log = scope.run_directory.join("runtime.log");
    let (initial, port) = if let Some(provider) =
        std::env::var_os("SDABLE_TEST_TAURI_PROVIDER").filter(|s| !s.is_empty())
    {
        let result = std::process::Command::new(&node)
            .arg(provider)
            .arg(
                json!({"base":root,"workspace":scope.workspace,"runId":key,"ticket":ticket})
                    .to_string(),
            )
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        let response: Value = serde_json::from_slice(&result.stdout).unwrap();
        (
            response["identity"].clone(),
            response["port"].as_u64().unwrap() as u16,
        )
    } else {
        let mut env: Vec<_> = [
            "SystemRoot",
            "TEMP",
            "TMP",
            "USERPROFILE",
            "LOCALAPPDATA",
            "APPDATA",
            "ProgramFiles",
            "ProgramFiles(x86)",
        ]
        .iter()
        .filter_map(|name| std::env::var(name).ok().map(|v| (name.to_string(), v)))
        .collect();
        env.push((
            "WEBVIEW2_USER_DATA_FOLDER".into(),
            root.as_path()
                .join("probe-webview")
                .to_string_lossy()
                .into_owned(),
        ));
        let port = std::net::TcpListener::bind(("127.0.0.1", 0))
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        env.push(("SDABLE_PREVIEW_READY_PORT".into(), port.to_string()));
        let target = resource_owner::spawn_process(
            &ticket,
            &json!([application]).to_string(),
            &scope.workspace,
            &env,
            &log,
        )
        .unwrap();
        let initial = json!({"pid":target.supervisor_pid,"startedAt":target.supervisor_started_at,"supervisorPid":target.supervisor_pid,
        "supervisorStartedAt":target.supervisor_started_at,"executablePath":application});
        (initial, port)
    };
    let application_pid = initial["pid"].as_u64().unwrap() as u32;
    let until = Instant::now() + Duration::from_secs(20);
    let window = loop {
        match capabilities::bind_active_window(initial.clone(), &scope) {
            Ok(bound) => break bound,
            Err(_) if Instant::now() < until => thread::sleep(Duration::from_millis(150)),
            Err(e) => panic!("Window failed: {e:?} {:?}", fs::read_to_string(&log)),
        }
    };
    {
        use std::io::BufRead;
        let job = resource_owner::active_job(&ticket).unwrap();
        loop {
            if let Some((pid, started, exe)) = job.listener_image(port).unwrap() {
                assert_eq!(pid, application_pid);
                assert_eq!(started.to_string(), window["startedAt"]);
                assert_eq!(
                    exe.canonicalize().unwrap(),
                    application.canonicalize().unwrap()
                );
                break;
            }
            assert!(
                Instant::now() < until,
                "WebDriver listener was not registered"
            );
            thread::sleep(Duration::from_millis(100));
        }
        let socket = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(4)))
            .unwrap();
        assert_eq!(
            job.listener_image(port).unwrap().unwrap().0,
            application_pid
        );

        let mut line = String::new();
        std::io::BufReader::new(socket)
            .read_line(&mut line)
            .unwrap();
        assert_eq!(line, "SDABLE_PREVIEW_READY_V1\n");
    }
    assert_ne!(window["startedAt"], window["supervisorStartedAt"]);
    let mut stale = initial.clone();
    stale["supervisorStartedAt"] = json!("wrong");
    assert!(capabilities::bind_active_window(stale, &scope).is_err());
    let output = scope.run_directory.join("computer");
    fs::create_dir_all(&output).unwrap();
    let manifest = capabilities::manifest(&window, &output).unwrap();
    let sessions = NativeSessions::default();
    let registry = crate::preview_bundle::PreviewBundleRegistry::from_configuration(
        root.as_path().join("bundles"),
        crate::application_configuration::test_preview_configuration(),
    );
    let authorize = |lease: &str| {
        let (tx, rx) = mpsc::channel();
        sessions
            .authorize(
                crate::base_component::cua::Driver::fixture(bundle.join("cua-driver.exe")),
                &bundle,
                &node,
                &binding,
                &scope,
                crate::native_preview::ConnectionApproval::fixture(
                    lease,
                    &window,
                    &manifest,
                    "Tauri Preview test",
                ),
                registry.service_guard(false).unwrap(),
                Box::new(move || {
                    let _ = tx.send(());
                }),
            )
            .unwrap();
        rx
    };
    let call = |lease: &str, stamp: u64| {
        sessions.call(&bundle,&node,&binding,&scope,json!({"action":"computer","arguments":{
        "controlLease":lease,"action":"screenshot","inputMode":"background","outputPath":output.join(format!("observation-{stamp}.png"))
    }}),registry.service_guard(false).unwrap())
    };
    let capture = |path: &crate::preview_captures::CreatedCapture| {
        sessions.capture_once(
            crate::base_component::cua::Driver::fixture(bundle.join("cua-driver.exe")),
            &bundle,
            &node,
            &binding,
            &scope,
            &window,
            registry.service_guard(false).unwrap(),
            &path.staging_path,
            |bytes| path.write_pending(bytes),
        )
    };
    let pending = crate::preview_captures::begin_create(&root.join("runtime"), &binding).unwrap();
    let captured = capture(&pending).unwrap();
    assert_eq!(captured.output_path, pending.staging_path);
    crate::preview_captures::publish(&pending).unwrap();
    let image_path = pending.file_path.clone();
    captured.require_target(&key).unwrap();
    assert!(captured.native_state.is_none());
    assert!(image::open(&image_path).unwrap().width() > 400);
    assert!(pending.write_pending(b"replace").is_err());
    assert!(registry.service_guard(true).is_ok());
    let lost = authorize("first");
    let busy = crate::preview_captures::begin_create(&root.join("runtime"), &binding).unwrap();
    assert!(capture(&busy).is_err());
    assert_eq!(fs::metadata(busy.staging_path).unwrap().len(), 0);
    assert!(call("foreign", 1).is_err());
    assert!(!output.join("observation-1.png").exists());
    let observation = call("first", 2).unwrap();
    assert_eq!(observation["targetObservation"]["instanceKey"], key);
    assert_eq!(observation["targetObservation"]["pid"], application_pid);
    assert!(
        observation["nativeState"]
            .to_string()
            .contains("Preview note"),
        "WebView accessibility content missing"
    );
    let state = &observation["nativeState"];
    let field = state["elements"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["role"] == "Edit" && e["enabled"] == true)
        .expect("WebView edit field");
    let tool = |name: &str, args: Value| {
        sessions.call(
            &bundle,
            &node,
            &binding,
            &scope,
            json!({"action":"nativeTool","arguments":{
                "controlLease":"first","name":name,"arguments":args
            }}),
            registry.service_guard(false).unwrap(),
        )
    };
    let write = json!({"window_id":window["windowId"],"snapshot_id":state["snapshot_id"],"element_token":field["element_token"],"value":"sdable-webview-probe"});
    tool("set_value", write).unwrap();
    let observed = tool(
        "get_window_state",
        json!({"window_id":window["windowId"],"include_screenshot":false}),
    )
    .unwrap();
    assert!(
        observed["structuredContent"]["elements"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["role"] == "Edit" && e["value"] == "sdable-webview-probe")
    );
    let evidence = fs::read(output.join("observation-2.png")).unwrap();
    assert!(image::load_from_memory(&evidence).unwrap().width() > 400);
    let slot = sessions.0.lock().unwrap()[&key].clone();
    if std::env::var("SDABLE_TEST_TAURI_EXIT_AFTER_BIND").as_deref() == Ok("1") {
        fs::write(bundle.join("bound"), b"ready").unwrap();
        std::process::exit(37);
    }
    let (disconnect, driver, worker) = {
        let held = slot.lock().unwrap();
        assert!(call("first", 3).is_err());
        let current = held.as_ref().unwrap();
        let worker = current.channel.pid();
        (
            current.indicator.as_ref().unwrap().disconnect_for_test(),
            current.runtime.driver_generation(),
            (
                worker,
                process_supervisor::live_birth(worker).unwrap().unwrap(),
            ),
        )
    };
    disconnect().unwrap();
    lost.recv_timeout(Duration::from_secs(4)).unwrap();
    let deadline = Instant::now() + Duration::from_secs(4);
    for (pid, birth) in [driver, worker] {
        while process_supervisor::live_birth(pid).unwrap() == Some(birth) {
            assert!(
                Instant::now() < deadline,
                "Indicator loss left a live private process"
            );
            thread::sleep(Duration::from_millis(15));
        }
    }
    assert!(call("first", 4).is_err());
    sessions.stop_owned(&key, "first").unwrap();
    assert!(registry.service_guard(true).is_ok());
    let _lost = authorize("second");
    sessions.interrupt(&key, "first");
    sessions.stop_owned(&key, "first").unwrap();
    assert!(call("first", 5).is_err());
    call("second", 6).unwrap();
    sessions.interrupt(&key, "second");
    assert!(call("second", 7).is_err());
    sessions.stop_owned(&key, "second").unwrap();
    assert!(registry.service_guard(true).is_ok());
    assert_eq!(
        fs::read(output.join("observation-2.png")).unwrap(),
        evidence
    );
    assert_eq!(fs::read_dir(output).unwrap().count(), 2);
}
