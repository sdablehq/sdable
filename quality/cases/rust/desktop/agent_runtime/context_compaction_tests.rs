#![cfg(test)]
use super::*;
use sdable_core::session::SessionActivityKind;

#[cfg(unix)]
#[test]
fn context_compaction_crosses_stdio_host_with_terminal_and_missing_terminal() {
    let directory = tempfile::tempdir().unwrap();
    let cli = directory.path().join("connector.mjs");
    std::fs::write(&cli, r#"
import {createInterface} from 'node:readline';
const send = value => process.stdout.write(JSON.stringify(value) + '\n');
createInterface({input:process.stdin}).on('line', line => {
 const req = JSON.parse(line);
 const reply = result => send({jsonrpc:'2.0',id:req.id,result});
 if(req.method === 'initialize') reply({protocolVersion:1,agentInfo:{name:'@agentclientprotocol/codex-acp',version:'fixture'},agentCapabilities:{}});
 else if(req.method === 'session/new') reply({sessionId:'compaction-session',configOptions:[{id:'mode',category:'mode',type:'select',currentValue:'agent',options:[{value:'agent',name:'Agent'}]}]});
 else if(req.method === 'session/set_config_option') reply({configOptions:[{id:req.params.configId,category:'mode',type:'select',currentValue:req.params.value,options:[{value:req.params.value,name:'Selected'}]}]});
 else if(req.method === 'session/prompt') {
  const mode = req.params.prompt[0].text;
  const notify = update => send({jsonrpc:'2.0',method:'session/update',params:{sessionId:req.params.sessionId,update}});
  const id = 'compaction:' + mode;
  if (mode !== 'only') notify({sessionUpdate:'tool_call',toolCallId:id,title:'Localized title',kind:'think',status:'in_progress',_meta:{contextCompaction:{version:1}}});
  if (mode === 'complete' || mode === 'failed' || mode === 'only' || mode === 'enrich') notify({sessionUpdate:'tool_call_update',toolCallId:id,status:mode==='failed'?'failed':'completed',...(mode==='failed'?{rawOutput:{error:'compaction failed'}}:{}),...(mode==='only'?{_meta:{contextCompaction:{version:1}}}:{})});
  if (mode === 'enrich') notify({sessionUpdate:'tool_call_update',toolCallId:id,rawOutput:{preTokens:128},_meta:{contextCompaction:{version:1}}});
  notify({sessionUpdate:'tool_call',toolCallId:'ordinary:' + mode,title:'Ordinary tool',kind:'think',status:'in_progress'});
  if (mode === 'complete') notify({sessionUpdate:'tool_call_update',toolCallId:'ordinary:' + mode,status:'completed'});
  notify({sessionUpdate:'agent_message_chunk',messageId:'answer',content:{type:'text',text:'Answer'}});
  notify({sessionUpdate:'agent_thought_chunk',messageId:'thought',content:{type:'text',text:'Public reasoning'}});
  for (const messageId of ['answer', 'thought']) notify({sessionUpdate:'sdable_item_status',messageId,_meta:{'sdable.com/item-status':'completed',sdable:{itemCompletion:{version:1,scope:'message'}}}});
  reply({stopReason:'end_turn'});
 } else if(req.id != null) reply({});
});
"#).unwrap();
    crate::agent_runtime::acp_profiles::install_fixture_managed_entry(directory.path());
    let supervisor = AgentRuntimeSupervisor::default();
    supervisor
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
    for mode in ["complete", "failed", "missing", "only", "enrich"] {
        let (_cancel_sender, cancel) = mpsc::channel();
        let mut snapshots = vec![];
        let output = supervisor
            .run_turn(
                "compaction-local",
                "codex",
                AgentTurnRequest {
                    image_offsets: &[],
                    elicitation_handler: None,
                    cwd: directory.path(),
                    prompt: mode,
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
            .unwrap();
        let compaction = output
            .parts
            .iter()
            .find(|part| part.id == format!("compaction:{mode}"))
            .unwrap();
        assert_eq!(
            compaction.activity_kind,
            Some(SessionActivityKind::ContextCompaction)
        );
        assert_eq!(
            compaction.status,
            if matches!(mode, "complete" | "only" | "enrich") {
                SessionMessagePartStatus::Complete
            } else if mode == "failed" {
                SessionMessagePartStatus::Failed
            } else {
                SessionMessagePartStatus::Incomplete
            }
        );
        assert!(
            snapshots
                .iter()
                .flat_map(|snapshot| &snapshot.parts)
                .any(|part| part.id == compaction.id)
        );
        if mode == "failed" {
            assert!(
                compaction
                    .result
                    .as_deref()
                    .unwrap()
                    .contains("compaction failed")
            );
        }
        if mode == "enrich" {
            assert!(compaction.result.as_deref().unwrap().contains("preTokens"));
        }
        let ordinary = output
            .parts
            .iter()
            .find(|part| part.id == format!("ordinary:{mode}"))
            .unwrap();
        assert_eq!(
            ordinary.status,
            if mode == "complete" {
                SessionMessagePartStatus::Complete
            } else {
                SessionMessagePartStatus::Incomplete
            }
        );
        assert_eq!(ordinary.activity_kind, None);
        for kind in [
            SessionMessagePartKind::Text,
            SessionMessagePartKind::Reasoning,
        ] {
            let part = output.parts.iter().find(|part| part.kind == kind).unwrap();
            assert_eq!(part.status, SessionMessagePartStatus::Complete);
            assert!(
                snapshots
                    .iter()
                    .flat_map(|snapshot| &snapshot.parts)
                    .any(|observed| observed.id == part.id
                        && observed.status == SessionMessagePartStatus::Running)
            );
        }
    }
    supervisor.invalidate("codex", || {});
}

#[cfg(unix)]
#[test]
#[ignore = "requires installed Codex credentials and network access; isolated temporary session"]
fn codex_manual_compaction_survives_real_acp_turn_and_continuation() {
    const TOKEN: &str = "SDABLE_COMPACTION_MEMORY_7B42";
    let cli =
        PathBuf::from(std::env::var_os("SDABLE_CODEX_ACP_CONNECTOR").expect("connector path"));
    let executable =
        PathBuf::from(std::env::var_os("SDABLE_CODEX_EXECUTABLE").expect("Codex CLI path"));
    let node = PathBuf::from(std::env::var_os("SDABLE_NODE_EXECUTABLE").expect("Node path"));
    assert!(cli.is_file() && executable.is_file() && node.is_file());
    let root = tempfile::tempdir().unwrap();
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let config = codex_acp_launch_config(
        &node,
        &cli,
        &executable,
        &manifest.join("../.runtime/sdable-mcp-host.mjs"),
        None,
    );
    let host = AcpHost::start(config).unwrap();
    let mut provider_session_id = None;
    for (turn, prompt) in [
        "Remember this validation token for the next turn: SDABLE_COMPACTION_MEMORY_7B42. Reply READY.",
        "/compact",
        "What validation token did I ask you to remember before compaction? Reply with only that token.",
    ].into_iter().enumerate() {
        let (cancel_sender, cancel) = mpsc::channel();
        let (done_sender, done_receiver) = mpsc::channel();
        let timer = std::thread::spawn(move || {
            if done_receiver.recv_timeout(Duration::from_secs(120)).is_err() {
                let _ = cancel_sender.send(());
            }
        });
        let result = host.run_turn(
                "compaction-live",
                AgentTurnRequest {
                                     image_offsets: &[],
                    elicitation_handler: None,
                    cwd: root.path(),
                    prompt,
                    provider_title: Some("Sdable compaction test"),
                    provider_session_id: provider_session_id.as_deref(),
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
                &mut || Ok(()),
                &mut |_| {},
            );
        let _ = done_sender.send(());
        timer.join().unwrap();
        let output = result.unwrap();
        assert!(!output.interrupted, "turn {turn} was interrupted");
        let observed_session_id = output
            .provider_session_id
            .as_deref()
            .filter(|id| !id.is_empty())
            .expect("real ACP Turn must retain its Provider Session ID");
        if let Some(previous) = provider_session_id.as_deref() {
            assert_eq!(observed_session_id, previous, "Provider Session changed after compaction");
        }
        provider_session_id = Some(observed_session_id.to_owned());
        if turn == 1 {
            assert!(
                output.parts.iter().any(|part| part.activity_kind
                    == Some(SessionActivityKind::ContextCompaction)
                    && part.status == SessionMessagePartStatus::Complete),
                "real /compact emitted no completed compaction: {:?}",
                output.parts
            );
        }
        if turn == 2 {
            assert_eq!(output.assistant_message.trim(), TOKEN);
        }
    }
    drop(host);
}

#[cfg(unix)]
#[test]
fn context_preparation_crosses_stdio_and_clears_at_native_and_transport_boundaries() {
    use crate::agents::ContextPreparation;
    for mode in [
        "formal",
        "native-end",
        "cancel",
        "reject",
        "disconnect",
        "unnegotiated",
        "permission-complete",
        "permission-end",
        "permission-cancel",
        "permission-failure",
    ] {
        let root = tempfile::tempdir().unwrap();
        let connector = root.path().join("context-observation.mjs");
        std::fs::write(&connector, r#"
import { createInterface } from 'node:readline';
const key='sdable.dev/codex-context-observation';
const send=v=>process.stdout.write(JSON.stringify({jsonrpc:'2.0',...v})+'\n');
const modes=[{id:'mode',category:'mode',type:'select',currentValue:'agent',options:[{value:'agent',name:'Agent'}]}];
let active;
createInterface({input:process.stdin}).on('line', line=>{
 const req=JSON.parse(line), reply=result=>send({id:req.id,result});
 if(req.method==='initialize') reply({protocolVersion:1,agentInfo:{name:'@agentclientprotocol/codex-acp',version:'fixture'},agentCapabilities:{_meta:process.env.NO_OBSERVATION?{}:{[key]:{version:1}}}});
 else if(req.method==='session/new') reply({sessionId:'native-thread',configOptions:modes});
 else if(req.method==='session/set_config_option') reply({configOptions:modes});
 else if(req.method==='session/prompt') {
  active=req;
  const mode=req.params.prompt[0].text;
  if(mode.startsWith('permission-')) send({id:900,method:'session/request_permission',params:{
   sessionId:req.params.sessionId,
   toolCall:{toolCallId:'notes-tool',title:'Write notes',rawInput:{command:'echo fixture'}},
   options:[{optionId:'allow-current',name:'Allow this operation',kind:'allow_once'}],
   _meta:{permission:{version:1,title:'Write notes?'}}
  }});
  const update=value=>send({method:'session/update',params:{sessionId:req.params.sessionId,update:value}});
  const scope={version:1,requestId:req.params._meta?.[key]?.requestId??'absent',threadId:'native-thread',turnId:'native-turn'};
  const observation=(type,extra={})=>update({sessionUpdate:'session_info_update',_meta:{[key]:{...scope,type,...extra}}});
  const item=(itemId,kinds,extra={})=>observation('response_item',{itemId,kinds,...extra});
  observation('turn_started');
  item('reminder',['token_budget.reminder']);
  item('old-request',['compaction.auto_fallback_prompt'],{requestId:'previous-request'});
  item('preparation',['compaction.auto_fallback_prompt']);
  update({sessionUpdate:'tool_call',toolCallId:'notes-tool',title:'Write notes',status:'in_progress'});
  if(mode==='cancel'||(mode.startsWith('permission-')&&mode!=='permission-end')) return;
  if(mode==='permission-end') {reply({stopReason:'end_turn'});return;}
  if(mode==='reject') {send({id:req.id,error:{code:-32000,message:'synthetic prompt rejection'}});return;}
  if(mode==='disconnect') {setTimeout(()=>process.exit(0),10);return;}
  if(mode==='formal') {
   update({sessionUpdate:'tool_call',toolCallId:'native-compaction',status:'in_progress',_meta:{contextCompaction:{version:1}}});
   item('preparation',['compaction.auto_fallback_prompt']);
   update({sessionUpdate:'tool_call_update',toolCallId:'native-compaction',status:'completed'});
  } else observation('turn_completed');
  reply({stopReason:'end_turn'});
 } else if(req.id===900) {
  if(active) {
   if(active.params.prompt[0].text==='permission-complete' && req.result?.outcome?.optionId!=='allow-current') throw new Error('Exact permission option was not preserved');
   send({id:active.id,result:{stopReason:req.result?.outcome?.outcome==='cancelled'?'cancelled':'end_turn'}});
   active=undefined;
  }
 } else if(req.method==='session/cancel' && active) {
  send({id:active.id,result:{stopReason:'cancelled'}});
  active=undefined;
 }
 else if(req.id!==undefined) reply({});
});
setTimeout(()=>process.exit(2),8000).unref();
"#).unwrap();
        let mut config = codex_acp_launch_config(
            Path::new("node"),
            &connector,
            Path::new("/bin/true"),
            &root.path().join("unused-mcp.mjs"),
            None,
        );
        config.args = vec![connector.as_os_str().to_owned()];
        config.current_dir = root.path().to_path_buf();
        if mode == "unnegotiated" {
            config
                .environment
                .insert("NO_OBSERVATION".into(), "1".into());
        }
        let host = AcpHost::start(config).unwrap();
        let (cancel_sender, cancel) = mpsc::channel();
        let mut cancelled = false;
        let mut permission_observed = false;
        let mut late_permission_response = None;
        let cancelled_permissions = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let (permission_sender, permission_receiver) = mpsc::channel::<(
            agents::AgentPermissionRequest,
            agents::AgentPermissionResponder,
        )>();
        let permission_handler: Option<agents::AgentPermissionHandler> =
            mode.starts_with("permission-").then(|| {
                let cancelled_permissions = Arc::clone(&cancelled_permissions);
                Arc::new(move |request, respond| {
                    assert!(permission_sender.send((request, respond)).is_ok());
                    let cancelled_permissions = Arc::clone(&cancelled_permissions);
                    Ok(Box::new(move || {
                        cancelled_permissions.fetch_add(1, Ordering::SeqCst);
                    })
                        as agents::AgentPermissionCancellation)
                }) as agents::AgentPermissionHandler
            });
        let mut snapshots = Vec::new();
        let result = host.run_turn(
            "observation-local",
            AgentTurnRequest {
                image_offsets: &[],
                elicitation_handler: None,
                cwd: root.path(),
                prompt: mode,
                provider_title: None,
                provider_session_id: None,
                fork_before_turn_id: None,
                permission_mode: agents::AgentPermissionMode::default(),
                permission_handler,

                writable_roots: &[],
                model: None,
                reasoning_effort: None,
                service_tier: None,
                images: &[],
                cancel,
                dynamic_tools: &[],
            },
            &mut || Ok(()),
            &mut |snapshot| {
                if mode.starts_with("permission-")
                    && !permission_observed
                    && snapshot.context_preparation.is_some()
                    && snapshot.parts.iter().any(|part| part.id == "notes-tool")
                {
                    let (request, respond) = permission_receiver
                        .recv_timeout(Duration::from_secs(2))
                        .expect("pending permission must not block context observations");
                    assert_eq!(request.tool_call["toolCallId"], "notes-tool");
                    assert_eq!(request.options[0].option_id, "allow-current");
                    permission_observed = true;
                    match mode {
                        "permission-complete" => {
                            respond(agents::AgentPermissionResponse::Selected {
                                option_id: "allow-current".into(),
                            })
                            .unwrap()
                        }
                        "permission-failure" => assert!(
                            respond(agents::AgentPermissionResponse::Selected {
                                option_id: "not-offered".into(),
                            })
                            .unwrap_err()
                            .as_error()
                            .to_string()
                            .contains("not offered")
                        ),
                        _ => {
                            late_permission_response = Some(respond);
                            if mode == "permission-cancel" {
                                cancel_sender.send(()).unwrap();
                                cancelled = true;
                            }
                        }
                    }
                }
                if mode == "cancel"
                    && snapshot.context_preparation.is_some()
                    && snapshot.parts.iter().any(|part| part.id == "notes-tool")
                    && !cancelled
                {
                    cancel_sender.send(()).unwrap();
                    cancelled = true;
                }
                snapshots.push(snapshot.clone());
            },
        );
        if mode == "unnegotiated" {
            assert!(result.is_ok());
            assert!(
                snapshots
                    .iter()
                    .all(|snapshot| snapshot.context_preparation.is_none())
            );
        } else {
            assert_eq!(
                snapshots.first().unwrap().context_preparation,
                Some(ContextPreparation::ContextCompaction)
            );
            assert!(
                snapshots.first().unwrap().parts.is_empty(),
                "the hint must not wait for content"
            );
            assert!(
                snapshots
                    .iter()
                    .any(|snapshot| snapshot.context_preparation.is_some()
                        && snapshot.parts.iter().any(|part| part.id == "notes-tool")),
                "ordinary tools retain the hint"
            );
            assert!(
                snapshots.last().unwrap().context_preparation.is_none(),
                "{mode} retained a hint"
            );
            if mode == "formal" {
                assert!(result.is_ok());
                assert!(
                    snapshots
                        .iter()
                        .filter(|snapshot| snapshot
                            .parts
                            .iter()
                            .any(|part| part.id == "native-compaction"))
                        .all(|snapshot| snapshot.context_preparation.is_none()),
                    "formal takeover is one projection and duplicate raw cannot restore it"
                );
            } else if matches!(mode, "reject" | "disconnect" | "permission-failure") {
                assert!(result.is_err());
                if mode == "permission-failure" {
                    assert!(result.unwrap_err().message.contains("not offered"));
                }
            } else if matches!(mode, "cancel" | "permission-cancel") {
                assert!(result.unwrap().interrupted);
            } else {
                assert!(result.is_ok());
            }
        }
        if mode.starts_with("permission-") {
            assert!(
                permission_observed,
                "{mode} did not exercise a pending permission"
            );
            assert_eq!(
                cancelled_permissions.load(Ordering::SeqCst),
                usize::from(mode != "permission-complete"),
                "{mode} must settle the permission owner exactly once",
            );
            if let Some(respond) = late_permission_response {
                for _ in 0..400 {
                    if cancelled_permissions.load(Ordering::SeqCst) == 1 {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(5));
                }
                let rejected = respond(agents::AgentPermissionResponse::Selected {
                    option_id: "allow-current".into(),
                });
                let error = rejected.unwrap_err();
                assert!(
                    error.as_error().to_string().contains("no longer active")
                        || error
                            .as_error()
                            .to_string()
                            .contains("no longer accepting responses"),
                    "{mode}: late permission rejection must use the inactive interaction identity: {error:?}",
                );
            }
        }
        let cleanup = host.stop_session_runtime("observation-local");
        cleanup.unwrap();
    }
}
