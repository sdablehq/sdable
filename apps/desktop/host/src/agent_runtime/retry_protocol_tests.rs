#![cfg(test)]
use super::*;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

fn fixture(script_body: &str, version: &str) -> (tempfile::TempDir, AcpHost) {
    fixture_for(
        "codex",
        AcpProviderId::Codex,
        "@agentclientprotocol/codex-acp",
        script_body,
        version,
    )
}

fn fixture_for(
    adapter_id: &str,
    provider: AcpProviderId,
    agent_name: &str,
    script_body: &str,
    version: &str,
) -> (tempfile::TempDir, AcpHost) {
    let directory = tempfile::tempdir().unwrap();
    let script = directory.path().join("connector.mjs");
    std::fs::write(
        &script,
        script_body
            .replace("__VERSION__", version)
            .replace("__AGENT_NAME__", agent_name),
    )
    .unwrap();
    let cli = directory.path().join("run-connector");
    std::fs::write(
        &cli,
        format!("#!/bin/sh\nexec node {}\n", script.to_string_lossy()),
    )
    .unwrap();
    let mut permissions = std::fs::metadata(&cli).unwrap().permissions();
    permissions.set_mode(0o755);
    std::fs::set_permissions(&cli, permissions).unwrap();

    let host = AcpHost::start(AcpLaunchConfig {
        adapter_id: adapter_id.into(),
        display_name: adapter_id.into(),
        provider,
        profile_executable: PathBuf::from("node"),
        program: PathBuf::from("node"),
        node_runtime: Some(PathBuf::from("node")),
        args: vec![script.into_os_string()],
        current_dir: directory.path().to_path_buf(),
        environment: BTreeMap::new(),
        removed_environment: BTreeSet::new(),
        default_model: String::new(),
        mcp_launcher: None,
    })
    .unwrap();
    (directory, host)
}

fn request<'a>(prompt: &'a str, cancel: mpsc::Receiver<()>) -> AgentTurnRequest<'a> {
    AgentTurnRequest {
        image_offsets: &[],
        cwd: Path::new("/tmp"),
        prompt,
        provider_title: None,
        provider_session_id: None,
        fork_before_turn_id: None,
        permission_mode: agents::AgentPermissionMode::RequestApproval,
        permission_handler: None,
        elicitation_handler: None,
        writable_roots: &[],
        model: Some(""),
        reasoning_effort: None,
        service_tier: None,
        images: &[],
        cancel,
        dynamic_tools: &[],
    }
}

fn run(
    host: &AcpHost,
    prompt: &str,
    retries: &mut Vec<Option<agents::InternalRetry>>,
) -> Result<AgentTurnOutput, agents::AgentTurnFailure> {
    let (_sender, cancel) = mpsc::channel();
    host.run_turn(
        "session",
        request(prompt, cancel),
        &mut || Ok(()),
        &mut |snapshot| retries.push(snapshot.internal_retry.clone()),
    )
}

fn run_collecting(
    host: &AcpHost,
    prompt: &str,
    retries: &mut Vec<Option<agents::InternalRetry>>,
    visible: &mut String,
) -> Result<AgentTurnOutput, agents::AgentTurnFailure> {
    let (_sender, cancel) = mpsc::channel();
    host.run_turn(
        "session",
        request(prompt, cancel),
        &mut || Ok(()),
        &mut |snapshot| {
            retries.push(snapshot.internal_retry.clone());
            *visible = snapshot.assistant_text();
        },
    )
}

