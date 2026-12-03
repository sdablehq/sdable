#![cfg(test)]
use super::*;
use crate::agent_runtime::AgentHistoryReadResult;
use crate::runtime_log::host_diagnostics;
use serde_json::Value;
use std::{fs, process::Command};

const TEST: &str = "agent_runtime::session_controller::history::retained_diagnostics_tests::refused_history_survives_recovery_and_diagnostic_owner_restart";
const ROOT: &str = "SDABLE_RETAINED_HISTORY_DIAGNOSTICS_ROOT";
const RESTART: &str = "SDABLE_RETAINED_HISTORY_DIAGNOSTICS_RESTART";

fn child(root: &Path, restart: bool) {
    let mut command = Command::new(std::env::current_exe().unwrap());
    command
        .args(["--exact", TEST, "--nocapture"])
        .env(ROOT, root);
    if restart {
        command.env(RESTART, "1");
    }
    let result = command.output().unwrap();
    assert!(
        result.status.success(),
        "{}\n{}\n{}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr),
        fs::read_to_string(root.join("diagnostics/host-diagnostics.log")).unwrap_or_default()
    );
}

fn query(id: &str) -> Value {
    let batch = host_diagnostics::read_for_display(None).unwrap();
    assert!(batch.error.is_none());
    batch
        .content
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .find(|record| record["data"]["errorId"] == id)
        .expect("original diagnostic remains queryable")
}

