#![cfg(test)]
use super::*;
use sdable_core::runtime::ServiceRuntimeRef;
fn prepared_browser(root: &Path, name: &str) -> (AttemptServiceBinding, ResourceScope) {
    let mut binding = crate::preview_provider::tests::binding(root, name);
    binding.orchestration_directory = Some(root.join("tilt").join(name));
    let scope = crate::service_bundle::resource_scope(&root.join("preview-runtime"), &binding);
    crate::resource_owner::prepare(scope.clone()).unwrap();
    (binding, scope)
}

#[test]
fn browser_rechecks_the_owner_when_the_same_run_directory_is_reused() {
    let root = tempfile::tempdir().unwrap();
    let (first, old) = prepared_browser(root.path(), "reused");
    validate_browser_scope(&first, &old).unwrap();
    crate::resource_owner::stop(&old.ticket(), crate::resource_owner::CloseMode::Explicit).unwrap();
    let mut second = first.clone();
    second.orchestration_directory = Some(root.path().join("tilt/second"));
    let new = crate::service_bundle::resource_scope(&root.path().join("preview-runtime"), &second);
    assert_eq!(old.run_directory, new.run_directory);
    crate::resource_owner::prepare(new.clone()).unwrap();
    assert!(validate_browser_scope(&first, &old).is_err());
    assert!(validate_browser_scope(&first, &new).is_err());
    assert!(
        crate::resource_owner::stop(&old.ticket(), crate::resource_owner::CloseMode::Explicit)
            .is_err()
    );
    validate_browser_scope(&second, &new).unwrap();
}

#[test]
fn failed_transport_requires_observation_and_never_replays_input() {
    let root = tempfile::tempdir().unwrap();
    let capture = root.path().join("capture");
    std::fs::create_dir_all(&capture).unwrap();
    std::fs::write(capture.join("browser.mjs"), "import readline from 'node:readline'; for await (const line of readline.createInterface({input:process.stdin})) { const q=JSON.parse(line); console.log(JSON.stringify(q.kind==='observe'?{protocolVersion:1,result:{observed:true}}:{protocolVersion:1,fatal:true,error:'transport lost'})); }").unwrap();
    let (binding, resource_scope) = prepared_browser(root.path(), "transport");
    let workers = BrowserWorkers::default();
    let call = |kind| {
        workers.call(
            &capture,
            Path::new("node"),
            &binding,
            &resource_scope,
            root.path(),
            "http://example.invalid",
            serde_json::json!({"kind":kind}),
        )
    };
    assert!(
        call("tool")
            .unwrap_err()
            .as_error()
            .to_string()
            .contains("no live observation")
    );
    assert!(call("observe").is_ok());
    assert!(
        call("tool")
            .unwrap_err()
            .as_error()
            .to_string()
            .contains("not replayed")
    );
    assert!(
        call("tool")
            .unwrap_err()
            .as_error()
            .to_string()
            .contains("no live observation")
    );
    assert!(call("observe").is_ok());
    workers.clear();
    assert!(
        call("tool")
            .unwrap_err()
            .as_error()
            .to_string()
            .contains("no live observation")
    );
}

#[test]
fn browser_temporary_files_are_scoped_and_eof_shutdown_finishes() {
    let root = tempfile::tempdir().unwrap();
    let capture = root.path().join("capture");
    std::fs::create_dir_all(&capture).unwrap();
    std::fs::write(
        capture.join("browser.mjs"),
        "import {createInterface} from 'node:readline'; import {tmpdir} from 'node:os'; import {join} from 'node:path'; import {writeFileSync} from 'node:fs'; const file=join(tmpdir(),'owned-profile'); writeFileSync(file,'active'); try { for await(const line of createInterface({input:process.stdin})) { console.log(JSON.stringify({protocolVersion:1,result:{file}})); } } finally { writeFileSync(file,'closed'); }",
    )
    .unwrap();
    let (binding, resource_scope) = prepared_browser(root.path(), "browser-temporary");
    let workers = BrowserWorkers::default();
    let result = workers
        .call(
            &capture,
            Path::new("node"),
            &binding,
            &resource_scope,
            root.path(),
            "http://example.invalid",
            serde_json::json!({"kind":"observe"}),
        )
        .unwrap();
    let temporary_file = resource_scope
        .run_directory
        .join("browser-tmp/owned-profile");
    assert_eq!(result["file"].as_str(), temporary_file.to_str());
    let instance = ServiceRuntimeRef::new(binding.attempt_id.clone(), binding.service_id.clone());
    workers.begin_exit();
    assert!(workers.close_instance(&instance, false).unwrap());
    assert_eq!(std::fs::read_to_string(temporary_file).unwrap(), "closed");
}

