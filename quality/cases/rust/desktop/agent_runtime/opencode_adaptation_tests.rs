#![cfg(test)]
use super::*;
use std::fs;

fn fixture(mode: &str) -> (tempfile::TempDir, AcpLaunchConfig) {
    let root = tempfile::tempdir().unwrap();
    let script = root.path().join("opencode.mjs");
    fs::write(&script, r#"
import {createInterface} from 'node:readline';
import {appendFileSync,existsSync,readFileSync} from 'node:fs';
let mode=process.env.NATIVE_MODE, model='test/default', effort='low', prompt;
const send=value=>process.stdout.write(JSON.stringify({jsonrpc:'2.0',...value})+'\n');
const select=(id,category,currentValue,values)=>({id,category,name:id,type:'select',currentValue,options:values.map(value=>({value,name:value}))});
const options=()=>[
 ...mode.startsWith('omitted')?[]:[select('mode','mode',mode,[mode])],
 select('model','model',model,['test/default','test/model']),
 select('thought_level','thought_level',effort,['low','high'])
];
createInterface({input:process.stdin}).on('line',line=>{
 const r=JSON.parse(line);
 appendFileSync(process.env.LOG,JSON.stringify(r)+'\n');
 const reply=result=>send({id:r.id,result});
 if(r.method==='initialize') reply({protocolVersion:1,agentInfo:{name:'OpenCode'},agentCapabilities:{loadSession:true}});
 else if(r.method==='session/new') reply({sessionId:'native-session',configOptions:options()});
 else if(r.method==='session/load') { mode += '-restored'; reply({configOptions:options()}); }
 else if(r.method==='session/set_config_option') {
  const fault=existsSync(process.env.FAULT)?readFileSync(process.env.FAULT,'utf8'):'';
  if(r.params.configId==='mode'||fault==='reject') send({id:r.id,error:{code:-32602,message:'explicit config rejected'}});
  else {
   if(r.params.configId==='model') model=r.params.value;
   if(r.params.configId==='thought_level') effort=r.params.value;
   reply({configOptions:options()});
  }
 } else if(r.method==='session/prompt') {
  prompt=r.id;
  send({id:'permission',method:'session/request_permission',params:{
   sessionId:'native-session',toolCall:{toolCallId:'controlled',title:'Controlled synthetic edit',kind:'edit'},
   options:[
    {optionId:'allow-exact',name:'Allow once',kind:'allow_once'},
    {optionId:'reject-exact',name:'Reject once',kind:'reject_once'},
    {optionId:'allow-scope',name:'Allow scope',kind:'allow_always'}
   ]
  }});
 } else if(r.id==='permission') {
  send({method:'session/update',params:{sessionId:'native-session',update:{
   sessionUpdate:'agent_message_chunk',content:{type:'text',text:JSON.stringify({mode,model,effort,permission:r.result.outcome})}
  }}});
  send({id:prompt,result:{stopReason:'end_turn'}});
 }
});
"#).unwrap();
    let config = AcpLaunchConfig {
        adapter_id: "opencode".into(),
        display_name: "OpenCode".into(),
        provider: AcpProviderId::OpenCode,
        profile_executable: "node".into(),
        program: "node".into(),
        node_runtime: Some("node".into()),
        args: vec![script.into_os_string()],
        current_dir: root.path().to_owned(),
        environment: BTreeMap::from([
            ("NATIVE_MODE".into(), mode.into()),
            ("LOG".into(), root.path().join("requests").into_os_string()),
            ("FAULT".into(), root.path().join("fault").into_os_string()),
        ]),
        removed_environment: BTreeSet::new(),
        default_model: String::new(),
        mcp_launcher: None,
    };
    (root, config)
}

fn turn(
    host: &AcpHost,
    root: &Path,
    provider_session_id: Option<&str>,
    model: &str,
    effort: &str,
    response: agents::AgentPermissionResponse,
) -> Result<AgentTurnOutput, agents::AgentTurnFailure> {
    let (_sender, cancel) = mpsc::channel();
    host.run_turn(
        "opencode-fixture",
        AgentTurnRequest {
            image_offsets: &[],
            elicitation_handler: None,
            cwd: root,
            prompt: "Perform the controlled synthetic edit",
            provider_title: None,
            provider_session_id,
            fork_before_turn_id: None,
            permission_mode: agents::AgentPermissionMode::RequestApproval,
            permission_handler: Some(Arc::new(move |request, respond| {
                request.validate_response(&response)?;
                respond(response.clone())?;
                Ok(Box::new(|| {}))
            })),

            writable_roots: &[],
            model: Some(model),
            reasoning_effort: Some(effort),
            service_tier: None,
            images: &[],
            cancel,
            dynamic_tools: &[],
        },
        &mut || Ok(()),
        &mut |_| {},
    )
}

fn selected(id: &str) -> agents::AgentPermissionResponse {
    agents::AgentPermissionResponse::Selected {
        option_id: id.into(),
    }
}

fn assert_turn(output: &AgentTurnOutput, mode: &str, response: Value) {
    assert!(!output.interrupted);
    assert_eq!(
        output.provider_session_id.as_deref(),
        Some("native-session")
    );
    let actual: Value = serde_json::from_str(&output.assistant_message).unwrap();
    assert_eq!(
        actual,
        json!({"mode":mode,"model":"test/model","effort":"low","permission":response})
    );
}

fn requests(root: &Path) -> Vec<Value> {
    fs::read_to_string(root.join("requests"))
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

#[test]
fn opencode_keeps_native_agent_on_new_continue_and_restore_with_exact_permissions() {
    for mode in ["build", "plan", "plugin-primary", "omitted"] {
        let (root, config) = fixture(mode);
        let host = AcpHost::start(config.clone()).unwrap();
        let first = turn(
            &host,
            root.path(),
            None,
            "test/model",
            "low",
            selected("allow-exact"),
        )
        .unwrap();
        assert_turn(
            &first,
            mode,
            json!({"outcome":"selected","optionId":"allow-exact"}),
        );
        let next = turn(
            &host,
            root.path(),
            first.provider_session_id.as_deref(),
            "test/model",
            "low",
            selected("reject-exact"),
        )
        .unwrap();
        assert_turn(
            &next,
            mode,
            json!({"outcome":"selected","optionId":"reject-exact"}),
        );
        drop(host);
        let restored = AcpHost::start(config).unwrap();
        let last = turn(
            &restored,
            root.path(),
            first.provider_session_id.as_deref(),
            "test/model",
            "low",
            agents::AgentPermissionResponse::Cancelled,
        )
        .unwrap();
        assert_turn(
            &last,
            &format!("{mode}-restored"),
            json!({"outcome":"cancelled"}),
        );
        let log = requests(root.path());
        for method in ["session/new", "session/load"] {
            assert_eq!(
                log.iter()
                    .filter(|request| request["method"] == method)
                    .count(),
                1,
                "{mode}: {log:?}"
            );
        }
        assert_eq!(
            log.iter()
                .filter(|request| request["method"] == "session/prompt")
                .count(),
            3
        );
        assert!(
            !log.iter()
                .any(|request| request["method"] == "session/set_mode"
                    || request["params"]["configId"] == "mode")
        );
    }
}

#[test]
fn opencode_explicit_config_errors_stop_prompt_and_valid_retry_uses_native_agent() {
    for (model, effort, fault, message) in [
        ("missing/model", "low", "", "does not advertise"),
        ("test/model", "missing-effort", "", "does not advertise"),
        ("test/model", "low", "reject", "explicit config rejected"),
    ] {
        let (root, config) = fixture("plugin-primary");
        fs::write(root.path().join("fault"), fault).unwrap();
        let host = AcpHost::start(config).unwrap();
        let error = turn(
            &host,
            root.path(),
            None,
            model,
            effort,
            selected("allow-exact"),
        )
        .unwrap_err();
        assert!(error.message.contains(message), "{}", error.message);
        assert!(
            !requests(root.path())
                .iter()
                .any(|request| request["method"] == "session/prompt")
        );
        fs::write(root.path().join("fault"), "").unwrap();
        let retried = turn(
            &host,
            root.path(),
            None,
            "test/model",
            "low",
            selected("allow-exact"),
        )
        .unwrap();
        assert_turn(
            &retried,
            "plugin-primary",
            json!({"outcome":"selected","optionId":"allow-exact"}),
        );
    }
}
