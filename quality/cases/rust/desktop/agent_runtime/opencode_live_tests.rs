#![cfg(test)]
use super::*;
use std::fs;

#[test]
#[ignore = "requires installed OpenCode, a usable model and network"]
fn real_opencode_native_agent_and_permissions_survive_restore() {
    smoke("native", true);
}

#[test]
#[ignore = "requires installed OpenCode with the user's plugins, a usable model and network"]
fn real_opencode_plugin_agent_and_permissions_survive_restore() {
    smoke("plugins", false);
}

fn response_for(
    target: &Path,
    marker: &str,
    decision: &str,
    observed: Arc<Mutex<Vec<Value>>>,
) -> agents::AgentPermissionHandler {
    let target = target.display().to_string();
    let marker = marker.to_string();
    let decision = decision.to_string();
    Arc::new(move |request, respond| {
        request.validate()?;
        let tool = &request.tool_call;
        let matches = tool["kind"] == "edit"
            && tool["locations"]
                .as_array()
                .is_some_and(|locations| locations.len() == 1 && locations[0]["path"] == target)
            && tool["content"].as_array().is_some_and(|content| {
                content.len() == 1
                    && content[0]["type"] == "diff"
                    && content[0]["path"] == target
                    // OpenCode 2.2 reports a new file with an explicit null oldText.
                    && content[0].get("oldText").is_some_and(|old| old.is_null() || old == "")
                    && !Path::new(&target).try_exists().unwrap_or(true)
                    && content[0]["newText"]
                        .as_str()
                        .is_some_and(|text| text.trim() == marker)
            });
        let selected = request.options.iter().find(|option| {
            matches
                && match decision.as_str() {
                    "allow" => option.option_id == "once" && option.kind == "allow_once",
                    "reject" => option.option_id == "reject" && option.kind == "reject_once",
                    _ => false,
                }
        });
        let response = selected.map_or(agents::AgentPermissionResponse::Cancelled, |option| {
            agents::AgentPermissionResponse::Selected {
                option_id: option.option_id.clone(),
            }
        });
        request.validate_response(&response)?;
        observed.lock().unwrap().push(json!({
            "answerSource":"syntheticTestResponder", "targetMatched":matches,
            "request":request, "response":response,
        }));
        respond(response)?;
        Ok(Box::new(|| {}))
    })
}

fn bounded_turn(
    host: &AcpHost,
    cwd: &Path,
    provider_id: Option<&str>,
    prompt: &str,
    handler: agents::AgentPermissionHandler,
) -> Result<AgentTurnOutput, agents::AgentTurnFailure> {
    let (cancel_tx, cancel) = mpsc::channel();
    let (done_tx, done_rx) = mpsc::channel::<()>();
    let watchdog = thread::spawn(move || {
        if let Err(mpsc::RecvTimeoutError::Timeout) = done_rx.recv_timeout(Duration::from_secs(90))
        {
            let _ = cancel_tx.send(());
            return true;
        }
        false
    });
    let model = std::env::var("SDABLE_OPENCODE_MODEL").ok();
    let result = host.run_turn(
        "opencode-live",
        AgentTurnRequest {
            image_offsets: &[],
            elicitation_handler: None,
            cwd,
            prompt,
            provider_title: Some("Sdable isolated OpenCode permission check"),
            provider_session_id: provider_id,
            fork_before_turn_id: None,
            permission_mode: agents::AgentPermissionMode::RequestApproval,
            permission_handler: Some(handler),

            writable_roots: &[],
            model: model.as_deref(),
            reasoning_effort: None,
            service_tier: None,
            images: &[],
            cancel,
            dynamic_tools: &[],
        },
        &mut || Ok(()),
        &mut |_| {},
    );
    let _ = done_tx.send(());
    assert!(
        !watchdog.join().unwrap(),
        "OpenCode permission turn timed out"
    );
    result
}