#[test]
fn exit_notifies_browser_before_reaping_and_only_force_stops_a_refuser() {
    let root = tempfile::tempdir().unwrap();
    let capture = root.path().join("capture");
    std::fs::create_dir_all(&capture).unwrap();
    std::fs::write(
        capture.join("browser.mjs"),
        "import {createInterface} from 'node:readline'; for await(const line of createInterface({input:process.stdin})) { console.log(JSON.stringify({protocolVersion:1,result:{observed:true}})); } setInterval(()=>{},1000);",
    )
    .unwrap();
    let (binding, resource_scope) = prepared_browser(root.path(), "exit-browser");
    let workers = BrowserWorkers::default();
    workers
        .call(
            &capture,
            Path::new("node"),
            &binding,
            &resource_scope,
            root.path(),
            "http://example.invalid",
            serde_json::json!({"kind":"observe"}),
        )
        .unwrap();
    let instance = ServiceRuntimeRef::new(binding.attempt_id.clone(), binding.service_id.clone());
    workers.begin_exit();
    assert!(!workers.close_instance(&instance, false).unwrap());
    assert!(
        workers
            .0
            .lock()
            .unwrap()
            .values()
            .any(|slot| slot.lock().unwrap().is_some())
    );
    assert!(workers.close_instance(&instance, true).unwrap());
    assert!(workers.0.lock().unwrap().is_empty());
}

#[test]
fn in_flight_transport_error_during_exit_retains_the_browser_child() {
    let root = tempfile::tempdir().unwrap();
    let capture = root.path().join("capture");
    std::fs::create_dir_all(&capture).unwrap();
    let received = root.path().join("received");
    let release = root.path().join("release");
    std::fs::write(
        capture.join("browser.mjs"),
        format!(
            "import {{createInterface}} from 'node:readline'; import {{writeFileSync,existsSync,watch}} from 'node:fs'; import {{once}} from 'node:events'; import {{dirname}} from 'node:path'; for await(const line of createInterface({{input:process.stdin}})) {{ const q=JSON.parse(line); if(q.kind==='observe') console.log(JSON.stringify({{protocolVersion:1,result:{{observed:true}}}})); else {{ writeFileSync({},'yes'); const release={}; const changes=watch(dirname(release)); try {{ while(!existsSync(release)) await once(changes,'change'); }} finally {{ changes.close(); }} console.log(JSON.stringify({{protocolVersion:1,fatal:true,error:'transport lost'}})); setInterval(()=>{{}},1000); }} }}",
            serde_json::to_string(&received).unwrap(),
            serde_json::to_string(&release).unwrap(),
        ),
    )
    .unwrap();
    let (binding, resource_scope) = prepared_browser(root.path(), "exit-browser-call");
    let workers = BrowserWorkers::default();
    workers
        .call(
            &capture,
            Path::new("node"),
            &binding,
            &resource_scope,
            root.path(),
            "http://example.invalid",
            serde_json::json!({"kind":"observe"}),
        )
        .unwrap();
    let called = workers.clone();
    let binding_for_call = binding.clone();
    let capture_for_call = capture.clone();
    let output = root.path().to_path_buf();
    let scope_for_call = resource_scope.clone();
    let call = std::thread::spawn(move || {
        called.call(
            &capture_for_call,
            Path::new("node"),
            &binding_for_call,
            &scope_for_call,
            &output,
            "http://example.invalid",
            serde_json::json!({"kind":"tool"}),
        )
    });
    let deadline = std::time::Instant::now() + Duration::from_secs(2);
    while !received.exists() && std::time::Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(received.exists());
    let instance = ServiceRuntimeRef::new(binding.attempt_id.clone(), binding.service_id.clone());
    workers.begin_exit();
    workers.clear();
    assert!(!workers.close_instance(&instance, false).unwrap());
    std::fs::write(&release, "go").unwrap();
    assert!(call.join().unwrap().is_err());
    let slot = workers.0.lock().unwrap().values().next().cloned().unwrap();
    assert!(
        slot.lock()
            .unwrap()
            .as_mut()
            .unwrap()
            .child
            .as_mut()
            .unwrap()
            .try_wait()
            .unwrap()
            .is_none()
    );
    assert!(!workers.close_instance(&instance, false).unwrap());
    assert!(workers.close_instance(&instance, true).unwrap());
}

