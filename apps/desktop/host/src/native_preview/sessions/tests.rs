#![cfg(test)]
use super::*;
use std::os::unix::fs::PermissionsExt;

pub(super) fn prepared_scope(root: &Path, binding: &AttemptServiceBinding) -> ResourceScope {
    let run_directory = root.join("preview-runtime/attempts").join(format!(
        "{}::{}",
        binding.attempt_id.as_str(),
        binding.service_id.as_str()
    ));
    let scope = ResourceScope {
        record_path: run_directory.join("resource-owner.json"),
        run_directory,
        workspace: binding.worktree_path.clone(),
        project_id: binding.project_id.as_str().into(),
        attempt_id: binding.attempt_id.as_str().into(),
        service_id: binding.service_id.as_str().into(),
        runtime_revision: binding.runtime_revision,
        orchestration_directory: None,
        run_generation: Some("native-session-test".into()),
    };
    crate::resource_owner::prepare(scope.clone()).unwrap();
    scope
}

#[test]
fn lease_reuses_one_channel_and_replacement_or_failure_requires_observation() {
    let root = tempfile::tempdir().unwrap();
    let native = root.path().join("preview-tauri");
    std::fs::create_dir(&native).unwrap();
    let driver = root.path().join("cua-driver");
    std::fs::write(&driver, "#!/usr/bin/env python3\nimport sys,socket\ns=socket.socket(socket.AF_UNIX)\ns.bind(sys.argv[sys.argv.index('--socket')+1]);s.listen()\nsys.stdin.buffer.read()\n").unwrap();
    std::fs::set_permissions(&driver, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::write(native.join("worker.mjs"), "import readline from 'node:readline'; let n=0; for await(const l of readline.createInterface({input:process.stdin})) {const q=JSON.parse(l); console.log(JSON.stringify(q.arguments.action==='reject'?{protocolVersion:1,rejection:{message:'target outside bound process'}}:q.arguments.action==='fail'?{protocolVersion:1,error:'fixture transport lost',fatal:true,diagnostics:{name:'Error',message:'fixture transport lost',causes:[{name:'Error',message:'original worker cause',code:'EIO'}]}}:{protocolVersion:1,result:{n:++n,pid:process.pid}}));}").unwrap();
    let binding = crate::preview_provider::tests::binding(root.path(), "native-session");
    let resource_scope = prepared_scope(root.path(), &binding);
    let sessions = NativeSessions::default();
    let registry = crate::preview_bundle::PreviewBundleRegistry::from_configuration(
        root.path().join("bundles"),
        crate::application_configuration::test_preview_configuration(),
    );
    let authorize = |lease: &str| {
        sessions
            .authorize(
                crate::base_component::cua::Driver::fixture(driver.clone()),
                root.path(),
                Path::new("node"),
                &binding,
                &resource_scope,
                crate::native_preview::ConnectionApproval::fixture(
                    lease,
                    &serde_json::json!({"pid":42}),
                    &serde_json::json!({"version":3}),
                    "Fixture Change",
                ),
                registry.service_guard(false).unwrap(),
            )
            .unwrap()
    };
    let call = |lease: &str, action: &str| {
        sessions.call(
            root.path(),
            Path::new("node"),
            &binding,
            &resource_scope,
            serde_json::json!({"arguments":{"controlLease":lease,"action":action}}),
            registry.service_guard(false).unwrap(),
        )
    };
    assert!(
        call("a", "click")
            .unwrap_err()
            .as_error()
            .to_string()
            .contains("no approved live session")
    );
    authorize("a");
    assert!(registry.service_guard(true).is_err());
    let first = call("a", "screenshot").unwrap();
    let rejected = call("a", "reject").unwrap_err();
    assert!(rejected.is_rejection());
    let second = call("a", "click").unwrap();
    assert_eq!(first["pid"], second["pid"]);
    assert_eq!(second["n"], 2);
    assert!(
        call("b", "click")
            .unwrap_err()
            .as_error()
            .to_string()
            .contains("no approved live session")
    );
    authorize("b");
    let replacement = call("b", "screenshot").unwrap();
    assert_ne!(first["pid"], replacement["pid"]);
    assert_eq!(replacement["n"], 1);
    let failure = call("b", "fail").unwrap_err();
    assert!(failure.as_error().to_string().contains("not replayed"));
    let diagnostic = crate::response::diagnostic("previewIntegrationProtocol", failure);
    assert_eq!(
        diagnostic["data"]["runtimeDiagnostics"]["causes"][0]["message"],
        "original worker cause"
    );
    assert!(
        call("b", "click")
            .unwrap_err()
            .as_error()
            .to_string()
            .contains("no approved live session")
    );
    authorize("b");
    let recovered = call("b", "screenshot").unwrap();
    sessions.stop(&format!(
        "{}::{}",
        binding.attempt_id.as_str(),
        binding.service_id
    ));
    assert!(registry.service_guard(true).is_ok());
    assert_eq!(
        unsafe { libc::kill(recovered["pid"].as_i64().unwrap() as i32, 0) },
        -1
    );
    assert!(
        call("b", "click")
            .unwrap_err()
            .as_error()
            .to_string()
            .contains("no approved live session")
    );

    authorize("exit");
    let instance = sdable_core::runtime::ServiceRuntimeRef::new(
        binding.attempt_id.clone(),
        binding.service_id.clone(),
    );
    sessions.begin_exit();
    assert!(sessions.close_instance(&instance, false).unwrap());
    assert!(registry.service_guard(true).is_ok());
}

#[test]
fn exit_retains_a_refusing_native_daemon_until_explicit_force() {
    let root = tempfile::tempdir().unwrap();
    let native = root.path().join("preview-tauri");
    std::fs::create_dir(&native).unwrap();
    let driver = root.path().join("cua-driver");
    std::fs::write(&driver, "#!/usr/bin/env python3\nimport sys,socket,time\ns=socket.socket(socket.AF_UNIX)\ns.bind(sys.argv[sys.argv.index('--socket')+1]);s.listen()\nsys.stdin.buffer.read()\nwhile True: time.sleep(1)\n").unwrap();
    std::fs::set_permissions(&driver, std::fs::Permissions::from_mode(0o755)).unwrap();
    let received = root.path().join("received");
    let release = root.path().join("release");
    std::fs::write(
        native.join("worker.mjs"),
        format!(
            "import readline from 'node:readline'; import {{writeFileSync,existsSync,watch}} from 'node:fs'; import {{once}} from 'node:events'; import {{dirname}} from 'node:path'; for await(const line of readline.createInterface({{input:process.stdin}})) {{ writeFileSync({},'yes'); const release={}; const changes=watch(dirname(release)); try {{ while(!existsSync(release)) await once(changes,'change'); }} finally {{ changes.close(); }} console.log(JSON.stringify({{protocolVersion:1,error:'fixture transport lost',fatal:true}})); setInterval(()=>{{}},1000); }}",
            serde_json::to_string(&received).unwrap(),
            serde_json::to_string(&release).unwrap(),
        ),
    )
    .unwrap();
    let binding = crate::preview_provider::tests::binding(root.path(), "native-refuser");
    let resource_scope = prepared_scope(root.path(), &binding);
    let sessions = NativeSessions::default();
    let registry = crate::preview_bundle::PreviewBundleRegistry::from_configuration(
        root.path().join("bundles"),
        crate::application_configuration::test_preview_configuration(),
    );
    sessions
        .authorize(
            crate::base_component::cua::Driver::fixture(driver.clone()),
            root.path(),
            Path::new("node"),
            &binding,
            &resource_scope,
            crate::native_preview::ConnectionApproval::fixture(
                "exit",
                &serde_json::json!({"pid":42}),
                &serde_json::json!({"version":3}),
                "Fixture Change",
            ),
            registry.service_guard(false).unwrap(),
        )
        .unwrap();
    let called = sessions.clone();
    let binding_for_call = binding.clone();
    let bundle = root.path().to_path_buf();
    let registry_for_call = registry.clone();
    let resource_scope_for_call = resource_scope.clone();
    let call = std::thread::spawn(move || {
        called.call(
            &bundle,
            Path::new("node"),
            &binding_for_call,
            &resource_scope_for_call,
            serde_json::json!({"arguments":{"controlLease":"exit","action":"observe"}}),
            registry_for_call.service_guard(false).unwrap(),
        )
    });
    let deadline = Instant::now() + Duration::from_secs(2);
    while !received.exists() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(received.exists());
    let instance = sdable_core::runtime::ServiceRuntimeRef::new(
        binding.attempt_id.clone(),
        binding.service_id.clone(),
    );
    sessions.begin_exit();
    let key = format!("{}::{}", binding.attempt_id.as_str(), binding.service_id);
    sessions.stop_owned(&key, "exit");
    sessions.clear();
    assert!(!sessions.close_instance(&instance, false).unwrap());
    std::fs::write(&release, "go").unwrap();
    assert!(call.join().unwrap().is_err());
    let slot = sessions.0.lock().unwrap().get(&key).cloned().unwrap();
    assert!(slot.lock().unwrap().as_ref().is_some());
    assert!(!sessions.close_instance(&instance, false).unwrap());
    assert!(registry.service_guard(true).is_err());
    assert!(sessions.close_instance(&instance, true).unwrap());
    assert!(registry.service_guard(true).is_ok());
}
