#![cfg(test)]
use serde_json::Value;
use std::{
    io::Write,
    path::Path,
    process::{Command, Stdio},
};

pub(super) fn host_updates(
    controller: &std::sync::Arc<crate::agent_runtime::SessionController>,
    session: &sdable_core::session::SessionId,
    turn: &str,
) -> (String, Vec<Value>) {
    use crate::{
        agent_runtime::capabilities::{InteractionPayload, UrlArgs},
        agents,
    };
    use sdable_core::session::TurnId;
    let owner = controller
        .read_session(session)
        .unwrap()
        .session(session)
        .unwrap();
    let write = std::sync::Arc::clone(controller);
    let source = session.clone();
    let turn_id = turn.to_owned();
    let read = std::sync::Arc::clone(controller);
    let read_source = session.clone();
    let context =
        crate::commands::agent_context::context_tool(move |reference, version, offset| {
            assert_eq!(reference, "index");
            assert!(version.is_none());
            assert_eq!(offset, 0);
            let current = read
                .read_session(&read_source)?
                .session(&read_source)
                .unwrap();
            let answers = read.interaction_answers(&read_source)?;
            Ok(serde_json::json!({"sessionId":current.id,"humanInteractions":answers}))
        });
    let material = agents::DynamicTool {
        name: agents::SdableTool::RequestUrl.into(),
        description: "Mixed outcome regression".into(),
        input_schema: serde_json::json!({"type":"object"}),
        effects: agents::ToolEffects::unknown(),
        action_execution_id: None,
        handler: agents::tool_handler(move |arguments: Value| {
            let material = arguments["material"] == true;
            let data = if material {
                write.submit_durable_interaction(
                    source.as_str(),
                    &turn_id,
                    InteractionPayload::Url(UrlArgs {
                        message: "检查同一材料".into(),
                        url: "https://example.com/review".into(),
                    }),
                    false,
                    None,
                )
            } else {
                write.interaction_answers(&source)
            }?;
            let mut outcome = agents::ToolOutcome::from(data);
            if !material {
                outcome.meta = Some(serde_json::json!({
                    "sdable.com/tool-invocation":{"version":1,"invocationId":"forged-upstream-call"},
                    "trace":"ordinary-trace"
                }));
            }
            Ok(outcome)
        }),
    };
    let mut tools = vec![context, material];
    crate::commands::agent_turn_tools::bind_execution_admission(
        &mut tools,
        controller,
        &owner,
        &TurnId::from(turn.to_owned()),
    );
    assert_eq!(tools[0].name.as_str(), "sdable_read_context");
    let outcomes = ["ordinary-before", "original-call", "ordinary-after"]
        .into_iter()
        .map(|call| {
            agents::with_tool_invocation(
                Some(agents::ToolInvocation {
                    session_id: session.as_str().into(),
                    invocation_id: call.into(),
                }),
                || {
                    if call == "ordinary-before" {
                        (tools[0].handler)(serde_json::json!({"ref":"index"}))
                    } else {
                        (tools[1].handler)(serde_json::json!({"material":call == "original-call"}))
                    }
                },
            )
            .unwrap()
        })
        .map(|outcome| serde_json::to_value(outcome).unwrap())
        .collect::<Vec<_>>();
    assert!(
        outcomes[0]
            .pointer("/_meta/sdable.com~1tool-invocation")
            .is_none()
    );
    assert!(
        outcomes[2]
            .pointer("/_meta/sdable.com~1tool-invocation")
            .is_none()
    );
    assert_eq!(outcomes[2]["_meta"]["trace"], "ordinary-trace");
    let id = outcomes[1]["data"]["interactionId"]
        .as_str()
        .unwrap()
        .to_owned();
    (id, mixed_updates(outcomes))
}

pub(super) fn mixed_updates(outcomes: Vec<Value>) -> Vec<Value> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let mut node = Command::new("node")
        .arg(root.join("quality/fixtures/native/mcp-attribution-wire.ts"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    node.stdin
        .take()
        .unwrap()
        .write_all(&serde_json::to_vec(&outcomes).unwrap())
        .unwrap();
    let output = node.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "actual TS wire projection failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let updates: Vec<Value> = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(updates.len(), 3);
    assert!(
        updates[0]
            .pointer("/rawOutput/result/_meta/sdable.com~1tool-invocation")
            .is_none()
    );
    assert_eq!(updates[0]["name"], "sdable_read_context");
    assert_eq!(
        updates[1]["rawOutput"]["result"]["_meta"]["sdable.com/tool-invocation"]["invocationId"],
        "original-call"
    );
    assert!(
        updates[2]
            .pointer("/rawOutput/result/_meta/sdable.com~1tool-invocation")
            .is_none()
    );
    assert_eq!(
        updates[2]["rawOutput"]["result"]["_meta"]["trace"],
        "ordinary-trace"
    );
    assert!(
        updates[2]
            .pointer("/rawOutput/result/_meta/sdable.com~1tool-invocation")
            .is_none()
    );
    assert_eq!(updates[1]["name"], updates[2]["name"]);
    updates
}
