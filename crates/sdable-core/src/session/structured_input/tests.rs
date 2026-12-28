#![cfg(test)]

use super::*;
use crate::project::ProjectId;
use crate::session::*;
use serde_json::json;

fn annotation(mode: &str, text: &str) -> StructuredInput {
    serde_json::from_value(json!({
        "text":text, "blocks":[{"type":"annotation", "mode":mode,
            "target":{"title":"<试验> & 首页","experiment":"trial","revision":6,"workspaceRevision":4,"entry":"index.html","format":"web"},
            "notes":[{"id":"one","text":"改小 & </comment>","scene":"one","locator":"a > b",
                "screen":{"width":500,"height":200},"capture":{"entry":"index.html","capturedAt":1000,
                "area":{"x":50,"y":30,"width":100,"height":80},"anchor":{"identity":4321}}},
                {"id":"two","text":"改颜色","scene":"legacy","locator":"","screen":{"width":800,"height":200}}]}]
    })).unwrap()
}

#[test]
fn xml_is_an_escaped_delivery_projection_and_only_edits_supply_instructions() {
    for mode in ["edit", "quote"] {
        let input = annotation(mode, "先看看");
        input.validate("先看看").unwrap();
        let mut agent = AgentInput {
            instructions: "base".into(),
            context: json!({"existing":true}),
            user_message: "先看看".into(),
        };
        input.apply(&mut agent);
        assert_eq!(agent.context, json!({"existing":true}));
        assert_eq!(
            agent.instructions.contains("sdable_experiment_update"),
            mode == "edit"
        );
        assert!(agent.user_message.starts_with("先看看\n\n<annotations"));
        assert!(agent.user_message.contains("&lt;试验&gt; &amp; 首页"));
        assert!(agent.user_message.contains("改小 &amp; &lt;/comment&gt;"));
        assert!(agent.user_message.contains("a &gt; b"));
        assert!(agent.user_message.contains("<revision>6</revision>"));
        assert!(
            agent
                .user_message
                .contains("<workspaceRevision>4</workspaceRevision>")
        );
        assert!(
            agent
                .user_message
                .contains("<region x=\"50\" y=\"30\" width=\"100\" height=\"80\" />")
        );
        assert!(agent.user_message.contains("<scene>legacy</scene>"));
        assert!(!agent.user_message.contains("4321"));
        assert!(!agent.user_message.contains("sdable_experiment_update"));
        assert_eq!(agent.user_message.matches("<annotation index=").count(), 2);
    }
}

#[test]
fn retry_checks_blocks_and_terminal_cleanup_preserves_the_user_input() {
    let mut store = SessionStore::default();
    let session = store
        .open_global_session(
            &ProjectId::from("p".to_owned()),
            SessionSpace::Changes,
            "codex".into(),
            "open".into(),
        )
        .unwrap();
    store
        .bind_intent(&session.id, AgentTrigger::ChangesNewSession)
        .unwrap();
    let turn = TurnId::from("turn:annotated".to_owned());
    let blocks = annotation("edit", "");
    let input = QueuedMessageInput {
        content: blocks.plain_text(),
        images: vec![],
        image_offsets: vec![],
        model: "model".into(),
        reasoning_effort: None,
        service_tier: None,
        output_locale: "zh-CN".into(),
        permission_mode: "requestApproval".into(),
        intent_snapshot: Some(IntentPromptSnapshot {
            intent: AgentIntent::Discuss,
            configuration_revision: 1,
            prompt: "test".into(),
            subagent_model_preference: None,
        }),
    };
    assert_eq!(input.content, "改小 & </comment>\n改颜色");
    assert!(blocks.body().starts_with("<annotations"));
    assert!(blocks.validate("forged").is_err());
    store
        .enqueue_with_blocks(
            &session.id,
            turn.clone(),
            input.clone(),
            Some(blocks.clone()),
        )
        .unwrap();
    store.scrub_terminal_queue_input(&turn);
    store
        .enqueue_with_blocks(
            &session.id,
            turn.clone(),
            input.clone(),
            Some(blocks.clone()),
        )
        .unwrap();
    assert!(
        store
            .enqueue_with_blocks(
                &session.id,
                turn.clone(),
                input,
                Some(annotation("quote", ""))
            )
            .is_err()
    );
    let restored: MessageQueue = serde_json::from_str(
        &serde_json::to_string(&store.message_queue(&session.id).unwrap()).unwrap(),
    )
    .unwrap();
    assert!(restored.messages[0].input.content.is_empty());
    assert_eq!(restored.messages[0].structured.as_ref(), Some(&blocks));
}
