#![cfg(test)]
use super::*;
use sdable_core::session::SessionMessagePhase;

fn chunk(id: Option<&str>, text: &str, phase: Value) -> Value {
    json!({"method":"session/update","params":{"update":{
        "sessionUpdate":"agent_message_chunk", "messageId":id,
        "content":{"type":"text","text":text}, "_meta":{"codex":{"phase":phase}}
    }}})
}

#[test]
fn codex_message_phase_tracks_identity_and_metadata_only_updates() {
    let mut snapshot = AgentTurnSnapshot::default();
    for update in [
        chunk(Some("progress"), "before", json!("commentary")),
        chunk(Some("progress"), " after", Value::Null),
        chunk(Some("answer"), "answer", Value::Null),
        chunk(Some("answer"), "", json!("final_answer")),
    ] {
        apply_acp_session_update(&mut snapshot, &update, AcpProviderId::Codex).unwrap();
    }
    assert_eq!(snapshot.parts.len(), 2);
    assert_eq!(snapshot.parts[0].text, "before after");
    assert_eq!(
        snapshot.parts[0].message_phase,
        Some(SessionMessagePhase::Commentary)
    );
    assert_eq!(snapshot.parts[1].text, "answer");
    assert_eq!(
        snapshot.parts[1].message_phase,
        Some(SessionMessagePhase::FinalAnswer)
    );
    assert!(
        snapshot
            .parts
            .iter()
            .all(|part| part.status == SessionMessagePartStatus::Running)
    );
}

#[test]
fn unknown_foreign_or_unidentified_message_phases_do_not_become_presentation_authority() {
    for provider in [
        AcpProviderId::Claude,
        AcpProviderId::Cursor,
        AcpProviderId::OpenCode,
    ] {
        let mut snapshot = AgentTurnSnapshot::default();
        apply_acp_session_update(
            &mut snapshot,
            &chunk(Some("foreign"), "text", json!("final_answer")),
            provider,
        )
        .unwrap();
        assert_eq!(snapshot.parts[0].message_phase, None);
    }
    let mut snapshot = AgentTurnSnapshot::default();
    apply_acp_session_update(
        &mut snapshot,
        &chunk(None, "text", json!("final_answer")),
        AcpProviderId::Codex,
    )
    .unwrap();
    assert_eq!(snapshot.parts[0].message_phase, None);
    let effect = apply_acp_session_update(
        &mut snapshot,
        &chunk(Some("empty"), "", json!("commentary")),
        AcpProviderId::Codex,
    )
    .unwrap();
    assert_eq!(effect, AcpSessionUpdateEffect::ControlOnly);
    assert_eq!(snapshot.parts.len(), 1);
}

#[test]
fn malformed_and_conflicting_message_phases_fail_before_appending_text() {
    for phase in [
        json!("other"),
        json!(false),
        json!({"secret":"not for diagnostics"}),
    ] {
        let mut snapshot = AgentTurnSnapshot::default();
        let error = apply_acp_session_update(
            &mut snapshot,
            &chunk(Some("bad"), "text", phase),
            AcpProviderId::Codex,
        )
        .unwrap_err();
        assert_eq!(
            error.as_error().to_string(),
            "ACP Codex message phase is invalid"
        );
        assert!(snapshot.parts.is_empty());
    }
    let mut snapshot = AgentTurnSnapshot::default();
    apply_acp_session_update(
        &mut snapshot,
        &chunk(Some("same"), "before", json!("commentary")),
        AcpProviderId::Codex,
    )
    .unwrap();
    assert!(
        apply_acp_session_update(
            &mut snapshot,
            &chunk(Some("same"), "bad", json!("final_answer")),
            AcpProviderId::Codex
        )
        .unwrap_err()
        .as_error()
        .to_string()
        .contains("conflicts")
    );
    assert_eq!(snapshot.parts[0].text, "before");
    assert_eq!(
        snapshot.parts[0].message_phase,
        Some(SessionMessagePhase::Commentary)
    );
}

