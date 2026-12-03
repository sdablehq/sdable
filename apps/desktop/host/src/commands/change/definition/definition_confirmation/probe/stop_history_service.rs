use super::*;
use crate::resource_owner::{self, ResourcePhase, ResourceTicket};
use sdable_core::runtime::{
    AttemptServiceBinding, ChangeRuntimeSelection, ProjectServiceConfiguration,
    ProjectServiceDefinition, ServiceBundleReference, ServiceRuntimeState,
};
use std::{
    io::{Read, Write},
    net::TcpStream,
    process::Stdio,
};

pub(super) struct Services {
    target: Service,
    side: Service,
}

struct Service {
    binding: AttemptServiceBinding,
    ticket: ResourceTicket,
    pid: u32,
    port: u16,
    log: PathBuf,
    _cleanup: Cleanup,
}

struct Cleanup(ResourceTicket);

fn cli(request: Value) -> Value {
    let mut child = Command::new(std::env::current_exe().unwrap())
        .arg("--sdable-resource-cli")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(&serde_json::to_vec(&request).unwrap())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    print_record(
        "service_resource_cli",
        json!({"request":request,"exitCode":output.status.code(),"stdout":String::from_utf8_lossy(&output.stdout),"stderr":String::from_utf8_lossy(&output.stderr)}),
    );
    assert!(output.status.success(), "resource CLI failed");
    serde_json::from_slice::<Value>(&output.stdout).unwrap()["result"].clone()
}

impl Services {
    pub(super) fn start(
        app: &tauri::AppHandle,
        node: &Path,
        target: &ChangeRecord,
        side: &ChangeRecord,
    ) -> Self {
        let resolved = Command::new(node)
            .args(["-p", "process.execPath"])
            .output()
            .unwrap();
        print_record(
            "service_node_resolution",
            json!({"command":[node.to_str().unwrap(),"-p","process.execPath"],"exitCode":resolved.status.code(),"stdout":String::from_utf8_lossy(&resolved.stdout),"stderr":String::from_utf8_lossy(&resolved.stderr)}),
        );
        assert!(resolved.status.success());
        let actual_node = PathBuf::from(String::from_utf8(resolved.stdout).unwrap().trim());
        assert!(actual_node.is_absolute() && actual_node.is_file());
        let state = app.state::<RegistryState>();
        let definition = state
            .runtime
            .update_store(&target.project_id, |store| {
                store
                    .create_service(
                        target.project_id.clone(),
                        ProjectServiceConfiguration {
                            format_version: 1,
                            name: "Disposable stop observation HTTP Service".into(),
                            bundle: ServiceBundleReference {
                                id: "stop-observation".into(),
                                version: "1.0.0".into(),
                                digest: "a".repeat(64),
                            },
                            configuration: json!({"controlledSetup":true}),
                            depends_on_service_ids: vec![],
                            presentation: None,
                            timeout_seconds: 5,
                        },
                    )
                    .map_err(sdable_core::error::ErrorInput::from)
            })
            .unwrap();
        let services = Self {
            target: Service::start(app, &actual_node, target, &definition),
            side: Service::start(app, &actual_node, side, &definition),
        };
        assert_eq!(
            services.target.binding.service_id,
            services.side.binding.service_id
        );
        assert_ne!(
            services.target.binding.attempt_id,
            services.side.binding.attempt_id
        );
        assert_ne!(services.target.pid, services.side.pid);
        services.assert_both_running(app, "service_registered_both_running");
        services
    }

    pub(super) fn assert_both_running(&self, app: &tauri::AppHandle, label: &str) {
        self.target.assert_running(app);
        self.side.assert_running(app);
        print_record(
            label,
            json!({"target":self.target.snapshot(app),"side":self.side.snapshot(app)}),
        );
    }

    pub(super) fn assert_target_stopped(&self, app: &tauri::AppHandle) {
        self.target.assert_stopped(app);
        self.side.assert_running(app);
        print_record(
            "service_public_change_stop_isolated",
            json!({"target":self.target.snapshot(app),"side":self.side.snapshot(app),"sameServiceId":true,"entry":"stop_change_execution","setupLimit":"Service definition, runtime basis, orchestration generation and Ready publication prearranged; real resource CLI spawnProcess/owner and real HTTP, not Bundle startup or Tilt"}),
        );
    }

