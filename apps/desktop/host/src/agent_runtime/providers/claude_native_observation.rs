use super::ProviderNativeObservation;
use crate::agents::AgentTurnSnapshot;
use sdable_core::error::{ErrorInput, ErrorScope};
use serde_json::{Value, json};

pub(super) struct ClaudeNativeObservation {
    session_id: String,
    result: Option<(String, Option<u64>)>,
    ambiguous: bool,
}

impl ClaudeNativeObservation {
    pub(super) fn new(session_id: &str) -> Self {
        Self {
            session_id: session_id.into(),
            result: None,
            ambiguous: false,
        }
    }
}

impl ProviderNativeObservation for ClaudeNativeObservation {
    fn prompt_meta(&self) -> Value {
        json!({})
    }

    fn apply(
        &mut self,
        snapshot: &mut AgentTurnSnapshot,
        notification: &Value,
        capabilities: &mut crate::agent_runtime::connection_capabilities::ConnectionCapabilities,
    ) -> Result<bool, ErrorInput> {
        if notification.get("method").and_then(Value::as_str) != Some("_claude/sdkMessage")
            || notification
                .pointer("/params/sessionId")
                .and_then(Value::as_str)
                != Some(&self.session_id)
        {
            return Ok(false);
        }
        let Some(message) = notification.pointer("/params/message") else {
            return Ok(false);
        };
        if message.get("type").and_then(Value::as_str) != Some("result") {
            return Ok(false);
        }
        if message.get("origin").is_some_and(|origin| {
            !origin.is_null() && origin.get("kind").and_then(Value::as_str) != Some("human")
        }) {
            return Ok(false);
        }
        if message.get("session_id").and_then(Value::as_str) != Some(&self.session_id) {
            return Ok(false);
        }
        let Some(id) = message
            .get("uuid")
            .and_then(Value::as_str)
            .filter(|id| !id.is_empty())
        else {
            return Ok(false);
        };
        let capability =
            crate::agent_runtime::connection_capabilities::ConnectionCapability::NativeDuration;
        if self.ambiguous || !capabilities.can_observe(capability) {
            return Ok(false);
        }
        if let Some((previous_id, _)) = &self.result
            && previous_id != id
        {
            #[cfg(test)]
            if std::env::var("SDABLE_STEERING_AGENT").as_deref() == Ok("claude") {
                eprintln!(
                    "Claude result second_distinct_uuid=true previous_has_duration={} incoming_has_duration={}",
                    matches!(&self.result, Some((_, Some(_)))),
                    message.get("duration_ms").and_then(Value::as_u64).is_some(),
                );
            }
            self.ambiguous = true;
            return Ok(snapshot.provider_duration_ms.take().is_some());
        }
        let duration = match message.get("duration_ms") {
            None | Some(Value::Null) => None,
            Some(value) => Some(value.as_u64().ok_or_else(|| {
                ErrorInput::from(
                    ErrorScope::named("agentTransportFailed")
                        .message("Claude result duration_ms is invalid"),
                )
            })?),
        };
        if let Some((_, Some(previous_duration))) = &self.result {
            if duration.is_some_and(|duration| duration != *previous_duration) {
                return Err(ErrorScope::named("agentTransportFailed")
                    .message("Claude result duration changed for the same SDK message")
                    .into());
            }
            return Ok(false);
        }
        self.result = Some((id.into(), duration));
        let Some(duration) = duration else {
            return Ok(false);
        };
        if !capabilities.observe(
            capability,
            "Provider adapter validated live native result duration",
        ) {
            return Ok(false);
        }
        snapshot.provider_duration_ms = Some(duration);
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn matrix() -> crate::agent_runtime::connection_capabilities::ConnectionCapabilities {
        crate::agent_runtime::connection_capabilities::ConnectionCapabilities::negotiate(
            &json!({"agentCapabilities":{}}),
            crate::agent_runtime::provider_definition(crate::agent_runtime::AcpProviderId::Claude),
        )
    }

    fn result() -> Value {
        json!({"method":"_claude/sdkMessage","params":{"sessionId":"session","message":{
            "type":"result","subtype":"success","session_id":"session","uuid":"result-message",
            "duration_ms":1234,"duration_api_ms":900,"num_turns":1
        }}})
    }

    #[test]
    fn native_result_projects_only_duration_without_turn_or_wall_clock_identity() {
        let mut observation = ClaudeNativeObservation::new("session");
        let mut snapshot = AgentTurnSnapshot::default();
        assert!(
            observation
                .apply(&mut snapshot, &result(), &mut matrix())
                .unwrap()
        );
        assert_eq!(snapshot.provider_duration_ms, Some(1234));
        assert!(snapshot.provider_turns.is_empty());
        assert!(snapshot.native_tool_bindings.is_empty());
        assert!(snapshot.parts.is_empty());
        assert!(
            !observation
                .apply(&mut snapshot, &result(), &mut matrix())
                .unwrap()
        );
    }

    #[test]
    fn another_session_autonomous_and_unknown_origin_do_not_supply_prompt_timing() {
        for (pointer, value) in [
            ("/params/sessionId", json!("another")),
            ("/params/message/session_id", json!("another")),
            (
                "/params/message/origin",
                json!({"kind":"task-notification"}),
            ),
            ("/params/message/origin", json!({"kind":"future-origin"})),
        ] {
            let mut notification = result();
            if pointer.ends_with("/origin") {
                notification["params"]["message"]["origin"] = value;
            } else {
                *notification.pointer_mut(pointer).unwrap() = value;
            }
            let mut observation = ClaudeNativeObservation::new("session");
            let mut snapshot = AgentTurnSnapshot::default();
            assert!(
                !observation
                    .apply(&mut snapshot, &notification, &mut matrix())
                    .unwrap()
            );
            assert_eq!(snapshot.provider_duration_ms, None);
        }
    }

    #[test]
    fn invalid_duration_fails_and_multiple_unbound_results_leave_duration_unknown() {
        let mut observation = ClaudeNativeObservation::new("session");
        let mut snapshot = AgentTurnSnapshot::default();
        let mut notification = result();
        notification["params"]["message"]["duration_ms"] = json!(-1);
        assert!(
            observation
                .apply(&mut snapshot, &notification, &mut matrix())
                .is_err()
        );
        observation
            .apply(&mut snapshot, &result(), &mut matrix())
            .unwrap();
        notification = result();
        notification["params"]["message"]["uuid"] = json!("second-result");
        assert!(
            observation
                .apply(&mut snapshot, &notification, &mut matrix())
                .unwrap()
        );
        assert_eq!(snapshot.provider_duration_ms, None);
        assert!(
            !observation
                .apply(&mut snapshot, &result(), &mut matrix())
                .unwrap()
        );
    }
    #[test]
    fn duration_observation_uses_its_connection_and_cannot_revive_rejected_support() {
        use crate::agent_runtime::connection_capabilities::{
            CapabilityFact, CapabilityStatus, ConnectionCapability as C,
        };
        let mut capabilities = matrix();
        let other = capabilities.clone();
        let before = capabilities.facts.clone();
        let mut snapshot = AgentTurnSnapshot::default();
        ClaudeNativeObservation::new("session")
            .apply(&mut snapshot, &result(), &mut capabilities)
            .unwrap();
        assert_eq!(snapshot.provider_duration_ms, Some(1234));
        assert_eq!(
            capabilities.facts[&C::NativeDuration].status,
            CapabilityStatus::Supported
        );
        assert_eq!(
            other.facts[&C::NativeDuration].status,
            CapabilityStatus::Unknown
        );
        for (key, fact) in before {
            if key != C::NativeDuration {
                assert_eq!(capabilities.facts[&key], fact);
            }
        }
        for state in ["unsupported", "failed", "closed"] {
            let mut capabilities = matrix();
            if state == "closed" {
                capabilities.transport_failed("closed");
            } else {
                capabilities.facts.insert(
                    C::NativeDuration,
                    if state == "unsupported" {
                        CapabilityFact::unsupported("unavailable", "test")
                    } else {
                        CapabilityFact::failed("observation failed", "test")
                    },
                );
            }
            let before = capabilities.facts.clone();
            for duration in [None, Some(Value::Null), Some(json!(-1)), Some(json!(1234))] {
                let mut notification = result();
                if let Some(value) = duration {
                    notification["params"]["message"]["duration_ms"] = value;
                } else {
                    notification["params"]["message"]
                        .as_object_mut()
                        .unwrap()
                        .remove("duration_ms");
                }
                let mut snapshot = AgentTurnSnapshot::default();
                assert!(
                    !ClaudeNativeObservation::new("session")
                        .apply(&mut snapshot, &notification, &mut capabilities)
                        .unwrap()
                );
                assert_eq!(snapshot.provider_duration_ms, None);
                assert_eq!(capabilities.facts, before);
            }
        }
    }

    #[test]
    fn absent_timing_keeps_message_identity_and_same_message_can_supply_timing_later() {
        for missing_first in [false, true] {
            let mut absent = result();
            absent["params"]["message"]
                .as_object_mut()
                .unwrap()
                .remove("duration_ms");
            let mut observation = ClaudeNativeObservation::new("session");
            let mut snapshot = AgentTurnSnapshot::default();
            let mut capabilities = matrix();
            let (first, mut second) = if missing_first {
                (absent, result())
            } else {
                (result(), absent)
            };
            observation
                .apply(&mut snapshot, &first, &mut capabilities)
                .unwrap();
            second["params"]["message"]["uuid"] = json!("second-result");
            assert_eq!(
                observation
                    .apply(&mut snapshot, &second, &mut capabilities)
                    .unwrap(),
                !missing_first
            );
            assert_eq!(snapshot.provider_duration_ms, None);
            second["params"]["message"]["duration_ms"] = json!(-1);
            assert!(
                !observation
                    .apply(&mut snapshot, &second, &mut capabilities)
                    .unwrap()
            );
        }
        let mut absent = result();
        absent["params"]["message"]["duration_ms"] = Value::Null;
        let mut observation = ClaudeNativeObservation::new("session");
        let mut snapshot = AgentTurnSnapshot::default();
        let mut capabilities = matrix();
        let before = capabilities.facts.clone();
        assert!(
            !observation
                .apply(&mut snapshot, &absent, &mut capabilities)
                .unwrap()
        );
        assert_eq!(capabilities.facts, before);
        assert!(
            observation
                .apply(&mut snapshot, &result(), &mut capabilities)
                .unwrap()
        );
        assert!(
            !observation
                .apply(&mut snapshot, &absent, &mut capabilities)
                .unwrap()
        );
        assert_eq!(snapshot.provider_duration_ms, Some(1234));
        let mut changed = result();
        changed["params"]["message"]["duration_ms"] = json!(1235);
        assert!(
            observation
                .apply(&mut snapshot, &changed, &mut capabilities)
                .is_err()
        );
    }
    #[cfg(unix)]
    #[test]
    fn unknown_duration_is_discovered_through_the_real_host_prompt_entry() {
        run_host_prompt(&[result()["params"]["message"].clone()], Some(1234), true);
    }

    #[cfg(unix)]
    #[test]
    fn missing_duration_preserves_chat_through_the_real_host_prompt_entry() {
        let mut message = result()["params"]["message"].clone();
        message.as_object_mut().unwrap().remove("duration_ms");
        run_host_prompt(&[message], None, false);
    }

    #[cfg(unix)]
    #[test]
    fn null_duration_preserves_chat_through_the_real_host_prompt_entry() {
        let mut message = result()["params"]["message"].clone();
        message["duration_ms"] = Value::Null;
        run_host_prompt(&[message], None, false);
    }

    #[cfg(unix)]
    #[test]
    fn unbound_results_clear_timing_through_the_real_host_prompt_entry() {
        let first = result()["params"]["message"].clone();
        let mut second = first.clone();
        second["uuid"] = json!("second-result");
        second["duration_ms"] = Value::Null;
        run_host_prompt(&[first, second], None, true);
        let mut first = result()["params"]["message"].clone();
        first.as_object_mut().unwrap().remove("duration_ms");
        let mut second = result()["params"]["message"].clone();
        second["uuid"] = json!("second-result");
        run_host_prompt(&[first, second], None, false);
    }

    #[cfg(unix)]
    #[test]
    fn same_result_can_discover_timing_after_null_through_the_real_host_prompt_entry() {
        let complete = result()["params"]["message"].clone();
        let mut absent = complete.clone();
        absent["duration_ms"] = Value::Null;
        run_host_prompt(&[absent, complete], Some(1234), true);
    }

    #[cfg(unix)]
    fn run_host_prompt(messages: &[Value], expected_duration: Option<u64>, expected_support: bool) {
        use crate::agent_runtime::*;
        use connection_capabilities::{CapabilityStatus, ConnectionCapability as C};
        let root = tempfile::tempdir().unwrap();
        let script = root.path().join("claude-duration.mjs");
        let script_source = r#"
import {createInterface} from 'node:readline';
const messages=RESULT_MESSAGES;
const send=v=>process.stdout.write(JSON.stringify(v)+'\n');
const state={mode:'default',model:'default',effort:'default',fast:false};
const options=()=>[
 {id:'mode',category:'mode',type:'select',currentValue:state.mode,options:['default','plan','auto','bypassPermissions'].map(value=>({value,name:value}))},
 {id:'model',category:'model',type:'select',currentValue:state.model,options:[{value:'default',name:'Default'}]},
 {id:'effort',category:'thought_level',type:'select',currentValue:state.effort,options:['default','low'].map(value=>({value,name:value}))},
 {id:'fast',category:'model_config',type:'boolean',currentValue:state.fast}
];
createInterface({input:process.stdin}).on('line',line=>{
 const r=JSON.parse(line),reply=result=>send({jsonrpc:'2.0',id:r.id,result});
 if(r.method==='initialize')reply({protocolVersion:1,agentInfo:{name:'@agentclientprotocol/claude-agent-acp'},agentCapabilities:{loadSession:true}});
 else if(r.method==='session/new')reply({sessionId:'session',configOptions:options()});
 else if(r.method==='session/set_config_option'){state[r.params.configId]=r.params.value;reply({configOptions:options()});}
 else if(r.method==='session/prompt'){
  for(const message of messages)send({jsonrpc:'2.0',method:'_claude/sdkMessage',params:{sessionId:'session',message}});
  send({jsonrpc:'2.0',method:'session/update',params:{sessionId:'session',update:{sessionUpdate:'agent_message_chunk',content:{type:'text',text:'OK'}}}});
  reply({stopReason:'end_turn'});
 }else if(r.id!=null)reply({});
});
"#;
        std::fs::write(
            &script,
            script_source.replace("RESULT_MESSAGES", &json!(messages).to_string()),
        )
        .unwrap();
        crate::agent_runtime::acp_profiles::install_fixture_managed_entry(root.path());
        let controller = SessionController::default();
        let runtime = &controller.runtime;
        runtime
            .prepare(
                "claude",
                Path::new("/bin/true"),
                None,
                Some(Path::new("node")),
                Some(&script),
                Some(&root.path().join("mcp.mjs")),
                None,
            )
            .unwrap();
        let host = runtime.acp.lock().unwrap()["claude"].clone();
        host.ensure_session_server("local", "", agents::AgentPermissionMode::default())
            .unwrap();
        let query = || {
            controller
                .connection_capabilities("claude")
                .unwrap()
                .into_iter()
                .find(|c| c.session_id == "local")
                .unwrap()
        };
        let before = query();
        assert_eq!(
            before.capabilities.facts[&C::NativeDuration].status,
            CapabilityStatus::Unknown
        );
        assert_eq!(
            before.capabilities.facts[&C::NativeTurnFacts].status,
            CapabilityStatus::Unknown
        );
        let (_sender, cancel) = mpsc::channel();
        let mut seen = false;
        let mut streamed_duration = None;
        let output = runtime
            .run_turn(
                "local",
                "claude",
                AgentTurnRequest {
                    image_offsets: &[],
                    elicitation_handler: None,
                    cwd: root.path(),
                    prompt: "duration",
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
                    streamed_duration = snapshot.provider_duration_ms;
                    if snapshot.provider_duration_ms.is_some() {
                        assert_eq!(
                            query().capabilities.facts[&C::NativeDuration].status,
                            CapabilityStatus::Supported
                        );
                        seen = true;
                    }
                },
            )
            .unwrap();
        assert_eq!(seen, expected_support);
        assert_eq!(output.assistant_message, "OK");
        assert!(!output.interrupted);
        assert_eq!(output.provider_turn_id, None);
        assert_eq!(streamed_duration, expected_duration);
        assert!(output.provider_turns.is_empty());
        assert!(output.native_tool_bindings.is_empty());
        let after = query();
        assert_eq!(
            after.capabilities.facts[&C::NativeDuration].status,
            if expected_support {
                CapabilityStatus::Supported
            } else {
                CapabilityStatus::Unknown
            }
        );
        assert_eq!(after.instance_id, before.instance_id);
        assert_eq!(
            after.capabilities.actual_declaration,
            before.capabilities.actual_declaration
        );
        for (key, fact) in before.capabilities.facts {
            if key != C::NativeDuration {
                assert_eq!(after.capabilities.facts[&key], fact);
            }
        }
        runtime.invalidate("claude", || {});
    }
}
