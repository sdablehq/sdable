#![cfg(test)]
use super::*;
use std::{
    fs::File,
    io::{BufRead, BufReader, Read, Write},
    net::{SocketAddr, TcpListener},
};

const FORM_HTML: &str = r#"<!doctype html>
<html><head><meta charset="utf-8"><title>Web Preview ACP continuity</title>
<style>#shared { position: fixed; left: 20px; top: 20px; width: 1200px; height: 32px; }</style>
</head><body>
<label>Shared timeline<input id="shared" aria-label="Shared timeline" autocomplete="off"></label>
</body></html>"#;

struct FormServer {
    address: SocketAddr,
    stop: Option<tokio::sync::oneshot::Sender<()>>,
    thread: Option<thread::JoinHandle<()>>,
}

impl FormServer {
    fn start() -> Self {
        let listener = TcpListener::bind(("127.0.0.1", 0)).expect("temporary form listener");
        listener
            .set_nonblocking(true)
            .expect("nonblocking form listener");
        let address = listener.local_addr().expect("form listener address");
        let (stop, mut stopped) = tokio::sync::oneshot::channel();
        let thread = thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_io()
                .build()
                .unwrap();
            #[expect(clippy::disallowed_methods, reason = "Test-owned TCP listener drives native accept and cancellation on its dedicated thread")]
            runtime.block_on(async {
                let listener = tokio::net::TcpListener::from_std(listener).unwrap();
                loop {
                    let accepted = tokio::select! {
                        biased;
                        _ = &mut stopped => break,
                        accepted = listener.accept() => accepted,
                    };
                    match accepted {
                    Ok((stream, _)) => {
                        let mut stream = stream.into_std().unwrap();
                        stream.set_nonblocking(false).unwrap();
                        let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
                        let Ok(reader_stream) = stream.try_clone() else {
                            continue;
                        };
                        let mut reader = BufReader::new(reader_stream);
                        let mut request_line = String::new();
                        if reader.read_line(&mut request_line).is_err() {
                            continue;
                        }
                        let path = request_line.split_whitespace().nth(1).unwrap_or("/");
                        let (status, content_type, body) = if path == "/" {
                            ("200 OK", "text/html; charset=utf-8", FORM_HTML)
                        } else {
                            ("404 Not Found", "text/plain; charset=utf-8", "not found")
                        };
                        let response = format!(
                            "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                            body.len()
                        );
                        let _ = stream.write_all(response.as_bytes());
                    }
                    Err(_) => break,
                }
            }
            });
        });
        Self {
            address,
            stop: Some(stop),
            thread: Some(thread),
        }
    }

    fn endpoint(&self) -> String {
        format!("http://{}/", self.address)
    }
}

