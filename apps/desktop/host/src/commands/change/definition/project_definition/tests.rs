#![cfg(test)]
use super::*;
use sdable_core::session::{SessionSpace, SessionStore};

fn review() -> DefinitionReviewBundle {
    serde_json::from_value(serde_json::json!({"version":1,"locale":"en-US","title":"Empty state","description":"Show No items yet","documents":{"proposal":"## Why\n\nClear wording","design":"## Context\n\nDisplay only","tasks":"## 1. Work\n\n- [ ] Update label","specs":[]}})).unwrap()
}

#[test]
fn project_definition_requires_a_visible_title_and_exact_confirmed_payload() {
    let input = review();
    validate_project_review(&input).unwrap();
    let mut changed = input.clone();
    changed.title = None;
    assert!(validate_project_review(&changed).is_err());
}

#[test]
fn creation_accepts_only_new_intent_fields_and_never_an_existing_change_id() {
    let schema = creation_schema();
    assert_eq!(schema["additionalProperties"], false);
    assert_eq!(
        schema["required"],
        serde_json::json!(["title", "description"])
    );
    for field in ["story", "contract", "changeId"] {
        assert!(schema["properties"].get(field).is_none());
    }
}
#[test]
fn creation_tools_reject_unknown_input_and_accept_corrected_arguments() {
    fn check<T: serde::de::DeserializeOwned>(valid: serde_json::Value, label: &'static str) {
        let handler = agents::tool_handler(move |args| {
            let _: T = agents::decode_tool_arguments(args, label)?;
            Ok(serde_json::json!("accepted"))
        });
        let mut invalid = valid.clone();
        invalid["unexpected"] = true.into();
        let reply = handler(invalid).unwrap();
        assert!(reply.is_error && reply.message.contains("unexpected"));
        assert!(reply.data.is_none());
        assert!(!handler(valid).unwrap().is_error);
    }
    check::<SimpleChangeInput>(
        serde_json::json!({"title":"Change","description":"Work"}),
        "Change",
    );
    check::<super::super::definition_materialization::CreatePrincipleInput>(
        serde_json::json!({"title":"Principle","content":"Use the existing schema."}),
        "Principle",
    );
}
#[test]
fn simple_creation_admission_rejects_other_session_terminal_turn_and_downgrade() {
    let project = ProjectId::from("project:creation-admission".to_string());
    let mut store = SessionStore::default();
    let session = store
        .open_global_session(
            &project,
            SessionSpace::Changes,
            "codex".into(),
            "open".into(),
        )
        .unwrap();
    let turn_id = TurnId::from("creation-turn".to_string());
    let turn = store
        .begin_turn(
            turn_id,
            &session.id,
            "model".into(),
            None,
            None,
            None,
            "input".into(),
            "event".into(),
            1,
        )
        .unwrap();
    admit_project_change_creation(&session, &turn).unwrap();
    let other = store
        .open_global_session(
            &project,
            SessionSpace::Changes,
            "codex".into(),
            "other".into(),
        )
        .unwrap();
    assert!(admit_project_change_creation(&other, &turn).is_err());
    let mut terminal = turn.clone();
    terminal.status = sdable_core::session::AgentTurnStatus::Completed;
    assert!(admit_project_change_creation(&session, &terminal).is_err());
    let mut confirmed = turn;
    confirmed.confirmed_definition_event_id = Some("proposal".into());
    assert!(admit_project_change_creation(&session, &confirmed).is_err());
}
