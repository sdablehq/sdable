#![cfg(test)]
use super::*;
use sdable_core::session::{AgentTurnStatus, SessionProviderTurn, SessionSpace, TurnId};

#[test]
fn exact_refresh_reads_only_all_bound_turn_pages_and_installs_one_core_output_atomically() {
    exercise_exact_refresh(None, false);
}

#[test]
fn repeating_native_cursor_fails_with_finite_requests_without_publishing_partial_history() {
    for mode in ["repeat", "cycle"] {
        exercise_exact_refresh(Some(mode), false);
    }
}

#[test]
fn cold_exact_refresh_starts_with_only_the_persisted_binding() {
    exercise_exact_refresh(None, true);
}

fn exercise_exact_refresh(repeating: Option<&str>, cold: bool) {
    let root = tempfile::tempdir().unwrap();
    let project = ProjectId::from("exact-native".to_owned());
    let mut store = SessionStore::default();
    let sid = store
        .open_global_session(
            &project,
            SessionSpace::Changes,
            "codex".into(),
            "test".into(),
        )
        .unwrap()
        .id;
    store
        .record_provider_session(
            &sid,
            "provider".into(),
            root.path().to_string_lossy().into_owned(),
        )
        .unwrap();
    let tid = TurnId::from("core-turn".to_owned());
    store
        .begin_turn(
            tid.clone(),
            &sid,
            "".into(),
            None,
            None,
            None,
            "fingerprint".into(),
            "core-assistant".into(),
            1,
        )
        .unwrap();
    store
        .record_provider_turns(
            &tid,
            "provider",
            &["native-a", "native-b"].map(|id| SessionProviderTurn {
                provider_turn_id: id.into(),
                started_at_ms: None,
                completed_at_ms: None,
                duration_ms: None,
            }),
        )
        .unwrap();
    store
        .finish_turn(&tid, AgentTurnStatus::Completed, None, None, 2)
        .unwrap();
    let db = root.path().join("project.sqlite3");
    SessionStore::create_project_database(&db, &project, &store).unwrap();
    let controller = SessionController::new();
    controller.register(&project, db).unwrap();
    if !cold {
        controller
            .history
            .bind_live(
                sid.as_str(),
                "provider",
                root.path().to_str().unwrap(),
                true,
            )
            .unwrap();
    }
    let script = root.path().join("exact-reader.mjs");
    std::fs::write(&script, r#"
import {appendFileSync,existsSync,readFileSync} from 'node:fs';
import {createInterface} from 'node:readline';
let count=0;
const send=(id,result,error)=>process.stdout.write(JSON.stringify({jsonrpc:'2.0',id,result,error})+'\n');
createInterface({input:process.stdin}).on('line',line=>{
 const r=JSON.parse(line);appendFileSync(process.env.REQUEST_LOG,JSON.stringify(r)+'\n');
 if(r.method==='initialize')send(r.id,{protocolVersion:1,agentInfo:{name:'@agentclientprotocol/codex-acp',version:'fixture'},
  agentCapabilities:{_meta:{'sdable.com/native-facts':{version:1},'sdable.com/history-read':{version:1,pagination:{version:1,method:'_sdable/read-history'},exactTurn:{version:1}}}}});
 else if(r.method==='_sdable/read-history') {
  if(++count>12){send(r.id,undefined,{code:-32603,message:'fixture request budget exhausted'});return;}
  if(r.params.scope!=='exactTurn'||!['native-a','native-b'].includes(r.params.turnId))throw Error('scope escaped');
  if(r.params.turnId==='native-b'&&existsSync(process.env.FAIL))send(r.id,undefined,{code:-32603,message:'target page unavailable'});
  else {
   const id=r.params.turnId+(r.params.cursor?':earlier':':latest');
   const loop=existsSync(process.env.LOOP)?readFileSync(process.env.LOOP,'utf8'):null;
   const next=loop==='repeat'?'repeat':loop==='cycle'?(r.params.cursor==='a'?'b':'a'):(r.params.turnId==='native-a'&&!r.params.cursor?'opaque-native-a':null);
   send(r.id,{...r.params,nextCursor:next,backwardsCursor:null,hasEarlier:next!==null,rangeComplete:next===null,
    updates:[{sessionUpdate:'agent_message_chunk',messageId:id,content:{type:'text',text:id},
      _meta:{'sdable.com/native-facts':{version:1,sessionId:'provider',turn:{id:r.params.turnId,durationMs:10},itemId:id}}}]});
  }
 } else throw Error('Forbidden side effect: '+r.method);
});
"#).unwrap();
    let mut config = crate::agent_runtime::codex_acp_launch_config(
        Path::new("node"),
        &script,
        Path::new("codex"),
        &root.path().join("unused"),
        None,
    );
    config.current_dir = root.path().to_path_buf();
    config.program = PathBuf::from("node");
    config.args = vec![script.into_os_string()];
    config.mcp_launcher = None;
    config.environment.insert(
        "REQUEST_LOG".into(),
        root.path().join("requests.log").into_os_string(),
    );
    config
        .environment
        .insert("FAIL".into(), root.path().join("fail").into_os_string());
    config
        .environment
        .insert("LOOP".into(), root.path().join("loop").into_os_string());
    let host = Arc::new(crate::agent_runtime::AcpHost::start(config).unwrap());
    controller
        .runtime
        .acp
        .lock()
        .unwrap()
        .insert("codex".into(), host);
    let first = controller.history_turn_page(&sid, &tid, None, 1);
    if cold {
        let log = std::fs::read_to_string(root.path().join("requests.log")).unwrap_or_default();
        eprintln!(
            "{} codex provider core-turn cold exact requests={log}",
            sid.as_str()
        );
    }
    let page = first.unwrap().page;
    assert!(!page.has_more);
    assert_eq!(page.messages.len(), 1);
    assert_eq!(page.messages[0].event_id, "core-assistant");
    assert_eq!(
        page.messages[0].content,
        "native-a:earliernative-a:latestnative-b:latest"
    );
    assert_eq!(page.messages[0].provider_turns.len(), 2);
    let requests = std::fs::read_to_string(root.path().join("requests.log")).unwrap();
    let reads = requests
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .filter(|r| r["method"] == "_sdable/read-history")
        .collect::<Vec<_>>();
    assert_eq!(reads.len(), 3);
    assert_eq!(reads[1]["params"]["cursor"], "opaque-native-a");
    if cold {
        assert!(
            controller
                .history_read_required(sid.as_str(), None, false)
                .unwrap(),
            "one exact Turn does not establish a complete history"
        );
    }
    let original = controller.history_messages(sid.as_str()).unwrap().0;
    let core_before = controller.read_session(&sid).unwrap().turn(&tid).unwrap();
    if let Some(mode) = repeating {
        std::fs::write(root.path().join("loop"), mode).unwrap();
        let error = controller
            .history_turn_page(&sid, &tid, None, 1)
            .unwrap_err();
        assert!(
            error
                .as_error()
                .to_string()
                .contains("cursor did not advance")
        );
        let requests = std::fs::read_to_string(root.path().join("requests.log")).unwrap();
        let count = requests
            .lines()
            .map(|line| serde_json::from_str::<Value>(line).unwrap())
            .filter(|r| r["method"] == "_sdable/read-history")
            .count();
        assert_eq!(count - reads.len(), if mode == "repeat" { 2 } else { 3 });
    } else {
        std::fs::write(root.path().join("fail"), "fail").unwrap();
        assert!(controller.history_turn_page(&sid, &tid, None, 1).is_err());
    }
    assert_eq!(
        controller.read_session(&sid).unwrap().turn(&tid).unwrap(),
        core_before
    );
    assert_eq!(
        controller.history_messages(sid.as_str()).unwrap().0,
        original
    );
}