const CONNECTOR: &str = r#"
import { createInterface } from 'node:readline';
import { appendFileSync } from 'node:fs';
const send = value => process.stdout.write(JSON.stringify(value) + '\n');
let selected = {model: '', mode: 'read-only'};
let activePrompt = null;
const configOptions = () => [
  {id:'model',category:'model',type:'select',currentValue:selected.model,options:[{value:'',name:'Default'}]},
  {id:'mode',category:'mode',type:'select',currentValue:selected.mode,options:[{value:'read-only',name:'Read only'},{value:'agent',name:'Agent'},{value:'default',name:'Default'}]}
];
const current = 'connector-session';
createInterface({input:process.stdin}).on('line', line => {
  const request = JSON.parse(line);
  if (request.method === 'initialize') {
    send({jsonrpc:'2.0',id:request.id,result:{
      protocolVersion:1,
      agentInfo:{name:'__AGENT_NAME__',version:'__VERSION__'},
      agentCapabilities:{}
    }});
  } else if (request.method === 'session/new') {
    send({jsonrpc:'2.0',id:request.id,result:{sessionId:current,configOptions:configOptions()}});
  } else if (request.method === 'session/set_config_option') {
    selected = {...selected, [request.params.configId]: request.params.value};
    send({jsonrpc:'2.0',id:request.id,result:{configOptions:configOptions()}});
  } else if (request.method === 'session/prompt') {
    appendFileSync('requests.log', JSON.stringify({id:request.id}) + '\n');
    activePrompt = request.id;
    const text = request.params.prompt.map(part => part.text ?? '').join('');
    if (text.includes('retry-then-fail')) {
      send({jsonrpc:'2.0',method:'session/update',params:{sessionId:current,update:{sessionUpdate:'agent_message_chunk',content:{type:'text',text:'partial before failure'}}}});
      send({jsonrpc:'2.0',method:'session/update',params:{sessionId:current,update:{sessionUpdate:'session_info_update',_meta:{jetbrains:{air:{sessionFailure:{id:'turn:error',revision:1,category:'service',severity:'warning',title:'Reconnecting to Codex',actions:[],retrying:true}}}}}}});
      send({jsonrpc:'2.0',id:request.id,result:{stopReason:'end_turn',_meta:{jetbrains:{air:{sessionFailure:{id:'turn:error',revision:2,category:'service',severity:'error',title:'Connection to Codex was lost',details:'after two attempts',actions:['retry']}}}}}});
    } else if (text.includes('retry-then-success')) {
      send({jsonrpc:'2.0',method:'session/update',params:{sessionId:current,update:{sessionUpdate:'session_info_update',_meta:{jetbrains:{air:{sessionFailure:{id:'turn:error',revision:1,category:'service',severity:'warning',title:'Reconnecting to Codex',actions:[],retrying:true}}}}}}});
      send({jsonrpc:'2.0',method:'session/update',params:{sessionId:current,update:{sessionUpdate:'agent_message_chunk',content:{type:'text',text:'recovered output'}}}});
      send({jsonrpc:'2.0',id:request.id,result:{stopReason:'end_turn'}});
    } else if (text.includes('retry-then-empty-fail')) {
      send({jsonrpc:'2.0',id:request.id,result:{stopReason:'end_turn',_meta:{jetbrains:{air:{sessionFailure:{id:'turn:error',revision:2,category:'service',severity:'error',title:'',actions:[]}}}}}});
    } else if (text.includes('retry-then-cancel')) {
      send({jsonrpc:'2.0',method:'session/update',params:{sessionId:current,update:{sessionUpdate:'agent_message_chunk',content:{type:'text',text:'partial before stop'}}}});
      send({jsonrpc:'2.0',method:'session/update',params:{sessionId:current,update:{sessionUpdate:'session_info_update',_meta:{jetbrains:{air:{sessionFailure:{id:'turn:error',revision:1,category:'service',severity:'warning',title:'Reconnecting to Codex',actions:[],retrying:true}}}}}}});
      // A late duplicate after the cancellation must not reach a later Turn.
      setTimeout(() => send({jsonrpc:'2.0',method:'session/update',params:{sessionId:current,update:{sessionUpdate:'session_info_update',_meta:{jetbrains:{air:{sessionFailure:{id:'turn:error',revision:1,category:'service',severity:'warning',title:'Reconnecting to Codex',actions:[],retrying:true}}}}}}}), 80);
    } else if (text.includes('retry-then-duplicate')) {
      const warning = {jsonrpc:'2.0',method:'session/update',params:{sessionId:current,update:{sessionUpdate:'session_info_update',_meta:{jetbrains:{air:{sessionFailure:{id:'turn:error',revision:1,category:'service',severity:'warning',title:'Reconnecting to Codex',actions:[],retrying:true}}}}}}};
      send(warning);
      send(warning);
      send({jsonrpc:'2.0',method:'session/update',params:{sessionId:current,update:{sessionUpdate:'agent_message_chunk',content:{type:'text',text:'once'}}}});
      send({jsonrpc:'2.0',id:request.id,result:{stopReason:'end_turn'}});
    } else if (text.includes('retry-then-disconnect')) {
      send({jsonrpc:'2.0',method:'session/update',params:{sessionId:current,update:{sessionUpdate:'agent_message_chunk',content:{type:'text',text:'partial before disconnect'}}}});
      send({jsonrpc:'2.0',method:'session/update',params:{sessionId:current,update:{sessionUpdate:'session_info_update',_meta:{jetbrains:{air:{sessionFailure:{id:'turn:error',revision:1,category:'service',severity:'warning',title:'Reconnecting to Codex',actions:[],retrying:true}}}}}}});
      setTimeout(() => process.exit(0), 30);
    } else if (text.includes('claude-api-retry-ok')) {
      send({jsonrpc:'2.0',method:'_claude/sdkMessage',params:{sessionId:current,message:{type:'system',subtype:'api_retry',attempt:2,max_retries:4,error_status:429,error:'rate_limit_error'}}});
      send({jsonrpc:'2.0',method:'session/update',params:{sessionId:current,update:{sessionUpdate:'agent_message_chunk',content:{type:'text',text:'claude recovered'}}}});
      send({jsonrpc:'2.0',id:request.id,result:{stopReason:'end_turn'}});
    } else if (text.includes('claude-api-retry-final-failure')) {
      send({jsonrpc:'2.0',method:'_claude/sdkMessage',params:{sessionId:current,message:{type:'system',subtype:'api_retry',attempt:3,max_retries:3,error_status:null,error:'overloaded'}}});
      send({jsonrpc:'2.0',id:request.id,result:{stopReason:'end_turn',_meta:{jetbrains:{air:{sessionFailure:{id:'turn:error',revision:2,category:'service',severity:'error',title:'Claude overloaded',actions:[]}}}}}});
    } else if (text.includes('claude-advisory')) {
      send({jsonrpc:'2.0',method:'session/update',params:{sessionId:current,update:{sessionUpdate:'session_info_update',_meta:{jetbrains:{air:{sessionFailure:{id:'session:notice:1',revision:1,category:'advisory',severity:'warning',title:'Model fallback applied',actions:[]}}}}}}});
      send({jsonrpc:'2.0',id:request.id,result:{stopReason:'end_turn'}});
    } else if (text.includes('advisory')) {
      send({jsonrpc:'2.0',method:'session/update',params:{sessionId:current,update:{sessionUpdate:'session_info_update',_meta:{jetbrains:{air:{sessionFailure:{id:'session:notice:1',revision:1,category:'unknown',severity:'warning',title:'Heads up: long thread',actions:[]}}}}}}});
      send({jsonrpc:'2.0',id:request.id,result:{stopReason:'end_turn'}});
    } else if (text.includes('opencode-retry')) {
      send({jsonrpc:'2.0',method:'session/update',params:{sessionId:current,update:{sessionUpdate:'session_info_update',_meta:{'opencode/retry':{attempt:1,nextRetryAt:'2026-10-02T12:00:05.000Z',error:{type:'provider.rate-limit',message:'Rate limit exceeded',status:429}}}}}});
      send({jsonrpc:'2.0',method:'session/update',params:{sessionId:current,update:{sessionUpdate:'agent_message_chunk',content:{type:'text',text:'ordinary output'}}}});
      send({jsonrpc:'2.0',id:request.id,result:{stopReason:'end_turn'}});
    } else {
      send({jsonrpc:'2.0',id:request.id,result:{stopReason:'end_turn'}});
    }
  } else if (request.method === 'session/cancel') {
    if (activePrompt !== null) {
      send({jsonrpc:'2.0',id:activePrompt,result:{stopReason:'cancelled'}});
      activePrompt = null;
    }
  } else if (request.id != null) {
    send({jsonrpc:'2.0',id:request.id,result:{}});
  }
});
"#;

