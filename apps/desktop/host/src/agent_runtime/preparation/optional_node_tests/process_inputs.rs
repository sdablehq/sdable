#![cfg(test)]
use super::*;
use crate::config_store::ConfigurationStore;

fn node_copies(root: &Path) -> [PathBuf; 2] {
    let output = Command::new("node")
        .args(["-p", "process.execPath"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let source = PathBuf::from(String::from_utf8(output.stdout).unwrap().trim());
    ["A", "B"].map(|name| {
        let directory = root.join(name);
        fs::create_dir(&directory).unwrap();
        let command = directory.join("node");
        fs::copy(&source, &command).unwrap();
        command.canonicalize().unwrap()
    })
}

impl Peer {
    fn commit_node(&self, previous: &Path, next: &Path) {
        let root = self.root.path();
        let agents = ConfigurationStore::fixture(
            &root.join("agents.sqlite3"),
            agents::AgentConfiguration::storage_identity(),
            agents::AgentConfiguration::default(),
            |_| Ok(()),
        )
        .unwrap();
        let mut selection = NodeRuntimeConfiguration::default();
        selection.select(Some(previous.to_owned()));
        let node = ConfigurationStore::fixture(
            &root.join("node.sqlite3"),
            sdable_core::configuration_storage::node_runtime_identity(),
            selection.clone(),
            |_| Ok(()),
        )
        .unwrap();
        selection.select(Some(next.to_owned()));
        assert!(
            crate::commands::execution_readiness::commit_node_runtime_inputs(
                &agents,
                &node,
                &self.controller,
                &Mutex::new(agents::AgentMetadataCache::default()),
                &root.join("metadata.json"),
                selection,
                true,
                || {},
            )
            .unwrap()
        );
        assert_eq!(node.cached().unwrap().execution_command().unwrap(), next);
    }

    fn local_turn(&self, session: &str, bound: bool, node: &Path, calls: &Arc<AtomicU64>) {
        let root = self.root.path();
        let counter = Arc::clone(calls);
        let tools = Arc::new(vec![agents::DynamicTool {
            name: agents::ToolName::test("local_probe"),
            description: "local probe".into(),
            input_schema: json!({"type":"object"}),
            effects: agents::ToolEffects::read_only(None),
            action_execution_id: None,
            handler: agents::tool_handler(move |args| {
                counter.fetch_add(1, Ordering::SeqCst);
                Ok(args)
            }),
        }]);
        let role = capabilities::for_session(
            &SessionStore::default()
                .open_global_session(
                    &ProjectId::from("local".to_owned()),
                    sdable_core::session::SessionSpace::Changes,
                    self.adapter.into(),
                    session.into(),
                )
                .unwrap(),
        );
        let surface = capabilities::TurnSurface::assemble(
            &role,
            &format!("turn-{}", calls.load(Ordering::SeqCst)).into(),
            tools.iter().map(|tool| tool.name.to_string()),
            capabilities::execution_boundary(root, &[]),
            RequestApproval,
        )
        .with_mcp_launcher(node, root.join("sdable-mcp-host.mjs"));
        mcp_registry::publish_surface_with_delivery(
            session,
            Some(Arc::new(surface)),
            Arc::clone(&tools),
            None,
            None,
        );
        let (_, cancel) = mpsc::channel();
        let output = self.controller.runtime.run_turn(
            session,
            self.adapter,
            AgentTurnRequest {
                cwd: root,
                prompt: "local",
                provider_title: None,
                provider_session_id: bound.then_some("bound"),
                fork_before_turn_id: None,
                permission_mode: RequestApproval,
                permission_handler: None,
                elicitation_handler: None,
                writable_roots: &[],
                model: None,
                reasoning_effort: None,
                service_tier: None,
                images: &[],
                image_offsets: &[],
                cancel,
                dynamic_tools: &tools,
            },
            || Ok(()),
            |_| {},
        );
        mcp_registry::clear(session);
        assert_eq!(
            output.unwrap().provider_session_id.as_deref(),
            Some("bound")
        );
    }
}

#[test]
fn optional_node_switch_keeps_live_process_and_uses_current_interpreter_for_every_new_process() {
    let binaries = tempfile::tempdir().unwrap();
    let [a, b] = node_copies(binaries.path());
    for adapter in ["opencode", "local-acp"] {
        let peer = Peer::new(adapter);
        let root = peer.root.path();
        install_tool(&root.join("sdable-mcp-host.mjs"));
        let business = peer.prepare(Some(&a), PreparationIntent::Business);
        let host = business.host.upgrade().unwrap();
        let calls = Arc::new(AtomicU64::new(0));
        let second = format!("{}-second", peer.session);
        peer.local_turn(&peer.session, false, &a, &calls);
        let first = host.servers.lock().unwrap()[&peer.session].clone();
        peer.commit_node(&a, &b);
        assert!(peer.controller.preparation_is_live(adapter, &business));
        peer.local_turn(&peer.session, true, &b, &calls);
        assert!(Arc::ptr_eq(
            &first,
            &host.servers.lock().unwrap()[&peer.session]
        ));
        peer.local_turn(&second, false, &b, &calls);
        peer.local_turn(&second, true, &b, &calls);
        assert_eq!(
            peer.requests()
                .iter()
                .filter(|r| r["method"] == "initialize")
                .count(),
            3
        );
        first.process.request_normal_close().unwrap();
        peer.local_turn(&peer.session, true, &b, &calls);
        let restored = host.servers.lock().unwrap()[&peer.session].clone();
        assert_ne!(restored.process.instance_id, first.process.instance_id);
        restored.process.request_normal_close().unwrap();
        host.read_full_history(&peer.session, "bound", root, "", RequestApproval)
            .unwrap();
        host.prepare_draft_model(
            &ProjectId::from("local".to_owned()),
            "draft",
            "draft-session",
            RequestApproval,
            root,
            &[],
            "",
            "local".into(),
            None,
            true,
        )
        .unwrap();
        let bootstrap = host.servers.lock().unwrap()[""].clone();
        bootstrap.process.request_normal_close().unwrap();
        peer.controller
            .ensure_business_transport(adapter, &business)
            .unwrap();
        let repeated = peer.prepare(Some(&b), PreparationIntent::Business);
        assert!(Arc::ptr_eq(&host, &repeated.host.upgrade().unwrap()));
        let requests = peer.requests();
        let starts = requests
            .iter()
            .filter(|r| r["method"] == "initialize")
            .map(|r| PathBuf::from(r["node"].as_str().unwrap()))
            .collect::<Vec<_>>();
        let launches = fs::read_to_string(root.join("tool-interpreters"))
            .unwrap()
            .lines()
            .map(PathBuf::from)
            .collect::<Vec<_>>();
        eprintln!(
            "{adapter} initialize={} interpreters={starts:?} tool calls={} interpreters={launches:?}",
            starts.len(),
            calls.load(Ordering::SeqCst)
        );
        assert_eq!(starts, [&a, &a, &b, &b, &b, &b, &b].map(PathBuf::from));
        assert_eq!(launches, [&a, &b, &b, &b, &b].map(PathBuf::from));
        assert_eq!(calls.load(Ordering::SeqCst), 5);
        let openings = requests
            .iter()
            .filter(|r| matches!(r["method"].as_str(), Some("session/new" | "session/load")))
            .map(|r| PathBuf::from(r["command"].as_str().unwrap()))
            .collect::<Vec<_>>();
        assert_eq!(openings, [&a, &b, &b, &b, &b, &b].map(PathBuf::from));
    }
}
