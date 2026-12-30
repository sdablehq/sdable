#![cfg(test)]

use super::*;
use crate::agent_runtime::cursor_sdk::{CursorSdkConfig, CursorSdkHost};
use sdable_core::session::AgentTurnOutcome;

const BRIDGE: &str = r#"
import {createInterface} from 'node:readline';
import {appendFileSync} from 'node:fs';
const send = (value, done) => process.stdout.write(JSON.stringify(value)+'\n', done);
createInterface({input:process.stdin}).on('line', line => {
  const {id,method,params} = JSON.parse(line);
  appendFileSync(new URL('wire',import.meta.url),JSON.stringify({pid:process.pid,id,method,sessionId:params?.sessionId,input:params?.text})+'\n');
  if(method==='agent') send({id,result:{agentId:'native'}});
  else if(method==='send') {
    if(params.text==='disconnect') return process.exit(0);
    send({id,result:{accepted:true,runId:'accepted-1'}},()=>process.exit(0));
  } else send({id,result:{available:true}});
});
"#;

#[test]
fn original_input_retains_only_proven_delivery_and_native_identity_after_settlement() {
    for (adapter, prompt, phase, outcome, accepted) in [
        (
            "opencode",
            "reject",
            AgentTurnPhase::Dispatched,
            AgentTurnOutcome::Failed,
            false,
        ),
        (
            "opencode",
            "disconnect",
            AgentTurnPhase::Dispatched,
            AgentTurnOutcome::Unknown,
            false,
        ),
        (
            "cursor",
            "disconnect",
            AgentTurnPhase::Dispatching,
            AgentTurnOutcome::Unknown,
            false,
        ),
        (
            "cursor",
            "accepted",
            AgentTurnPhase::Dispatched,
            AgentTurnOutcome::Unknown,
            true,
        ),
    ] {
        let (directory, controller, mut guard, id) =
            crate::agent_runtime::steering::delivery_tests::fixture_for(adapter);
        let cwd = directory.path();
        let entry = cwd.join("provider.mjs");
        let (_, cancel) = mpsc::channel();
        let mut input = request(cwd, prompt, cancel);
        let method = if adapter == "opencode" {
            fs::write(&entry, PEER).unwrap();
            let mut config = direct_acp_launch_config(
                adapter,
                "Test ACP",
                AcpProviderId::OpenCode,
                Some(Path::new("node")),
                &entry,
                &cwd.join("unused"),
            );
            config.program = PathBuf::from("node");
            config.args = vec![entry.into_os_string()];
            let host =
                Arc::new(AcpHost::start_owned(config, controller.runtime.owners.clone()).unwrap());
            controller
                .runtime
                .acp
                .lock()
                .unwrap()
                .insert(adapter.into(), host);
            "session/prompt"
        } else {
            input.permission_mode = agents::AgentPermissionMode::FullAccess;
            fs::write(&entry, BRIDGE).unwrap();
            let node = std::env::split_paths(&std::env::var_os("PATH").unwrap())
                .map(|dir| dir.join("node"))
                .find(|p| p.is_file())
                .unwrap();
            let host = CursorSdkHost::start(CursorSdkConfig {
                adapter_id: adapter.into(),
                node,
                script: entry,
                mcp_host_script: None,
            })
            .unwrap();
            controller
                .runtime
                .sdk
                .lock()
                .unwrap()
                .insert(adapter.into(), Arc::new(SdkHost::Cursor(Arc::new(host))));
            "send"
        };
        guard.mark_running().unwrap();
        let failure = controller
            .begin_turn_work(id.as_str())
            .unwrap()
            .run_turn_with_rework(adapter, input, None, |_| panic!("no visible output"))
            .unwrap_err();
        let turn = controller
            .read_session(&id)
            .unwrap()
            .turn(guard.turn_id())
            .unwrap();
        let wire = fs::read_to_string(cwd.join("wire")).unwrap();
        let calls = wire
            .lines()
            .map(|line| serde_json::from_str::<Value>(line).unwrap())
            .filter(|v| v["method"] == method)
            .collect::<Vec<_>>();
        eprintln!(
            "P06 {adapter} local={} turn={} input={prompt} calls={calls:?} phase={:?} runs={:?} failure={:?}",
            id.as_str(),
            guard.turn_id().as_str(),
            turn.phase,
            turn.provider_turns,
            failure.message
        );
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0]["input"], prompt);
        assert_eq!(turn.phase, phase);
        assert_eq!(
            failure.outcome_unknown,
            outcome == AgentTurnOutcome::Unknown
        );
        if prompt == "reject" {
            assert!(failure.message.contains("refused marker"));
        }
        let settlement = TurnFailureSettlement {
            assistant_event_id: turn.event_id,
            diagnostic: failure.message,
            correction: None,
        };
        guard
            .settle(if failure.outcome_unknown {
                SessionTurnSettlement::Unknown(settlement)
            } else {
                SessionTurnSettlement::Failed(settlement)
            })
            .unwrap();
        let cold = SessionStore::read_project_snapshot(
            &cwd.join("sessions.sqlite3"),
            &ProjectId::from("project:steering-history".to_owned()),
        )
        .unwrap();
        let saved = cold.turn(guard.turn_id()).unwrap();
        assert_eq!(
            cold.session(&id).unwrap().provider_session_id.as_deref(),
            Some("native")
        );
        assert_eq!(saved.outcome, Some(outcome));
        assert_eq!(saved.provider_turns.len(), usize::from(accepted));
        if accepted {
            assert_eq!(saved.provider_turns[0].provider_turn_id, "accepted-1");
        }
        assert_eq!(cold.turns_for_session(&id).len(), 1);
    }
}