#[test]
fn final_response_failure_settles_failed_and_clears_the_wait() {
    let (directory, host) = fixture(CONNECTOR, "1.12.0-sdable.6");
    let mut retries = Vec::new();
    let mut visible = String::new();
    let failure = run_collecting(&host, "retry-then-fail", &mut retries, &mut visible).unwrap_err();

    assert!(!failure.outcome_unknown);
    assert!(failure.message.contains("Connection to Codex was lost"));
    assert_eq!(
        visible, "partial before failure",
        "already produced output is kept"
    );
    assert!(
        failure
            .error
            .as_error()
            .source()
            .is_some_and(|source| source.to_string().contains("category=service")),
        "the explicit failure keeps its native category and incident identity"
    );
    assert_eq!(
        std::fs::read_to_string(directory.path().join("requests.log"))
            .unwrap()
            .lines()
            .count(),
        1,
        "the failure never dispatches the Prompt again"
    );
    assert!(retries.contains(&Some(agents::InternalRetry {
        reason: "Reconnecting to Codex".into(),
        attempt: None,
        max_attempts: None,
        next_retry_at: None,
    })));
    assert_eq!(retries.last(), Some(&None));

    let next = run(&host, "plain", &mut Vec::new()).unwrap();
    assert!(next.assistant_message.is_empty());
    assert_eq!(
        std::fs::read_to_string(directory.path().join("requests.log"))
            .unwrap()
            .lines()
            .count(),
        2,
        "the failure kept the existing transport without re-dispatching the failed Prompt"
    );
}

