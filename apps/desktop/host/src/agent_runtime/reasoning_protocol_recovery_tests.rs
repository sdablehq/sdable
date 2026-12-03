#![cfg(test)]
use super::*;
use sdable_core::session::{SessionActivityKind, SessionMessagePart, SessionMessagePhase};

const LOCAL_SESSION: &str = "reasoning-protocol-local";
const PROVIDER_SESSION: &str = "reasoning-protocol-session";

#[test]
fn ambiguous_reasoning_closes_stdio_request_retains_history_and_allows_recovery() {
    check_protocol_recovery(
        "ambiguous",
        "ACP omitted reasoning channel is ambiguous for the same messageId",
    );
}

#[test]
fn malformed_supported_reasoning_closes_stdio_request_and_allows_recovery() {
    check_protocol_recovery("malformed", "ACP Sdable reasoning kind is invalid");
}

#[test]
fn conflicting_phase_closes_stdio_request_retains_history_and_allows_recovery() {
    check_protocol_recovery("phase", "phase conflicts");
}

fn check_protocol_recovery(case: &str, diagnostic: &str) {
    let directory = tempfile::tempdir().unwrap();
    let cli = directory.path().join("controlled-acp.mjs");
    std::fs::write(&cli, r#"
import {appendFileSync, existsSync, readFileSync, writeFileSync} from 'node:fs';
import {createInterface} from 'node:readline';
const file = new URL('./provider-history.json', import.meta.url);
const log = new URL('./requests.jsonl', import.meta.url);
const wire = new URL('./wire-responses.jsonl', import.meta.url);
const send = value => { const line = JSON.stringify(value) + '\n'; appendFileSync(wire,line); process.stdout.write(line); };
const configOptions = [{id:'mode',category:'mode',type:'select',currentValue:'read-only',options:[{value:'agent',name:'Agent'}]}];
const history = () => existsSync(file) ? JSON.parse(readFileSync(file,'utf8')) : [];
createInterface({input:process.stdin}).on('line', line => {
 const req = JSON.parse(line);
 appendFileSync(log, JSON.stringify({method:req.method,id:req.id}) + '\n');
 const reply = result => send({jsonrpc:'2.0',id:req.id,result});
 const emit = update => send({jsonrpc:'2.0',method:'session/update',params:{sessionId:req.params.sessionId,update}});
 const observed = update => { writeFileSync(file,JSON.stringify([...history(),update])); emit(update); };
 const thought = (id,text,reasoning) => ({sessionUpdate:'agent_thought_chunk',messageId:id,content:{type:'text',text},_meta:{sdable:{reasoning}}});
 const prose = (id,text,value) => ({sessionUpdate:'agent_message_chunk',messageId:id,content:{type:'text',text},_meta:{sdable:{messagePhase:{version:1,value}}}});
 if(req.method === 'initialize') reply({protocolVersion:1,agentInfo:{name:'@agentclientprotocol/codex-acp',version:'controlled-test'},agentCapabilities:{loadSession:true}});
 else if(req.method === 'session/new') reply({sessionId:'reasoning-protocol-session',configOptions});
 else if(req.method === 'session/set_config_option') reply({configOptions:[{...configOptions[0],id:req.params.configId,currentValue:req.params.value}]});
 else if(req.method === 'session/load') {
  for(const update of history()) emit(update);
  reply({sessionId:req.params.sessionId,configOptions});
 } else if(req.method === 'session/prompt') {
  const mode = req.params.prompt.map(block => block.text ?? '').join('');
  if(mode === 'recovery') {
   observed(thought('recovery-item','Recovered summary',{version:1,kind:'summary'}));
   observed(prose('recovery-answer','Recovered answer','finalAnswer'));
  } else {
   observed(thought('reasoning-item','Observed summary',{version:1,kind:'summary'}));
   observed(thought('reasoning-item','Observed raw',{version:1,kind:'raw'}));
   observed(prose('progress','Observed commentary','commentary'));
   if(mode === 'phase') emit(prose('progress','REJECTED TEXT','finalAnswer'));
   else {
    const bad = thought('reasoning-item','REJECTED TEXT',mode === 'ambiguous' ? null : {version:1,kind:false});
    emit(bad);
   }
   // A queued successful response cannot turn an earlier protocol error into success.
  }
  reply({stopReason:'end_turn'});
 } else if(req.id != null) reply({});
});
"#).unwrap();
    acp_profiles::install_fixture_managed_entry(directory.path());
    let controller = SessionController::default();
    let runtime = &controller.runtime;
    runtime
        .prepare(
            "codex",
            Path::new("/bin/true"),
            None,
            Some(Path::new("node")),
            Some(&cli),
            Some(&directory.path().join("mcp.mjs")),
            None,
        )
        .unwrap();
    let host = runtime.acp.lock().unwrap()["codex"].clone();
    let initial_server = host
        .ensure_session_server(LOCAL_SESSION, "", agents::AgentPermissionMode::default())
        .unwrap();
    let initial_instance = initial_server.process.instance_id.clone();
    let mut snapshots = vec![];
    let failure = run_request(runtime, directory.path(), case, &mut snapshots).unwrap_err();
    assert!(failure.outcome_unknown, "{failure:?}");
    assert!(failure.message.contains(diagnostic), "{failure:?}");
    assert!(
        !initial_server.is_alive(),
        "invalid response closes its connection"
    );
    let observed = &snapshots
        .last()
        .expect("valid updates reached live callback")
        .parts;
    assert_observed_parts(observed);
    assert!(
        observed
            .iter()
            .all(|part| part.status == SessionMessagePartStatus::Running)
    );

    let requests_before = prompt_count(directory.path());
    let AgentHistoryReadResult::Replay(replayed) = runtime
        .read_full_history(
            "codex",
            LOCAL_SESSION,
            PROVIDER_SESSION,
            directory.path(),
            "",
            agents::AgentPermissionMode::default(),
        )
        .unwrap()
    else {
        panic!("controlled loadSession must return history replay")
    };
    assert_eq!(prompt_count(directory.path()), requests_before);
    let replay_parts = replayed
        .iter()
        .flat_map(|message| message.event.parts.clone())
        .collect::<Vec<_>>();
    assert_observed_parts(&replay_parts);
    for (live, history) in observed.iter().zip(&replay_parts) {
        assert_eq!(live.id, history.id);
        assert_eq!(live.kind, history.kind);
        assert_eq!(live.text, history.text);
        assert_eq!(live.activity_kind, history.activity_kind);
        assert_eq!(live.message_phase, history.message_phase);
        assert_eq!(
            history.status,
            if history.kind == SessionMessagePartKind::Reasoning {
                SessionMessagePartStatus::Incomplete
            } else {
                live.status
            }
        );
    }
    let recovered_instance = host
        .ensure_session_server(LOCAL_SESSION, "", agents::AgentPermissionMode::default())
        .unwrap()
        .process
        .instance_id
        .clone();
    assert_ne!(initial_instance, recovered_instance);

    let mut recovery_snapshots = vec![];
    let recovered = run_request(
        runtime,
        directory.path(),
        "recovery",
        &mut recovery_snapshots,
    )
    .expect("new request recovers after protocol failure");
    assert_eq!(
        recovered.provider_session_id.as_deref(),
        Some(PROVIDER_SESSION)
    );
    assert!(!recovered.interrupted);
    assert_eq!(recovered.assistant_message, "Recovered answer");
    assert_eq!(recovered.parts.len(), 2);
    assert_eq!(recovered.parts[0].text, "Recovered summary");
    assert_eq!(
        recovered.parts[0].activity_kind,
        Some(SessionActivityKind::ReasoningSummary)
    );
    assert_eq!(
        recovered.parts[1].message_phase,
        Some(SessionMessagePhase::FinalAnswer)
    );
    assert!(
        recovered
            .parts
            .iter()
            .all(|part| part.status == SessionMessagePartStatus::Incomplete)
    );
    assert_eq!(prompt_count(directory.path()), requests_before + 1);
    let report = json!({
        "case":case, "diagnostic":failure.message, "outcomeUnknown":failure.outcome_unknown,
        "initialConnectionClosed":!initial_server.is_alive(),
        "recoveryUsesNewConnection":initial_instance != recovered_instance,
        "liveParts":observed, "historyEvents":replayed.iter().map(|message| &message.event).collect::<Vec<_>>(),
        "recoveryParts":recovered.parts, "recoveryAnswer":recovered.assistant_message,
        "requests":std::fs::read_to_string(directory.path().join("requests.jsonl")).unwrap(),
        "wireResponses":std::fs::read_to_string(directory.path().join("wire-responses.jsonl")).unwrap(),
        "limits":"Controlled ACP; Provider-file replay through Host; no Core settlement, SQL, vendor Provider, native UI or OS restart"
    });
    if let Some(output) = std::env::var_os("SDABLE_REASONING_PROTOCOL_OUTPUT_DIR") {
        let output = PathBuf::from(output);
        std::fs::create_dir_all(&output).unwrap();
        std::fs::write(
            output.join(format!("{case}.json")),
            serde_json::to_vec_pretty(&report).unwrap(),
        )
        .unwrap();
    }
    println!("ROUND25_PROTOCOL {}", report);
    runtime.invalidate("codex", || {});
}

fn assert_observed_parts(parts: &[SessionMessagePart]) {
    assert_eq!(parts.len(), 3);
    assert_eq!(parts[0].text, "Observed summary");
    assert_eq!(
        parts[0].activity_kind,
        Some(SessionActivityKind::ReasoningSummary)
    );
    assert_eq!(parts[1].text, "Observed raw");
    assert_eq!(parts[1].activity_kind, Some(SessionActivityKind::Thinking));
    assert_ne!(parts[0].id, parts[1].id);
    assert_eq!(parts[2].text, "Observed commentary");
    assert_eq!(
        parts[2].message_phase,
        Some(SessionMessagePhase::Commentary)
    );
}

fn prompt_count(directory: &Path) -> usize {
    std::fs::read_to_string(directory.join("requests.jsonl"))
        .unwrap()
        .lines()
        .filter(|line| serde_json::from_str::<Value>(line).unwrap()["method"] == "session/prompt")
        .count()
}

fn run_request(
    runtime: &AgentRuntimeSupervisor,
    directory: &Path,
    prompt: &str,
    snapshots: &mut Vec<AgentTurnSnapshot>,
) -> Result<agents::AgentTurnOutput, agents::AgentTurnFailure> {
    let (_sender, cancel) = mpsc::channel();
    runtime.run_turn(
        LOCAL_SESSION,
        "codex",
        AgentTurnRequest {
            image_offsets: &[],
            elicitation_handler: None,
            cwd: directory,
            prompt,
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
            cancel,
            dynamic_tools: &[],
        },
        || Ok(()),
        |snapshot| snapshots.push(snapshot.clone()),
    )
}
