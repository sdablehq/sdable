#![cfg(test)]
use super::*;

#[test]
fn rejected_history_pages_never_change_core_or_display_and_current_page_commits_both() {
    for invalidation in [
        "provider",
        "core-provider",
        "generation",
        "revision",
        "current",
    ] {
        let root = tempfile::tempdir().unwrap();
        let project = sdable_core::ProjectId::from("native-commit".to_owned());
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
            .record_provider_session(&sid, "provider".into(), "/work".into())
            .unwrap();
        let tid = TurnId::from("core-turn".to_owned());
        store
            .begin_turn(
                tid.clone(),
                &sid,
                "model".into(),
                None,
                None,
                None,
                "fp".into(),
                "core-output".into(),
                1,
            )
            .unwrap();
        let native = SessionProviderTurn {
            provider_turn_id: "native-turn".into(),
            started_at_ms: None,
            completed_at_ms: None,
            duration_ms: Some(1),
        };
        store
            .record_provider_turns(&tid, "provider", &[native.clone()])
            .unwrap();
        store
            .finish_turn(&tid, AgentTurnStatus::Completed, None, None, 2)
            .unwrap();
        let database = root.path().join("project.sqlite3");
        SessionStore::create_project_database(&database, &project, &store).unwrap();
        let controller = SessionController::new();
        controller.register(&project, database.clone()).unwrap();
        let request = controller
            .begin_native_history_page(sid.as_str(), "provider", "/work", None, 2, false)
            .unwrap()
            .unwrap();
        let mut incoming = event("native-output");
        incoming.provider_turn_id = Some("native-turn".into());
        incoming.parts = predefined_message_parts("native-output", "incoming");
        incoming.content = "incoming".into();
        let mut changed = native;
        changed.duration_ms = Some(99);
        incoming.provider_turns = vec![changed];
        let page = AgentNativeHistoryPage {
            request,
            messages: vec![crate::agent_runtime::ReplayedMessage {
                provider: crate::agent_runtime::providers::AcpProviderId::Custom,
                input_claim: None,
                input_match: None,
                tool_invocation_bindings: Vec::new(),
                event: incoming,
                provider_session_id: Some("provider".into()),
                message_id: None,
                user_content: Vec::new(),
            }],
            native_tool_bindings: Vec::new(),
            next_cursor: None,
            backwards_cursor: None,
            has_earlier: false,
            range_complete: true,
        };
        match invalidation {
            "provider" => controller
                .history
                .bind_live(sid.as_str(), "other-provider", "/work", false)
                .unwrap(),
            "core-provider" => {
                let mut owner = controller.lock_session(&sid).unwrap();
                let mut next = owner.clone();
                next.record_provider_session(&sid, "other-provider".into(), "/work".into())
                    .unwrap();
                owner.persist(next).unwrap();
            }
            "generation" => controller
                .history
                .replace_corrected_turn(
                    sid.as_str(),
                    "old-user",
                    "old-output",
                    event("corrected"),
                    "core-output",
                )
                .unwrap(),
            "revision" => controller
                .history
                .append_input(sid.as_str(), event("core-output"))
                .unwrap(),
            _ => {}
        }
        let before_core = SessionStore::load_project(&database, &project)
            .unwrap()
            .turn(&tid)
            .unwrap();
        let before_display = controller.history_messages(sid.as_str()).unwrap().0;
        let result = controller.finish_native_history_page(sid.as_str(), page);
        let after_core = SessionStore::load_project(&database, &project)
            .unwrap()
            .turn(&tid)
            .unwrap();
        let after_display = controller.history_messages(sid.as_str()).unwrap().0;
        if invalidation == "current" {
            result.unwrap();
            assert_eq!(after_core.provider_turns[0].duration_ms, Some(99));
            assert_eq!(after_display[0].event_id, "core-output");
            assert_eq!(after_display[0].content, "incoming");
        } else {
            assert!(result.is_err(), "{invalidation}");
            assert_eq!(
                after_core, before_core,
                "{invalidation} changed durable Core facts"
            );
            assert_eq!(
                after_display, before_display,
                "{invalidation} changed display"
            );
        }
    }
}