#[test]
fn retry_wait_clears_on_recovered_output_and_the_same_turn_succeeds() {
    let (_directory, host) = fixture(CONNECTOR, "1.12.0-sdable.6");
    let mut retries = Vec::new();
    let output = run(&host, "retry-then-success", &mut retries).unwrap();

    assert_eq!(output.assistant_message, "recovered output");
    assert!(retries.contains(&Some(agents::InternalRetry {
        reason: "Reconnecting to Codex".into(),
        attempt: None,
        max_attempts: None,
        next_retry_at: None,
    })));
    assert_eq!(retries.last(), Some(&None));
}

#[test]
fn ordinary_typed_advisory_is_visible_and_not_a_retry_wait() {
    let (_directory, host) = fixture(CONNECTOR, "1.12.0-sdable.6");
    let mut retries = Vec::new();
    let mut visible = String::new();
    let output = run_collecting(&host, "advisory", &mut retries, &mut visible).unwrap();

    assert_eq!(
        output.assistant_message, "Heads up: long thread",
        "declaring typed failures must not hide ordinary warnings"
    );
    assert!(
        visible.contains("Heads up: long thread"),
        "the live Turn snapshot carries the warning to the history/UI owner"
    );
    assert!(retries.iter().all(Option::is_none));
}

#[test]
fn duplicate_retry_warning_only_publishes_once() {
    let (_directory, host) = fixture(CONNECTOR, "1.12.0-sdable.6");
    let mut retries = Vec::new();
    let output = run(&host, "retry-then-duplicate", &mut retries).unwrap();

    assert_eq!(output.assistant_message, "once");
    assert_eq!(
        retries.iter().filter(|retry| retry.is_some()).count(),
        1,
        "the identical notification is idempotent"
    );
    assert_eq!(retries.last(), Some(&None));
}

#[test]
fn an_older_typed_failure_connector_keeps_ordinary_warnings_visible() {
    let (_directory, host) = fixture(CONNECTOR, "1.12.0-sdable.5");
    let mut retries = Vec::new();
    let mut visible = String::new();
    let output = run_collecting(&host, "advisory", &mut retries, &mut visible).unwrap();

    assert_eq!(output.assistant_message, "Heads up: long thread");
    assert!(visible.contains("Heads up: long thread"));
    assert!(retries.iter().all(Option::is_none));
}

#[test]
fn an_older_connector_keeps_retry_text_visible_without_inferring_a_wait() {
    let (_directory, host) = fixture(CONNECTOR, "1.12.0-sdable.5");
    let mut retries = Vec::new();
    let output = run(&host, "retry-then-success", &mut retries).unwrap();

    assert!(output.assistant_message.contains("Reconnecting to Codex"));
    assert!(output.assistant_message.contains("recovered output"));
    assert!(
        retries.iter().all(Option::is_none),
        "the retrying marker is only verified for the derived sdable.6+ build"
    );
}

#[test]
fn an_unverified_connector_version_keeps_the_ordinary_turn_path() {
    let (_directory, host) = fixture(CONNECTOR, "1.11.9");
    let mut retries = Vec::new();
    let output = run(&host, "retry-then-success", &mut retries).unwrap();

    assert_eq!(output.assistant_message, "recovered output");
    assert!(retries.iter().all(Option::is_none));
}

#[test]
fn claude_advisory_is_visible_and_not_a_retry_wait() {
    let (_directory, host) = fixture_for(
        "claude",
        AcpProviderId::Claude,
        "@agentclientprotocol/claude-agent-acp",
        CONNECTOR,
        "0.79.0",
    );
    let mut retries = Vec::new();
    let mut visible = String::new();
    let output = run_collecting(&host, "claude-advisory", &mut retries, &mut visible).unwrap();

    assert_eq!(output.assistant_message, "Model fallback applied");
    assert!(visible.contains("Model fallback applied"));
    assert!(retries.iter().all(Option::is_none));
}