    pub(super) fn assert_both_stopped(&self, app: &tauri::AppHandle) {
        self.target.assert_stopped(app);
        self.side.assert_stopped(app);
        print_record(
            "service_cleanup_both_stopped",
            json!({"target":self.target.snapshot(app),"side":self.side.snapshot(app)}),
        );
    }
}

impl Service {
    fn start(
        app: &tauri::AppHandle,
        node: &Path,
        change: &ChangeRecord,
        definition: &ProjectServiceDefinition,
    ) -> Self {
        let state = app.state::<RegistryState>();
        let attempt = change.attempt_id.as_ref().unwrap();
        let owned = crate::commands::preview_runtime::preview_runtime_attempt(
            &state,
            &change.project_id,
            attempt,
        )
        .unwrap();
        let workspace = crate::commands::workspace_resolution::verified_attempt_workspace(
            &state,
            &change.project_id,
            &owned,
        )
        .unwrap()
        .path;
        let mut binding = state
            .runtime
            .update_store(&change.project_id, |store| {
                let selection = ChangeRuntimeSelection {
                    project_id: change.project_id.clone(),
                    change_id: change.id.clone(),
                    inherit_project_defaults: false,
                    selected_service_ids: vec![definition.id.clone()],
                    revision: 1,
                    updated_at_ms: 1,
                };
                store.set_selection(selection.clone())?;
                let basis = store.adopt_runtime_basis(
                    &selection,
                    attempt.clone(),
                    vec![definition.clone()],
                    Some(format!("controlled-node:{}", node.display())),
                    1,
                )?;
                Ok(store.begin_runtime_services(&basis, &workspace)?.remove(0))
            })
            .unwrap();
        let runtime_root = state.project_preview_runtime(&change.project_id).unwrap();
        let directory = crate::service_bundle::run_directory(&runtime_root, &binding);
        let generation = directory.join("controlled-generation");
        fs::create_dir_all(&generation).unwrap();
        binding.orchestration_directory = Some(generation);
        let scope = crate::service_bundle::resource_scope(&runtime_root, &binding);
        let ticket: ResourceTicket = serde_json::from_value(cli(
            json!({"protocolVersion":1,"action":"prepare","scope":scope}),
        ))
        .unwrap();
        let cleanup = Cleanup(ticket.clone());
        let script = directory.join("service.mjs");
        let source = r#"import {createServer} from 'node:http';
const identity={kind:'disposable-http-service',pid:process.pid,changeId:__CHANGE__};
const server=createServer((req,res)=>{res.setHeader('Connection','close');res.end(JSON.stringify(identity));});
server.listen(0,'127.0.0.1',()=>console.log(JSON.stringify({...identity,port:server.address().port})));
"#.replace("__CHANGE__", &serde_json::to_string(&change.id).unwrap());
        fs::write(&script, source).unwrap();
        let quote = |path: &Path| format!("'{}'", path.to_str().unwrap().replace('\'', "'\"'\"'"));
        let log = directory.join("runtime.log");
        fs::write(&log, b"").unwrap();
        let retained = tempfile::Builder::new().prefix("sdable-stop-history-service-").tempdir().unwrap().keep();
        let original = retained.join("runtime.log");
        fs::hard_link(&log, &original).unwrap();
        print_record(
            "service_log_original",
            json!({"changeId":change.id,"path":original,"format":"original append-only runtime.log bytes; retained after fixture deletion"}),
        );
        let identity = cli(
            json!({"protocolVersion":1,"action":"spawnProcess","ticket":ticket,"command":format!("exec {} {}",quote(node),quote(&script)),"cwd":workspace,"env":[],"logPath":log}),
        );
        let pid = identity["supervisorPid"]
            .as_u64()
            .unwrap()
            .try_into()
            .unwrap();
        wait_until(app, || {
            fs::read_to_string(&log).is_ok_and(|text| {
                text.lines().any(|line| {
                    serde_json::from_str::<Value>(line).is_ok_and(|v| v["port"].is_u64())
                })
            })
        });
        let ready: Value = fs::read_to_string(&log)
            .unwrap()
            .lines()
            .find_map(|line| {
                serde_json::from_str::<Value>(line)
                    .ok()
                    .filter(|v| v["port"].is_u64())
            })
            .unwrap();
        assert_eq!(ready["pid"], pid);
        let port = ready["port"].as_u64().unwrap().try_into().unwrap();
        binding.state = ServiceRuntimeState::Ready;
        binding.phase = None;
        binding.endpoint = Some(format!("http://127.0.0.1:{port}"));
        state
            .runtime
            .update_store(&change.project_id, |store| {
                let basis = store.runtime_basis(attempt).unwrap();
                store.publish_runtime_services(&basis, std::slice::from_ref(&binding))?;
                Ok(())
            })
            .unwrap();
        Self {
            binding,
            ticket,
            pid,
            port,
            log,
            _cleanup: cleanup,
        }
    }