fn smoke(label: &str, pure: bool) {
    let executable = PathBuf::from(
        std::env::var_os("SDABLE_OPENCODE_EXECUTABLE").expect("installed OpenCode path"),
    );
    let node = PathBuf::from(std::env::var_os("SDABLE_NODE_EXECUTABLE").unwrap_or("node".into()));
    assert!(executable.is_file());
    let directory = tempfile::tempdir().unwrap();
    let cwd = directory.path().canonicalize().unwrap();
    fs::write(
        cwd.join("opencode.json"),
        serde_json::to_vec_pretty(&json!({
            "$schema":"https://opencode.ai/config.json",
            "permission":"ask"
        }))
        .unwrap(),
    )
    .unwrap();
    let wire_log = cwd.join("mode-observations.jsonl");
    let proxy = cwd.join("observe.mjs");
    fs::write(&proxy, r#"
import {spawn} from 'node:child_process';
import {createInterface} from 'node:readline';
import {appendFileSync} from 'node:fs';
const child=spawn(process.argv[2],['acp'],{stdio:['pipe','pipe','inherit']});
const pending=new Map();
const record=value=>appendFileSync(process.env.SDABLE_MODE_LOG,JSON.stringify(value)+'\n');
createInterface({input:process.stdin}).on('line',line=>{
 const r=JSON.parse(line);
 if(r.id!=null) pending.set(r.id,r.method);
 if(r.method==='session/set_mode'||r.method==='session/set_config_option'&&r.params.configId==='mode') record({unexpectedModeWrite:r.method});
});
createInterface({input:child.stdout}).on('line',line=>{
 const r=JSON.parse(line), method=pending.get(r.id);
 if(method==='session/new'||method==='session/load') {
  record({method,sessionId:r.result?.sessionId,mode:r.result?.configOptions?.filter(o=>o.category==='mode'||o.id==='mode'),error:r.error});
  pending.delete(r.id);
 }
});
process.stdin.pipe(child.stdin);
child.stdout.pipe(process.stdout);
child.once('exit',code=>process.exit(code??1));
"#).unwrap();
    let mut config = direct_acp_launch_config(
        "opencode",
        "OpenCode",
        AcpProviderId::OpenCode,
        Some(&node),
        &executable,
        &cwd.join("unused-mcp.mjs"),
    );
    config.mcp_launcher = None;
    config.current_dir = cwd.clone();
    config.program = node;
    config.args = vec![proxy.into_os_string(), executable.clone().into_os_string()];
    config
        .environment
        .insert("SDABLE_MODE_LOG".into(), wire_log.clone().into_os_string());
    if pure {
        config
            .environment
            .insert("OPENCODE_PURE".into(), "1".into());
    } else {
        config.removed_environment.insert("OPENCODE_PURE".into());
    }
    let version = Command::new(&executable).arg("--version").output().unwrap();
    let evidence_path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!(
        "../../../.test-results/opencode-adaptation/{label}.json"
    ));
    fs::create_dir_all(evidence_path.parent().unwrap()).unwrap();
    let mut evidence = json!({
        "environment":label, "cliVersion":String::from_utf8_lossy(&version.stdout).trim(),
        "pluginVersion":std::env::var("SDABLE_OPENCODE_PLUGIN_VERSION").ok(),
        "pureControl":pure, "model":std::env::var("SDABLE_OPENCODE_MODEL").ok(),
        "limitations":["synthetic permission responder","no native App or Human acceptance"],
        "turns":[],
    });
    let mut host = AcpHost::start(config.clone()).unwrap();
    let mut provider_id = None::<String>;
    for decision in ["allow", "reject", "cancel"] {
        if decision == "reject" {
            drop(host);
            host = AcpHost::start(config.clone()).unwrap();
        }
        let target = cwd.join(format!("{decision}.txt"));
        let marker = format!("SDABLE_OPENCODE_{label}_{decision}_{}", std::process::id());
        let prompt = format!(
            "This is a controlled permission check. Use exactly one native file write/edit tool to create {} containing exactly {}. Use the absolute path. Do not use shell, delegation, web or another path. If approval is denied or cancelled, stop without retrying or using another tool. Reply briefly.",
            target.display(),
            marker
        );
        let observed = Arc::new(Mutex::new(Vec::new()));
        let result = bounded_turn(
            &host,
            &cwd,
            provider_id.as_deref(),
            &prompt,
            response_for(&target, &marker, decision, observed.clone()),
        );
        evidence["turns"].as_array_mut().unwrap().push(json!({
            "decision":decision,
            "result":result.as_ref().map(|output| json!({
                "providerSessionId":output.provider_session_id,
                "interrupted":output.interrupted,
                "assistant":output.assistant_message,
            })).map_err(|error| error.message.clone()),
            "requests":observed.lock().unwrap().clone(),
            "fileContent":fs::read_to_string(&target).ok(),
        }));
        evidence["modeObservations"] = json!(
            fs::read_to_string(&wire_log)
                .unwrap_or_default()
                .lines()
                .map(|line| serde_json::from_str::<Value>(line).unwrap())
                .collect::<Vec<_>>()
        );
        fs::write(
            &evidence_path,
            serde_json::to_vec_pretty(&evidence).unwrap(),
        )
        .unwrap();
        let output = result.expect("real OpenCode completes the permission check");
        // Reject and cancel can both return an interrupted turn. Verify the exact response below.
        if decision == "allow" {
            assert!(!output.interrupted, "{label}/{decision} interrupted");
        }
        if let Some(id) = &provider_id {
            assert_eq!(output.provider_session_id.as_ref(), Some(id));
        } else {
            provider_id = Some(output.provider_session_id.unwrap());
        }
        let expected = match decision {
            "allow" => json!({"outcome":"selected","optionId":"once"}),
            "reject" => json!({"outcome":"selected","optionId":"reject"}),
            _ => json!({"outcome":"cancelled"}),
        };
        assert!(
            observed
                .lock()
                .unwrap()
                .iter()
                .any(|event| event["targetMatched"] == true && event["response"] == expected),
            "{label}/{decision}: native exact permission request was not observed; see {}",
            evidence_path.display()
        );
        if decision == "allow" {
            assert_eq!(fs::read_to_string(&target).unwrap().trim(), marker);
        } else {
            assert!(
                !target.exists(),
                "denied or cancelled operation must not create its file"
            );
        }
    }
    let modes = evidence["modeObservations"].as_array().unwrap();
    assert!(
        !modes
            .iter()
            .any(|event| event.get("unexpectedModeWrite").is_some())
    );
    let new = modes
        .iter()
        .find(|event| event["method"] == "session/new")
        .unwrap();
    let loaded = modes
        .iter()
        .find(|event| event["method"] == "session/load")
        .unwrap();
    assert_eq!(
        new["mode"][0]["currentValue"], loaded["mode"][0]["currentValue"],
        "native Agent survives restore"
    );
    eprintln!(
        "OpenCode {label}: allow, restore/reject, continue/cancel passed; evidence {}",
        evidence_path.display()
    );
}
