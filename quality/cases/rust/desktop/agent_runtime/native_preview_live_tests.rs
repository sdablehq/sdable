#![cfg(test)]
use super::*;
use std::{fs, sync::Mutex};

#[test]
#[ignore = "requires authorized Sdable Host socket, managed native fixture and Claude credentials"]
fn claude_acp_operates_native_preview_form() {
    real_native_agent(false);
}

#[test]
#[ignore = "requires authorized Sdable Host socket, directory fixture and Claude credentials"]
fn claude_acp_operates_native_preview_directory() {
    real_native_agent(true);
}

fn real_native_agent(directory: bool) {
    let path = |key| PathBuf::from(std::env::var_os(key).expect(key));
    let root = path("SDABLE_NATIVE_AGENT_ROOT");
    let socket = path("SDABLE_NATIVE_CUA_SOCKET");
    let driver_pid = std::env::var("SDABLE_NATIVE_CUA_PID")
        .expect("Host must provide SDABLE_NATIVE_CUA_PID")
        .parse::<std::num::NonZeroU32>()
        .expect("expected a live driver PID");
    let bundle = path("SDABLE_NATIVE_AGENT_BUNDLE");
    let cli = path("SDABLE_CLAUDE_ACP_CONNECTOR");
    let executable = path("SDABLE_CLAUDE_EXECUTABLE");
    let request: serde_json::Value =
        serde_json::from_slice(&fs::read(root.join("request.json")).unwrap()).unwrap();
    let channel = Arc::new(Mutex::new(
        crate::native_preview::channel::NativeChannel::start(
            &bundle,
            Path::new("node"),
            &socket,
            driver_pid.get(),
            None,
        )
        .unwrap(),
    ));
    let calls = Arc::new(Mutex::new(Vec::new()));
    let mut tools = Vec::new();
    let scope: serde_json::Value =
        serde_json::from_slice(&fs::read(root.join("scope.json")).unwrap()).unwrap();
    for definition in crate::native_preview::capabilities::tools() {
        let tool_calls = calls.clone();
        let tool_root = root.clone();
        let channel = channel.clone();
        let request = request.clone();
        let scope = scope.clone();
        let name = definition.name.clone();
        tools.push(agents::DynamicTool {
            effects: agents::ToolEffects::unknown(), name:agents::ToolName::preview_native(&name).unwrap(),
            description:definition.description.clone(),input_schema:definition.agent_schema(),action_execution_id:None,
            handler: agents::tool_handler(move |arguments| {
                let mut calls=tool_calls.lock().map_err(|e|sdable_core::error::ErrorInput::message(e.to_string()))?;
                let mut envelope=request.clone();
                envelope["action"]=json!("nativeTool");
                envelope["arguments"]=json!({"name":name,"arguments":arguments,"controlLease":"native-agent-acceptance","nativeScope":scope});
                let result=channel.lock().map_err(|e|sdable_core::error::ErrorInput::message(e.to_string()))?.call(envelope);
                calls.push(json!({"name":name,"arguments":arguments,"result":result.as_ref().ok(),"error":result.as_ref().err().map(|error| error.as_error().to_string())}));
                fs::write(tool_root.join("agent-tools.json"),serde_json::to_vec_pretty(&*calls).unwrap()).map_err(sdable_core::error::ErrorInput::from)?;
                agents::ToolOutcome::from_mcp(result?)
            }),
        });
    }
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let host = AcpHost::start(claude_acp_launch_config(
        Path::new("node"),
        &cli,
        &executable,
        &root,
        &manifest.join("../.runtime/sdable-mcp-host.mjs"),
        None,
    ))
    .unwrap();
    let (cancel_sender, cancel) = mpsc::channel();
    let (finished_sender, finished) = mpsc::channel::<()>();
    thread::spawn(move || {
        if matches!(
            finished.recv_timeout(Duration::from_secs(180)),
            Err(mpsc::RecvTimeoutError::Timeout)
        ) {
            let _ = cancel_sender.send(());
        }
    });
    let task = if directory {
        format!(
            "Use only the provided native Cua tools to observe the connected native Preview and its directory picker. Select and confirm exactly this directory: {}. Inspect each returned observation and choose your next action. Foreground input is authorized for this native dialog. Do not use shell, files, browser tools or code to manipulate or inspect the app. Report the directory shown by the app after confirmation.",
            root.join("目录 🧪 with spaces").display()
        )
    } else {
        "Use only the provided native Cua tools to observe the connected native Preview. Enter exactly SDable 中文 🧪 into the Validation text field, click Submit validation, then observe and report the submitted text. Use the actual returned element references. Background input is preferred; foreground input is authorized if necessary. Do not use shell, files, browser tools or code to manipulate or inspect the app.".to_string()
    };
    let prompt = format!(
        "{task} Target PID: {}. Use list_windows first, then get_window_state for the exact window. Observe explicitly after input and do not repeat unknown effects.",
        scope["pid"]
    );
    crate::agent_runtime::publish_turn_tools("native-preview-live", Arc::new(tools.clone()));
    let output = host.run_turn(
        "native-preview-live",
        AgentTurnRequest {
            image_offsets: &[],
            elicitation_handler: None,
            cwd: &root,
            prompt: &prompt,
            provider_title: Some("Native Preview acceptance"),
            provider_session_id: None,
            fork_before_turn_id: None,
            permission_mode: agents::AgentPermissionMode::default(),
            permission_handler: None,

            writable_roots: &[],
            model: None,
            reasoning_effort: None,
            service_tier: None,
            images: &[],
            cancel,
            dynamic_tools: &tools,
        },
        &mut || Ok(()),
        &mut |snapshot| {
            let _ = fs::write(
                root.join("agent-progress.json"),
                serde_json::to_vec(&snapshot.parts).unwrap(),
            );
        },
    );
    let _ = finished_sender.send(());
    mcp_registry::clear("native-preview-live");
    let output = output.expect("actual native Agent turn");
    assert!(
        !output.interrupted,
        "Native Agent must finish without cancellation"
    );
    fs::write(root.join("agent-reply.txt"), &output.assistant_message).unwrap();
    let receipt: serde_json::Value = serde_json::from_slice(
        &fs::read(root.join("receipt.json")).expect("independent application submission"),
    )
    .unwrap();
    if directory {
        assert_eq!(receipt["confirmed"], true);
        assert_eq!(
            receipt["selected"],
            root.join("目录 🧪 with spaces").to_string_lossy().as_ref()
        );
    } else {
        assert_eq!(receipt["submitted"], "SDable 中文 🧪");
    }
    let calls = calls.lock().unwrap();
    for action in if directory {
        vec!["get_window_state"]
    } else {
        vec!["get_window_state", "type_text", "click"]
    } {
        assert!(
            calls.iter().any(|call| call["name"] == action),
            "Agent must perform {action}"
        );
    }
    assert!(
        directory
            || calls
                .iter()
                .any(|call| call["arguments"]["element_token"].is_string()),
        "Agent must use observed AX references"
    );
}