#[test]
fn stop_during_the_wait_uses_the_existing_cancel_path_and_keeps_prior_output() {
    let (directory, host) = fixture(CONNECTOR, "1.12.0-sdable.6");
    let mut retries = Vec::new();
    let (cancel, receiver) = mpsc::channel();
    let mut requested = false;
    let output = host
        .run_turn(
            "session",
            request("retry-then-cancel", receiver),
            &mut || Ok(()),
            &mut |snapshot| {
                retries.push(snapshot.internal_retry.clone());
                if !requested && snapshot.internal_retry.is_some() {
                    requested = true;
                    cancel.send(()).unwrap();
                }
            },
        )
        .unwrap();

    assert!(output.interrupted);
    assert_eq!(output.assistant_message, "partial before stop");
    assert_eq!(
        std::fs::read_to_string(directory.path().join("requests.log"))
            .unwrap()
            .lines()
            .count(),
        1,
        "stopping the wait never re-dispatches the Prompt"
    );
    assert!(retries.contains(&Some(agents::InternalRetry {
        reason: "Reconnecting to Codex".into(),
        attempt: None,
        max_attempts: None,
        next_retry_at: None,
    })));
    assert_eq!(retries.last(), Some(&None));

    std::thread::sleep(std::time::Duration::from_millis(200));
    assert_eq!(retries.last(), Some(&None));
    assert_eq!(
        std::fs::read_to_string(directory.path().join("requests.log"))
            .unwrap()
            .lines()
            .count(),
        1
    );
    let mut next_retries = Vec::new();
    let next = run(&host, "plain", &mut next_retries).unwrap();
    assert!(next.assistant_message.is_empty());
    assert!(
        next_retries.iter().all(Option::is_none),
        "the late cancelled-Turn notice does not become the next Turn's wait"
    );
    assert_eq!(
        std::fs::read_to_string(directory.path().join("requests.log"))
            .unwrap()
            .lines()
            .count(),
        2
    );
}

#[test]
fn losing_the_process_during_the_wait_keeps_unknown_and_ends_the_wait() {
    let (_directory, host) = fixture(CONNECTOR, "1.12.0-sdable.6");
    let mut retries = Vec::new();
    let failure = run(&host, "retry-then-disconnect", &mut retries).unwrap_err();

    assert!(
        failure.outcome_unknown,
        "no terminal result proves the Turn outcome"
    );
    assert!(retries.contains(&Some(agents::InternalRetry {
        reason: "Reconnecting to Codex".into(),
        attempt: None,
        max_attempts: None,
        next_retry_at: None,
    })));
    assert_eq!(retries.last(), Some(&None));
}

#[test]
fn an_explicit_terminal_error_without_a_title_still_fails_the_turn() {
    let (_directory, host) = fixture(CONNECTOR, "1.12.0-sdable.6");
    let mut retries = Vec::new();
    let failure = run(&host, "retry-then-empty-fail", &mut retries).unwrap_err();

    assert!(!failure.outcome_unknown);
    assert!(
        failure
            .message
            .contains("Agent reported a terminal failure")
    );
    assert!(retries.iter().all(Option::is_none));
}

#[test]
fn claude_api_retry_progress_clears_on_recovered_output_in_the_same_turn() {
    let (_directory, host) = fixture_for(
        "claude",
        AcpProviderId::Claude,
        "@agentclientprotocol/claude-agent-acp",
        CONNECTOR,
        "0.79.0",
    );
    let mut retries = Vec::new();
    let output = run(&host, "claude-api-retry-ok", &mut retries).unwrap();

    assert_eq!(output.assistant_message, "claude recovered");
    assert!(retries.contains(&Some(agents::InternalRetry {
        reason: "rate_limit_error".into(),
        attempt: Some(2),
        max_attempts: Some(4),
        next_retry_at: None,
    })));
    assert_eq!(retries.last(), Some(&None));
}

#[test]
fn claude_terminal_retry_failure_is_not_rewritten_as_an_end_turn_success() {
    let (_directory, host) = fixture_for(
        "claude",
        AcpProviderId::Claude,
        "@agentclientprotocol/claude-agent-acp",
        CONNECTOR,
        "0.79.0",
    );
    let mut retries = Vec::new();
    let failure = run(&host, "claude-api-retry-final-failure", &mut retries).unwrap_err();

    assert!(!failure.outcome_unknown);
    assert!(failure.message.contains("Claude overloaded"));
    assert_eq!(retries.last(), Some(&None));
}

#[test]
fn an_opencode_development_contract_never_becomes_a_retry_wait() {
    let (_directory, host) = fixture_for(
        "opencode",
        AcpProviderId::OpenCode,
        "OpenCode",
        CONNECTOR,
        "1.19.5",
    );
    let mut retries = Vec::new();
    let output = run(&host, "opencode-retry", &mut retries).unwrap();

    assert_eq!(output.assistant_message, "ordinary output");
    assert!(retries.iter().all(Option::is_none));
}