#[test]
fn display_frames_are_bounded_and_do_not_block_an_in_flight_agent_response() {
    let root = tempfile::tempdir().unwrap();
    let capture = root.path().join("capture");
    std::fs::create_dir_all(&capture).unwrap();
    std::fs::write(capture.join("browser.mjs"), r#"import {createInterface} from 'node:readline';
for await(const line of createInterface({input:process.stdin})) {
 const q=JSON.parse(line);
 for(let sequence=1; sequence<=64; sequence++) console.log(JSON.stringify({protocolVersion:1,event:'view',view:{pageId:'page-one',viewRevision:1,frame:{sequence}}}));
 if(q.kind==='tool') await new Promise(r=>setTimeout(r,150));
 console.log(JSON.stringify({protocolVersion:1,result:{kind:q.kind}}));
}"#).unwrap();
    let (binding, resource_scope) = prepared_browser(root.path(), "display");
    let workers = BrowserWorkers::default();
    assert_eq!(
        workers
            .call(
                &capture,
                Path::new("node"),
                &binding,
                &resource_scope,
                root.path(),
                "http://example.invalid",
                serde_json::json!({"kind":"view"})
            )
            .unwrap()["kind"],
        "view"
    );
    assert_eq!(
        workers.view(&binding).unwrap().unwrap()["frame"]["sequence"],
        64
    );
    let instance = ServiceRuntimeRef::new(binding.attempt_id.clone(), binding.service_id.clone());
    let runtime = Arc::new(crate::control_plane::preview::PreviewController::new());
    let lease = runtime
        .acquire_activity(
            root.path(),
            &binding.project_id,
            &instance,
            crate::control_plane::preview::PreviewConsumerKind::Viewer,
        )
        .unwrap();
    let (send, received) = mpsc::channel();
    let channel = tauri::ipc::Channel::new(move |body| {
        let tauri::ipc::InvokeResponseBody::Json(body) = body else {
            panic!("expected JSON")
        };
        send.send(serde_json::from_str::<serde_json::Value>(&body).unwrap())
            .unwrap();
        Ok(())
    });
    let subscription = channel.id();
    workers
        .subscribe(
            &binding,
            instance.clone(),
            lease.clone(),
            Arc::downgrade(&runtime),
            channel,
        )
        .unwrap();
    let first = received.recv_timeout(Duration::from_secs(1)).unwrap();
    assert_eq!(first["view"]["frame"]["sequence"], 64);
    let running = workers.clone();
    let target = binding.clone();
    let path = capture.clone();
    let output = root.path().to_path_buf();
    let scope_for_call = resource_scope.clone();
    let agent = std::thread::spawn(move || {
        running.call(
            &path,
            Path::new("node"),
            &target,
            &scope_for_call,
            &output,
            "http://example.invalid",
            serde_json::json!({"kind":"tool"}),
        )
    });
    assert_eq!(
        workers.view(&binding).unwrap().unwrap()["pageId"],
        "page-one"
    );
    assert_eq!(agent.join().unwrap().unwrap()["kind"], "tool");
    assert!(received.try_recv().is_err());
    workers
        .settle_display(&instance, &lease, subscription, first["delivery"].as_u64())
        .unwrap();
    let latest = received.recv_timeout(Duration::from_secs(1)).unwrap();
    assert_eq!(latest["view"]["frame"]["sequence"], 64);
    assert!(latest["delivery"].as_u64() > first["delivery"].as_u64());
    workers
        .settle_display(&instance, &lease, subscription, None)
        .unwrap();
    assert!(matches!(
        received.try_recv(),
        Err(mpsc::TryRecvError::Disconnected)
    ));
    let mut stale = binding.clone();
    stale.orchestration_directory = Some(root.path().join("tilt/old"));
    assert!(workers.view(&stale).is_err());
    assert!(
        workers
            .call(
                &capture,
                Path::new("node"),
                &stale,
                &resource_scope,
                root.path(),
                "http://example.invalid",
                serde_json::json!({"kind":"tool"}),
            )
            .is_err()
    );
    assert_eq!(
        workers.view(&binding).unwrap().unwrap()["pageId"],
        "page-one"
    );
    workers.clear();
    assert!(workers.view(&binding).is_err());
}

#[test]
fn retired_browser_protocol_is_rejected_with_the_same_display_error() {
    let root = tempfile::tempdir().unwrap();
    let capture = root.path().join("capture");
    std::fs::create_dir_all(&capture).unwrap();
    std::fs::write(capture.join("browser.mjs"), "import readline from 'node:readline'; for await (const line of readline.createInterface({input:process.stdin})) console.log(JSON.stringify({result:{observed:true}}));").unwrap();
    let (binding, resource_scope) = prepared_browser(root.path(), "old-browser");
    let workers = BrowserWorkers::default();
    let error = workers
        .call(
            &capture,
            Path::new("node"),
            &binding,
            &resource_scope,
            root.path(),
            "http://example.invalid",
            serde_json::json!({"kind":"observe"}),
        )
        .unwrap_err();
    assert!(
        error
            .as_error()
            .to_string()
            .contains("install the updated Web Bundle")
    );
    let command = error
        .as_error()
        .downcast_ref::<crate::response::AppError>()
        .unwrap();
    let display = workers.view(&binding).unwrap_err();
    let display = display
        .as_error()
        .downcast_ref::<crate::response::AppError>()
        .unwrap();
    assert_eq!(command.diagnostic_data(), display.diagnostic_data());
    assert!(
        workers
            .call(
                &capture,
                Path::new("node"),
                &binding,
                &resource_scope,
                root.path(),
                "http://example.invalid",
                serde_json::json!({"kind":"tool"})
            )
            .is_err()
    );
}

#[test]
fn owned_reader_failure_closes_display_and_transport_before_another_input() {
    let root = tempfile::tempdir().unwrap();
    let binding = crate::preview_provider::tests::binding(root.path(), "reader");
    let basis = runtime_target(&binding).unwrap();
    for panic in [false, true] {
        let mut command = std::process::Command::new("/usr/bin/true");
        let (child, activity) =
            crate::control_plane::process::spawn_protocol_owned(&mut command).unwrap();
        let view = Arc::new(Mutex::new(BrowserViewState {
            basis: basis.clone(),
            latest: Some(Ok(serde_json::json!({"frame":{"sequence":1}}))),
            terminal: false,
            displays: Default::default(),
        }));
        let (sender, responses) = mpsc::sync_channel(1);
        let mut worker = Worker {
            child: Some(child),
            stdin: None,
            responses,
            reader: None,
            basis: basis.clone(),
            activity: Some(activity),
            view: view.clone(),
        };
        let completed_view = view.clone();
        worker.reader = Some(
            crate::control_plane::process::start_owned_reader_with_settlement(
                worker.activity.as_ref().unwrap(),
                "previewBrowserStdout",
                move || {
                    if panic {
                        panic!("injected browser reader failure");
                    }
                    Err(
                        sdable_core::error::ErrorScope::named("previewResourceManagementFailed")
                            .source(std::io::Error::new(
                                std::io::ErrorKind::UnexpectedEof,
                                "injected read failure",
                            ))
                            .into(),
                    )
                },
                move |outcome| settle_reader(outcome, &completed_view, &sender),
            )
            .unwrap(),
        );
        let failure = tauri::async_runtime::block_on(worker.reader.as_mut().unwrap()).unwrap_err();
        let source = crate::response::transport_error(
            sdable_core::error::ErrorScope::named("previewIntegrationProtocol"),
            failure,
        );
        let state = view.lock().unwrap();
        assert!(state.terminal);
        let display = state.latest.as_ref().unwrap().as_ref().unwrap_err();
        assert_eq!(display.error_id(), source.error_id());
        drop(state);
        let response = worker
            .responses
            .recv_timeout(Duration::from_secs(1))
            .unwrap()
            .unwrap_err();
        let response = crate::response::transport_error(
            sdable_core::error::ErrorScope::named("previewIntegrationProtocol"),
            response,
        );
        assert_eq!(response.error_id(), source.error_id());
        let input = worker.call(serde_json::json!({"kind":"tool"})).unwrap_err();
        let input = crate::response::transport_error(
            sdable_core::error::ErrorScope::named("previewIntegrationProtocol"),
            input,
        );
        assert_eq!(input.error_id(), source.error_id());
    }
}