    fn binding(&self, app: &tauri::AppHandle) -> AttemptServiceBinding {
        app.state::<RegistryState>()
            .runtime
            .snapshot(&self.binding.project_id)
            .unwrap()
            .binding(&self.binding.attempt_id, &self.binding.service_id)
            .unwrap()
    }

    fn http(&self) -> String {
        let mut stream = TcpStream::connect_timeout(
            &format!("127.0.0.1:{}", self.port).parse().unwrap(),
            Duration::from_secs(2),
        )
        .unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        stream
            .write_all(b"GET / HTTP/1.0\r\nHost: localhost\r\n\r\n")
            .unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).unwrap();
        response
    }

    fn assert_running(&self, app: &tauri::AppHandle) {
        assert!(alive(self.pid));
        assert_eq!(
            resource_owner::observe(&self.ticket).unwrap().phase,
            ResourcePhase::Spawned
        );
        assert_eq!(self.binding(app), self.binding);
        let response = self.http();
        print_record(
            "service_http_response",
            json!({"changeId":self.binding.change_id,"pid":self.pid,"port":self.port,"rawResponse":response}),
        );
        assert!(response.starts_with("HTTP/1.1 200"));
        let body: Value = serde_json::from_str(response.split("\r\n\r\n").nth(1).unwrap()).unwrap();
        assert_eq!(body["pid"], self.pid);
        assert_eq!(body["changeId"], self.binding.change_id.as_str());
    }

    fn assert_stopped(&self, app: &tauri::AppHandle) {
        wait_until(app, || !alive(self.pid));
        assert_eq!(
            resource_owner::observe(&self.ticket).unwrap().phase,
            ResourcePhase::Stopped
        );
        assert_eq!(self.binding(app).state, ServiceRuntimeState::Stopped);
        let failure = TcpStream::connect_timeout(
            &format!("127.0.0.1:{}", self.port).parse().unwrap(),
            Duration::from_secs(2),
        )
        .unwrap_err();
        assert_eq!(failure.kind(), std::io::ErrorKind::ConnectionRefused);
        print_record(
            "service_http_stopped",
            json!({"changeId":self.binding.change_id,"pid":self.pid,"port":self.port,"errorKind":format!("{:?}",failure.kind()),"error":failure.to_string()}),
        );
    }

    fn snapshot(&self, app: &tauri::AppHandle) -> Value {
        let probe = Command::new("/bin/kill")
            .args(["-0", &self.pid.to_string()])
            .output()
            .unwrap();
        json!({"binding":self.binding(app),"resourceOwner":resource_owner::observe(&self.ticket).unwrap(),"resourceOwnerOriginal":fs::read_to_string(&self.ticket.record_path).unwrap(),"pid":self.pid,"alive":alive(self.pid),"pidProbeOriginal":{"command":["/bin/kill","-0",self.pid.to_string().as_str()],"exitCode":probe.status.code(),"stdout":String::from_utf8_lossy(&probe.stdout),"stderr":String::from_utf8_lossy(&probe.stderr)},"serviceLogOriginal":fs::read_to_string(&self.log).unwrap()})
    }
}

impl Drop for Cleanup {
    fn drop(&mut self) {
        if let Err(error) = resource_owner::stop(&self.0, resource_owner::CloseMode::Explicit) {
            eprintln!("service probe cleanup: {error:?}");
        }
    }
}