#[test]
fn refused_history_survives_recovery_and_diagnostic_owner_restart() {
    let Some(root) = std::env::var_os(ROOT).map(PathBuf::from) else {
        let root = tempfile::tempdir().unwrap();
        child(root.path(), false);
        child(root.path(), true);
        return;
    };
    host_diagnostics::install(root.join("diagnostics"), "retained-history-test").unwrap();
    if std::env::var_os(RESTART).is_some() {
        let expected: Value =
            serde_json::from_slice(&fs::read(root.join("expected.json")).unwrap()).unwrap();
        assert_eq!(
            query(expected["data"]["errorId"].as_str().unwrap()),
            expected
        );
        assert!(host_diagnostics::startup_diagnostics().is_empty());
        return;
    }
    let script = root.join("native-peer.mjs");
    fs::write(&script, r#"
import {appendFileSync,existsSync} from 'node:fs';
import {createInterface} from 'node:readline';
const send = v => process.stdout.write(JSON.stringify(v)+'\n');
createInterface({input:process.stdin}).on('line', line => {
 const r=JSON.parse(line);appendFileSync(process.env.REQUEST_LOG,JSON.stringify(r)+'\n');
 if(r.method==='initialize')send({jsonrpc:'2.0',id:r.id,result:{protocolVersion:1,
  agentInfo:{name:'@agentclientprotocol/codex-acp',version:'test'},agentCapabilities:{_meta:{'sdable.com/native-facts':{
   version:1},'sdable.com/history-read':{version:1,pagination:{version:1,method:'_sdable/read-history'},exactTurn:{version:1}}}}}});
 else if(r.method==='_sdable/read-history') {
  if(!existsSync(process.env.RELEASE))send({jsonrpc:'2.0',id:r.id,error:{code:-32603,message:'native page unavailable'}});
  else send({jsonrpc:'2.0',id:r.id,result:{...r.params,nextCursor:null,backwardsCursor:null,hasEarlier:false,rangeComplete:true,updates:[{
   sessionUpdate:'agent_message_chunk',messageId:'item',content:{type:'text',text:'native answer'},
   _meta:{'sdable.com/native-facts':{version:1,sessionId:r.params.sessionId,turn:{id:'turn'},itemId:'item'}}
  }]}});
 } else throw Error('Forbidden history side effect: '+r.method);
});
"#).unwrap();
    let mut config = crate::agent_runtime::codex_acp_launch_config(
        Path::new("node"),
        &script,
        Path::new("codex"),
        &root.join("mcp.mjs"),
        None,
    );
    config.args = vec![script.as_os_str().to_owned()];
    config.current_dir = root.clone();
    config.mcp_launcher = None;
    config.environment.insert(
        "REQUEST_LOG".into(),
        root.join("requests.jsonl").into_os_string(),
    );
    config
        .environment
        .insert("RELEASE".into(), root.join("release").into_os_string());
    let host = crate::agent_runtime::AcpHost::start(config).unwrap();
    let cache = HistoryCache::default();
    let request = cache
        .begin_native_page("session", "provider-original", "/work", None, 20, false)
        .unwrap()
        .unwrap();
    let failure = host
        .read_native_history_page(
            "session",
            &root,
            "",
            crate::agents::AgentPermissionMode::RequestApproval,
            request.clone(),
        )
        .unwrap_err();
    let source = failure
        .find_source::<sdable_core::error::ScopedError>()
        .unwrap();
    let original = source.diagnostic_data();
    let id = source.error_id().unwrap().to_owned();
    cache
        .native_page_failed("session", &request, failure.clone(), true)
        .unwrap();
    let session = cache.session("session").unwrap();
    let data = session
        .lock()
        .unwrap()
        .error
        .as_ref()
        .unwrap()
        .completed()
        .data
        .clone();
    assert_eq!(data["errorId"], id);
    assert_eq!(
        data["context"]["nativeHistory"],
        original["context"]["nativeHistory"]
    );
    let record = query(&id);
    assert_eq!(record["data"]["errorId"], id);
    fs::write(
        root.join("expected.json"),
        serde_json::to_vec(&record).unwrap(),
    )
    .unwrap();

    fs::write(root.join("release"), "released").unwrap();
    let request = cache
        .begin_native_page("session", "provider-original", "/work", None, 20, true)
        .unwrap()
        .unwrap();
    let AgentHistoryReadResult::Page(page) = host
        .read_native_history_page(
            "session",
            &root,
            "",
            crate::agents::AgentPermissionMode::RequestApproval,
            request,
        )
        .unwrap()
    else {
        panic!("native page expected")
    };
    let messages = page
        .messages
        .iter()
        .map(|message| message.event.clone())
        .collect();
    cache
        .install_native_page(
            "session",
            page,
            crate::agent_runtime::input_replay::ProjectedHistory {
                steering_boundaries: Default::default(),
                unverified_input_position_ids: Default::default(),
                matched_input_turn_ids: Default::default(),
                tool_observations: Vec::new(),
                messages,
                verified_event_ids: BTreeSet::new(),
            },
        )
        .unwrap();
    let restored = cache.page("session", None, 20).unwrap();
    assert!(matches!(
        restored.history,
        crate::AgentHistoryStatus::Loaded
    ));
    assert!(restored.history_error.is_none());
    assert_eq!(restored.messages[0].content, "native answer");
    assert_eq!(query(&id), record);
    let requests: Vec<Value> = fs::read_to_string(root.join("requests.jsonl"))
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(
        requests
            .iter()
            .filter(|r| r["method"] == "_sdable/read-history")
            .count(),
        2
    );
    assert!(!requests.iter().any(|r| matches!(
        r["method"].as_str(),
        Some("session/load" | "session/resume" | "session/prompt" | "session/new")
    )));

    let path = root.join("diagnostics/host-diagnostics.log");
    let held = path.with_extension("held");
    fs::rename(&path, &held).unwrap();
    use std::io::Write;
    fs::OpenOptions::new()
        .append(true)
        .open(&held)
        .unwrap()
        .write_all(b"\n")
        .unwrap();
    fs::create_dir(&path).unwrap();
    let failed_cache = HistoryCache::default();
    let request = failed_cache
        .begin_native_page("session", "provider-original", "/work", None, 20, false)
        .unwrap()
        .unwrap();
    failed_cache
        .native_page_failed("session", &request, failure, true)
        .unwrap();
    let session = failed_cache.session("session").unwrap();
    let data = session
        .lock()
        .unwrap()
        .error
        .as_ref()
        .unwrap()
        .completed()
        .data
        .clone();
    assert_eq!(data["errorId"], id);
    assert!(!data["handlingErrors"].as_array().unwrap().is_empty());
    fs::remove_dir(&path).unwrap();
    fs::rename(held, path).unwrap();
    assert_eq!(query(&id), record);
}