impl Drop for FormServer {
    fn drop(&mut self) {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

struct LiveCleanup {
    workers: crate::preview_browser::BrowserWorkers,
    resource_scope: crate::resource_owner::ResourceScope,
    session_id: String,
}

impl Drop for LiveCleanup {
    fn drop(&mut self) {
        crate::agent_runtime::mcp_registry::clear(&self.session_id);
        self.workers.clear();
        let _ = crate::resource_owner::close_helpers(
            &self.resource_scope,
            crate::resource_owner::CloseMode::Explicit,
        );
        let _ = crate::resource_owner::stop(
            &self.resource_scope.ticket(),
            crate::resource_owner::CloseMode::Explicit,
        );
    }
}

fn prepared_resource_scope(
    root: &Path,
    binding: &sdable_core::runtime::AttemptServiceBinding,
) -> crate::resource_owner::ResourceScope {
    let run_directory = root.join("attempts").join(format!(
        "{}::{}",
        binding.attempt_id.as_str(),
        binding.service_id.as_str()
    ));
    let scope = crate::resource_owner::ResourceScope {
        record_path: run_directory.join("resource-owner.json"),
        run_directory,
        workspace: binding.worktree_path.clone(),
        project_id: binding.project_id.as_str().into(),
        attempt_id: binding.attempt_id.as_str().into(),
        service_id: binding.service_id.as_str().into(),
        runtime_revision: binding.runtime_revision,
        orchestration_directory: None,
        run_generation: Some("web-preview-live".into()),
    };
    crate::resource_owner::prepare(scope.clone()).expect("live BrowserWorker resource owner");
    scope
}

fn human_input(
    workers: &crate::preview_browser::BrowserWorkers,
    capture: &Path,
    root: &Path,
    endpoint: &str,
    binding: &sdable_core::runtime::AttemptServiceBinding,
    resource_scope: &crate::resource_owner::ResourceScope,
    input: serde_json::Value,
) -> serde_json::Value {
    let target = workers
        .view(binding)
        .expect("current Preview Page")
        .expect("worker-published Page view");
    workers
        .call(
            capture,
            Path::new("node"),
            binding,
            resource_scope,
            root,
            endpoint,
            json!({"kind":"humanInput", "target":target, "input":input}),
        )
        .expect("test Human input through the shared BrowserWorker")
}

fn human_append(
    workers: &crate::preview_browser::BrowserWorkers,
    capture: &Path,
    root: &Path,
    endpoint: &str,
    binding: &sdable_core::runtime::AttemptServiceBinding,
    resource_scope: &crate::resource_owner::ResourceScope,
    text: &str,
) {
    for input in [
        json!({"kind":"mouseMove", "x":1200, "y":35}),
        json!({"kind":"mouseDown", "x":1200, "y":35, "button":"left"}),
        json!({"kind":"mouseUp", "x":1200, "y":35, "button":"left"}),
        json!({"kind":"insertText", "text":text}),
    ] {
        human_input(
            workers,
            capture,
            root,
            endpoint,
            binding,
            resource_scope,
            input,
        );
    }
}

fn live_browser_tools(
    workers: &crate::preview_browser::BrowserWorkers,
    capture: &Path,
    root: &Path,
    endpoint: &str,
    binding: &sdable_core::runtime::AttemptServiceBinding,
    resource_scope: &crate::resource_owner::ResourceScope,
    calls: &Arc<Mutex<Vec<String>>>,
) -> Vec<agents::DynamicTool> {
    crate::preview_browser::tools()
        .into_iter()
        .map(|tool| {
            let workers = workers.clone();
            let capture = capture.to_path_buf();
            let root = root.to_path_buf();
            let endpoint = endpoint.to_string();
            let binding = binding.clone();
            let resource_scope = resource_scope.clone();
            let calls = Arc::clone(calls);
            let name = tool.name.clone();
            agents::DynamicTool {
                effects: agents::ToolEffects::unknown(),
                name: agents::ToolName::preview_browser(&name)
                    .expect("built-in Preview browser tool name"),
                description: format!(
                    "TEST SCOPE: operates only the temporary local Web Preview form for live ACP continuity verification. {}",
                    tool.description
                ),
                input_schema: tool.input_schema,
                action_execution_id: None,
                handler: agents::tool_handler(move |arguments| {
                    calls.lock().unwrap().push(name.clone());
                    let result = workers.call(
                        &capture,
                        Path::new("node"),
                        &binding,
                        &resource_scope,
                        &root,
                        &endpoint,
                        json!({"kind":"tool", "name":name, "arguments":arguments}),
                    )?;
                    agents::ToolOutcome::from_mcp(result)
                }),
            }
        })
        .collect()
}

fn run_codex_turn(
    host: &AcpHost,
    session_id: &str,
    root: &Path,
    prompt: &str,
    provider_session_id: Option<&str>,
    dynamic_tools: &[agents::DynamicTool],
    deliveries: &Arc<Mutex<Vec<serde_json::Value>>>,
) -> AgentTurnOutput {
    let observed = Arc::clone(deliveries);
    crate::agent_runtime::mcp_registry::publish_with_delivery(
        session_id,
        Arc::new(dynamic_tools.to_vec()),
        Some(Arc::new(move |outcome| {
            observed
                .lock()
                .map_err(|_| "Live MCP delivery observation lock poisoned")?
                .push(outcome.clone());
            Ok(())
        })),
        None,
    );
    let (cancel_sender, cancel) = mpsc::channel();
    let (finished_sender, finished) = mpsc::channel::<()>();
    let watchdog = thread::spawn(move || {
        if matches!(
            finished.recv_timeout(Duration::from_secs(180)),
            Err(mpsc::RecvTimeoutError::Timeout)
        ) {
            let _ = cancel_sender.send(());
        }
    });
    let result = host.run_turn(
        session_id,
        AgentTurnRequest {
            image_offsets: &[],
            elicitation_handler: None,
            cwd: root,
            prompt,
            provider_title: Some("Web Preview ACP continuity test"),
            provider_session_id,
            fork_before_turn_id: None,
            permission_mode: agents::AgentPermissionMode::default(),
            permission_handler: None,

            writable_roots: &[],
            model: None,
            reasoning_effort: None,
            service_tier: None,
            images: &[],
            cancel,
            dynamic_tools,
        },
        &mut || Ok(()),
        &mut |_| {},
    );
    let _ = finished_sender.send(());
    let _ = watchdog.join();
    crate::agent_runtime::mcp_registry::clear(session_id);
    let output = result.expect("real Codex ACP turn");
    assert!(
        !output.interrupted,
        "the real Codex Turn must finish normally"
    );
    output
}

fn browser_evaluate(
    workers: &crate::preview_browser::BrowserWorkers,
    capture: &Path,
    root: &Path,
    endpoint: &str,
    binding: &sdable_core::runtime::AttemptServiceBinding,
    resource_scope: &crate::resource_owner::ResourceScope,
    function: &str,
) -> serde_json::Value {
    workers
        .call(
            capture,
            Path::new("node"),
            binding,
            resource_scope,
            root,
            endpoint,
            json!({"kind":"tool", "name":"browser_evaluate", "arguments":{"function":function}}),
        )
        .expect("independent BrowserWorker evaluation")
}

#[cfg(unix)]
#[test]
#[ignore = "requires the staged Playwright browser, installed Codex ACP connector and authenticated Codex CLI"]
fn codex_acp_web_preview_keeps_one_page_across_human_and_agent_turns() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let connector = PathBuf::from(
        std::env::var_os("SDABLE_CODEX_ACP_CONNECTOR")
            .expect("set SDABLE_CODEX_ACP_CONNECTOR to the installed Codex ACP connector"),
    );
    let executable = PathBuf::from(
        std::env::var_os("SDABLE_CODEX_EXECUTABLE")
            .expect("set SDABLE_CODEX_EXECUTABLE to the authenticated Codex CLI"),
    );
    assert!(
        connector.is_file(),
        "Codex ACP connector is unavailable: {}",
        connector.display()
    );
    assert!(
        executable.is_file(),
        "Codex CLI is unavailable: {}",
        executable.display()
    );

    let capture = manifest.join("../.runtime/preview-capture");
    assert!(
        capture.join("browser.mjs").is_file(),
        "staged Preview browser.mjs is unavailable"
    );
    let temporary_root = tempfile::tempdir().expect("temporary Web Preview Agent root");
    let root = temporary_root.path();
    let server = FormServer::start();
    let endpoint = server.endpoint();
    let workers = crate::preview_browser::BrowserWorkers::default();
    let binding = crate::preview_provider::tests::binding(root, "web-preview-live");
    let resource_scope = prepared_resource_scope(root, &binding);
    let first_view = workers
        .call(
            &capture,
            Path::new("node"),
            &binding,
            &resource_scope,
            root,
            &endpoint,
            json!({"kind":"view"}),
        )
        .expect("real BrowserWorkers Page view");
    let page_id = first_view["pageId"]
        .as_str()
        .expect("worker-owned Page identity")
        .to_string();

    let mut random_bytes = [0u8; 16];
    File::open("/dev/urandom")
        .and_then(|mut random| random.read_exact(&mut random_bytes))
        .expect("random Human prefix");
    let human_prefix = format!("human-{:032x}", u128::from_ne_bytes(random_bytes));
    human_append(
        &workers,
        &capture,
        root,
        &endpoint,
        &binding,
        &resource_scope,
        &human_prefix,
    );

    let config = codex_acp_launch_config(
        Path::new("node"),
        &connector,
        &executable,
        &manifest.join("../.runtime/sdable-mcp-host.mjs"),
        None,
    );
    let host = AcpHost::start(config).expect("real Codex ACP Host");
    let session_id = format!("codex-web-preview-{}", std::process::id());
    let tool_calls = Arc::new(Mutex::new(Vec::new()));
    let deliveries = Arc::new(Mutex::new(Vec::new()));
    let tools = live_browser_tools(
        &workers,
        &capture,
        root,
        &endpoint,
        &binding,
        &resource_scope,
        &tool_calls,
    );
    let _cleanup = LiveCleanup {
        workers: workers.clone(),
        resource_scope: resource_scope.clone(),
        session_id: session_id.clone(),
    };
    let first = run_codex_turn(
        &host,
        &session_id,
        root,
        "Use only the supplied browser_* catalog tools. First observe the Shared timeline, then use browser_evaluate to read its current value. Preserve that exact observed prefix and append the literal -agent1 with browser_fill_form. Do not navigate. The initial value is intentionally not included in this prompt.",
        None,
        &tools,
        &deliveries,
    );
    let provider_session = first
        .provider_session_id
        .clone()
        .expect("Codex ACP Provider Session identity");

    human_append(
        &workers,
        &capture,
        root,
        &endpoint,
        &binding,
        &resource_scope,
        "-human2",
    );
    let after_human = workers
        .view(&binding)
        .expect("Page remains available after Human input")
        .expect("worker-published Page view");
    assert_eq!(
        after_human["pageId"], page_id,
        "Human input must remain on the original Page"
    );

    let second_deliveries = Arc::new(Mutex::new(Vec::new()));
    let second = run_codex_turn(
        &host,
        &session_id,
        root,
        "Use only the supplied browser_* catalog tools. Reobserve the current Shared timeline with browser_snapshot, read its exact value with browser_evaluate, preserve that observed prefix, and append the literal -agent2 with browser_fill_form. Then call browser_take_screenshot exactly once with no filename to inspect the unchanged page. Do not navigate.",
        Some(&provider_session),
        &tools,
        &second_deliveries,
    );
    assert_eq!(
        second.provider_session_id.as_deref(),
        Some(provider_session.as_str())
    );
    let screenshot = second
        .parts
        .iter()
        .find(|part| {
            part.tool_name.as_deref().is_some_and(|name| {
                name == "mcp.sdable.browser_take_screenshot" || name == "browser_take_screenshot"
            })
        })
        .expect("Actual Codex output contains its screenshot tool call");
    assert_eq!(
        screenshot.status,
        sdable_core::session::SessionMessagePartStatus::Complete
    );
    assert!(
        !screenshot.result_truncated,
        "Screenshot result metadata is not truncated"
    );
    let wire: serde_json::Value = serde_json::from_str(
        screenshot
            .result
            .as_deref()
            .expect("Provider screenshot result"),
    )
    .unwrap();
    assert!(wire["error"].is_null());
    let result = &wire["result"];
    assert_eq!(
        result["isError"], false,
        "Connector preserves successful MCP outcome"
    );
    let content = result["content"]
        .as_array()
        .expect("Standard MCP content array");
    let image = content
        .iter()
        .find(|block| block["type"] == "image")
        .expect("Actual Provider result retains image content");
    assert!(
        image["mimeType"]
            .as_str()
            .is_some_and(|mime| mime.starts_with("image/"))
    );
    assert_eq!(
        image["data"], "[image attachment omitted from transcript text]",
        "Transcript retains its existing media safety projection"
    );
    let text: serde_json::Value = serde_json::from_str(
        content[0]["text"]
            .as_str()
            .expect("First standard text block"),
    )
    .unwrap();
    assert_eq!(
        text, result["structuredContent"],
        "Standard text and structured result carry identical business facts"
    );
    let delivered = second_deliveries.lock().unwrap();
    let original = delivered
        .iter()
        .find(|outcome| {
            outcome["content"]
                .as_array()
                .is_some_and(|blocks| blocks.iter().any(|block| block["type"] == "image"))
        })
        .expect("Existing bridge delivery observer receives the real image outcome");
    assert_eq!(original["isError"], false);
    let original_image = original["content"]
        .as_array()
        .unwrap()
        .iter()
        .find(|block| block["type"] == "image")
        .unwrap();
    assert_eq!(image["mimeType"], original_image["mimeType"]);
    let encoded = original_image["data"]
        .as_str()
        .expect("Actual bridge image bytes");
    assert!(
        encoded.len() > 128,
        "Real screenshot, not a synthetic placeholder"
    );
    assert!(
        !original["data"].to_string().contains(encoded),
        "Business data must not duplicate media encoding"
    );
    assert!(
        !text.to_string().contains(encoded),
        "Canonical text must not duplicate media encoding"
    );
    assert_eq!(
        result["structuredContent"].get("data"),
        original.get("data")
    );
    eprintln!(
        "Live Codex MCP media proof: mime={} encodedBytes={}, original media only in content; Provider transcript retains media descriptor",
        original_image["mimeType"].as_str().unwrap(),
        encoded.len()
    );
    drop(delivered);

    let expected = format!("{human_prefix}-agent1-human2-agent2");
    let readback = browser_evaluate(
        &workers,
        &capture,
        root,
        &endpoint,
        &binding,
        &resource_scope,
        "() => document.querySelector('#shared').value",
    );
    let result_text = readback["content"]
        .as_array()
        .and_then(|content| {
            content
                .iter()
                .find(|item| item["type"] == "text")
                .and_then(|item| item["text"].as_str())
        })
        .expect("browser_evaluate result text");
    let encoded_value = result_text
        .split_once("### Result\n")
        .expect("browser_evaluate result section")
        .1
        .split("\n### ")
        .next()
        .expect("browser_evaluate result value")
        .trim();
    let actual: String =
        serde_json::from_str(encoded_value).expect("browser_evaluate JSON string result");
    assert_eq!(
        actual, expected,
        "independent Page readback after both Turns"
    );

    for required in [
        "browser_snapshot",
        "browser_evaluate",
        "browser_fill_form",
        "browser_take_screenshot",
    ] {
        assert!(
            tool_calls.lock().unwrap().contains(&required.to_string()),
            "real Codex ACP must call {required}"
        );
    }
    let final_view = workers
        .view(&binding)
        .expect("final Preview Page")
        .expect("final worker-published Page view");
    assert_eq!(
        final_view["pageId"], page_id,
        "new Turn must observe the same worker Page"
    );
    let capture_result = workers
        .call(
            &capture,
            Path::new("node"),
            &binding,
            &resource_scope,
            root,
            &endpoint,
            json!({"kind":"capture", "outputPath":root.join("capture.png")}),
        )
        .expect("same Page Capture");
    assert_eq!(capture_result["targetObservation"]["pageId"], page_id);
    assert!(
        root.join("capture.png").is_file(),
        "Capture image must persist"
    );
    drop(host);
}
