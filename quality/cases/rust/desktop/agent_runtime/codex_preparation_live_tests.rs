#![cfg(test)]
use super::*;
use std::os::unix::fs::PermissionsExt;

#[test]
#[ignore = "requires official Codex connector and installed authenticated Codex app-server"]
fn codex_cancelled_preparation_does_not_start_upstream_turn_after_release() {
    let connector = PathBuf::from(std::env::var("SDABLE_CODEX_ACP_CONNECTOR").unwrap());
    let executable = std::env::var("SDABLE_CODEX_EXECUTABLE").unwrap();
    let root = tempfile::tempdir().unwrap();
    let source = std::fs::read_to_string(&connector).unwrap();
    let start = "    const input = buildPromptItems(request.prompt);";
    let end = "    }, onTurnStarted);\n  }\n  async runAgentFileChangeReport(params)";
    assert_eq!(
        source.matches(start).count(),
        1,
        "connector instrumentation anchor changed"
    );
    assert_eq!(
        source.matches(end).count(),
        1,
        "connector instrumentation anchor changed"
    );
    let instrumented = root.path().join("observed-connector.mjs");
    std::fs::write(&instrumented, source.replacen(start, &format!("    try {{\n{start}"), 1)
        .replacen(end, "    }, onTurnStarted);\n    } finally { logger.log(\"TEST inner sendPrompt settled\"); }\n  }\n  async runAgentFileChangeReport(params)", 1)).unwrap();
    let proxy = root.path().join("codex-proxy.mjs");
    let gate = root.path().join("gate");
    let release = root.path().join("release");
    let methods = root.path().join("methods.jsonl");
    let script = format!(
        r#"#!/usr/bin/env node
import {{spawn}} from 'node:child_process';
import {{createInterface}} from 'node:readline';
import {{appendFileSync,writeFileSync,existsSync,watch}} from 'node:fs';
import {{dirname}} from 'node:path';
const child=spawn({executable},process.argv.slice(2),{{stdio:['pipe','pipe','inherit']}});
const pending=new Map(); let skills=0;
createInterface({{input:process.stdin}}).on('line',line=>{{
  const value=JSON.parse(line);
  if(value.method) appendFileSync({methods},JSON.stringify(value.method)+'\n');
  if(value.method==='skills/list' && ++skills===3) pending.set(value.id,true);
  child.stdin.write(line+'\n');
}}).on('close',()=>child.stdin.end());
createInterface({{input:child.stdout}}).on('line',line=>{{
  const value=JSON.parse(line);
  if(pending.delete(value.id)) {{
    writeFileSync({gate},'waiting');
    const released=()=>{{if(existsSync({release})){{changes.close();process.stdout.write(line+'\n');}}}};
    const changes=watch(dirname({release}),released);
    released();
  }} else process.stdout.write(line+'\n');
}});
child.on('exit',code=>process.exit(code??1));
"#,
        executable = json!(executable),
        methods = json!(methods),
        gate = json!(gate),
        release = json!(release)
    );
    std::fs::write(&proxy, script).unwrap();
    std::fs::set_permissions(&proxy, std::fs::Permissions::from_mode(0o755)).unwrap();
    let bridge = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.runtime/sdable-mcp-host.mjs");
    let logs = root.path().join("connector-logs");
    let log = logs.join("app-server.log");
    let mut config =
        codex_acp_launch_config(Path::new("node"), &instrumented, &proxy, &bridge, None);
    config
        .environment
        .insert("APP_SERVER_LOGS".into(), logs.into_os_string());
    let host = AcpHost::start(config).unwrap();
    let (cancel_sender, cancel_receiver) = mpsc::channel();
    let cancellation_log = log.clone();
    let release_worker = thread::spawn(move || {
        let deadline = Instant::now() + Duration::from_secs(20);
        while !gate.exists() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(10));
        }
        let reached = gate.exists();
        cancel_sender.send(()).unwrap();
        wait_for_connector_event(&cancellation_log, "[SYS] Prompt request cancelled");
        std::fs::write(release, "released").unwrap();
        reached
    });
    let result = host.run_turn(
        "gated",
        AgentTurnRequest {
            image_offsets: &[],
            elicitation_handler: None,
            cwd: root.path(),
            prompt: "Reply OK. Do not use tools.",
            provider_title: None,
            provider_session_id: None,
            fork_before_turn_id: None,
            permission_mode: agents::AgentPermissionMode::default(),
            permission_handler: None,

            writable_roots: &[],
            model: None,
            reasoning_effort: None,
            service_tier: None,
            images: &[],
            cancel: cancel_receiver,
            dynamic_tools: &[],
        },
        &mut || Ok(()),
        &mut |_| {},
    );
    assert!(
        release_worker.join().unwrap(),
        "must reach actual preparation gate"
    );
    let output = result.expect("official connector settles preparation cancellation");
    assert!(output.interrupted);
    wait_for_connector_event(&log, "[SYS] TEST inner sendPrompt settled");
    let requests = std::fs::read_to_string(methods).unwrap();
    assert!(
        !requests.lines().any(|line| line == "\"turn/start\""),
        "cancelled preparation must not start a model Turn after release: {requests}"
    );
    eprintln!(
        "PASS observation-instrumented official Codex connector: held preparation response, cancelled, released response, observed inner sendPrompt settled, no upstream turn/start"
    );
}

fn wait_for_connector_event(log: &Path, event: &str) {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        if std::fs::read_to_string(log)
            .unwrap_or_default()
            .contains(event)
        {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "official connector did not emit {event}"
        );
        thread::sleep(Duration::from_millis(10));
    }
}