#[cfg(unix)]
#[test]
fn codex_phase_crosses_real_stdio_host_and_recovers_after_invalid_update() {
    for declared in [false, true] {
        phase_connection(declared);
    }
}

#[cfg(unix)]
fn phase_connection(declared: bool) {
    let directory = tempfile::tempdir().unwrap();
    let cli = directory.path().join("connector.mjs");
    std::fs::write(&cli, r#"
import {createInterface} from 'node:readline';
const send = value => process.stdout.write(JSON.stringify(value) + '\n');
createInterface({input:process.stdin}).on('line', line => {
 const req = JSON.parse(line);
 const reply = result => send({jsonrpc:'2.0',id:req.id,result});
 if(req.method === 'initialize') reply({protocolVersion:1,agentInfo:{name:'@agentclientprotocol/codex-acp',version:'fixture'},agentCapabilities:{loadSession:true}});
 else if(req.method === 'session/new') reply({sessionId:'phase-session',configOptions:[{id:'mode',category:'mode',type:'select',currentValue:'read-only',options:[{value:'agent',name:'Agent'}]}]});
 else if(req.method === 'session/load') reply({sessionId:'phase-session',configOptions:[{id:'mode',category:'mode',type:'select',currentValue:'read-only',options:[{value:'agent',name:'Agent'}]}]});
 else if(req.method === 'session/set_config_option') reply({configOptions:[{id:req.params.configId,category:'mode',type:'select',currentValue:req.params.value,options:[{value:req.params.value,name:'Selected'}]}]});
 else if(req.method === 'session/prompt') {
  const contains = text => req.params.prompt.some(block => block.text?.includes(text));
  const bad = contains('invalid');
  for(const [messageId,text,phase] of [['progress','Working','commentary'],['answer','Done',bad ? 'invalid' : 'final_answer']]) {
   send({jsonrpc:'2.0',method:'session/update',params:{sessionId:req.params.sessionId,update:{sessionUpdate:'agent_message_chunk',messageId,content:{type:'text',text},_meta:{codex:{phase:contains('absent') ? null : contains('invalid-first') ? 'invalid' : phase}}}}});
  }
  for (const status of ['inProgress', 'denied', 'approved']) {
   send({jsonrpc:'2.0',method:'session/update',params:{sessionId:req.params.sessionId,update:{sessionUpdate:'tool_call',toolCallId:'guardian_assessment:review-1',kind:'think',title:'Guardian Review',status:status==='inProgress'?'in_progress':status==='denied'?'failed':'completed',rawInput:{reviewId:'review-1',targetItemId:'cmd-1',review:{status}}}}});
  }
  reply({stopReason:'end_turn'});
 } else if(req.id != null) reply({});
});
"#.replace("agentCapabilities:{loadSession:true}", if declared {
    "agentCapabilities:{loadSession:true,_meta:{'sdable.com/native-facts':{version:1}}}"
} else {
    "agentCapabilities:{loadSession:true}"
})).unwrap();
    crate::agent_runtime::acp_profiles::install_fixture_managed_entry(directory.path());
    let controller = SessionController::default();
    let supervisor = &controller.runtime;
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
    use connection_capabilities::{CapabilityStatus, ConnectionCapability};
    let host = supervisor.acp.lock().unwrap()["codex"].clone();
    let query_instance = |instance: &str| {
        controller
            .connection_capabilities("codex")
            .unwrap()
            .into_iter()
            .find(|connection| {
                connection.session_id == "phase-local" && connection.instance_id == instance
            })
            .unwrap()
    };
    let mut previous_instance = None;
    for prompt in ["absent", "invalid-first", "valid", "invalid", "retry"] {
        let instance = host
            .ensure_session_server("phase-local", "", agents::AgentPermissionMode::default())
            .unwrap()
            .process
            .instance_id
            .clone();
        let query = || query_instance(&instance);
        let before = query();
        if matches!(prompt, "absent" | "valid" | "retry") {
            assert_ne!(previous_instance.as_ref(), Some(&before.instance_id));
            assert_eq!(
                before.capabilities.facts[&ConnectionCapability::MessagePhase].status,
                if declared {
                    CapabilityStatus::Supported
                } else {
                    CapabilityStatus::Unknown
                }
            );
        }
        previous_instance = Some(before.instance_id.clone());
        let (_sender, cancel) = mpsc::channel();
        let mut snapshots = vec![];
        let result = supervisor.run_turn(
            "phase-local",
            "codex",
            AgentTurnRequest {
                image_offsets: &[],
                elicitation_handler: None,
                cwd: directory.path(),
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
            |snapshot| {
                if snapshot
                    .parts
                    .iter()
                    .any(|part| part.message_phase.is_some())
                {
                    assert_eq!(
                        query().capabilities.facts[&ConnectionCapability::MessagePhase].status,
                        CapabilityStatus::Supported
                    );
                }
                snapshots.push(snapshot.clone());
            },
        );
        let after = query();
        assert_eq!(after.instance_id, before.instance_id);
        assert_eq!(
            after.capabilities.actual_declaration,
            before.capabilities.actual_declaration
        );
        for (key, fact) in &before.capabilities.facts {
            if *key != ConnectionCapability::MessagePhase {
                let observed = &after.capabilities.facts[key];
                if prompt.contains("invalid") && fact.status == CapabilityStatus::Supported {
                    assert_eq!(observed.status, CapabilityStatus::Failed);
                    assert_eq!(observed.source, fact.source);
                    assert!(
                        observed
                            .reason
                            .as_deref()
                            .is_some_and(|reason| !reason.is_empty())
                    );
                } else {
                    assert_eq!(observed, fact, "unrelated {key:?}");
                }
            }
        }
        let phase = &after.capabilities.facts[&ConnectionCapability::MessagePhase];
        if prompt == "absent" {
            assert_eq!(
                phase,
                &before.capabilities.facts[&ConnectionCapability::MessagePhase]
            );
            assert!(
                result
                    .unwrap()
                    .parts
                    .iter()
                    .all(|part| part.message_phase.is_none())
            );
            continue;
        }
        if prompt == "invalid-first" {
            assert!(result.unwrap_err().message.contains("phase is invalid"));
            assert!(snapshots.is_empty());
            assert_eq!(
                phase.status,
                if declared {
                    CapabilityStatus::Failed
                } else {
                    CapabilityStatus::Unknown
                }
            );
            assert_eq!(
                phase.source,
                before.capabilities.facts[&ConnectionCapability::MessagePhase].source
            );
            continue;
        }
        assert_eq!(
            phase.status,
            if prompt == "invalid" {
                CapabilityStatus::Failed
            } else {
                CapabilityStatus::Supported
            }
        );
        if !declared {
            assert!(phase.source.contains("observation"));
        }
        assert!(!snapshots.is_empty(), "prompt {prompt}: {result:?}");
        assert_eq!(
            snapshots[0].parts[0].message_phase,
            Some(SessionMessagePhase::Commentary)
        );
        if prompt == "invalid" {
            assert!(result.unwrap_err().message.contains("phase is invalid"));
        } else {
            let output = result.unwrap();
            assert_eq!(
                output.parts[1].message_phase,
                Some(SessionMessagePhase::FinalAnswer)
            );
            assert_eq!(output.assistant_message, "WorkingDone");
            let review = output
                .parts
                .iter()
                .find(|p| p.id == "guardian_assessment:review-1")
                .unwrap();
            assert_eq!(
                review.activity_kind,
                Some(sdable_core::session::SessionActivityKind::ApprovalReview)
            );
            assert_eq!(review.status, SessionMessagePartStatus::Complete);
            assert!(snapshots.iter().flat_map(|s| &s.parts).any(|p| {
                p.id == review.id
                    && p.activity_kind == review.activity_kind
                    && p.status == SessionMessagePartStatus::Failed
                    && p.arguments
                        .as_deref()
                        .is_some_and(|input| input.contains("denied"))
            }));
        }
    }
    supervisor.invalidate("codex", || {});
}
