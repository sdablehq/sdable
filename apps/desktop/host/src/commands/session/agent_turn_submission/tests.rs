#![cfg(test)]
use super::*;
use serde_json::json;

#[test]
fn predefined_titles_require_explicit_source_and_do_not_authorize_commands() {
    use sdable_core::session::{SessionEventKind as Kind, SessionMessageSource as Source};
    assert!(
        validate_predefined_message(Kind::UserMessage, Some(Source::Sdable), Some("Refine plan"))
            .is_ok()
    );
    assert!(validate_predefined_message(Kind::UserMessage, Some(Source::Sdable), None).is_err());
    assert!(validate_predefined_message(Kind::HumanCommand, None, Some(" ")).is_err());
    assert!(validate_predefined_message(Kind::UserMessage, None, Some("Refine plan")).is_err());
    assert!(validate_predefined_message(Kind::UserMessage, None, None).is_ok());
    let fingerprint = |title| {
        submission_fingerprint(
            "model",
            None,
            None,
            "Exact body",
            &[],
            &[],
            sdable_core::session_context::OutputLocale::EnUs,
            agents::AgentPermissionMode::RequestApproval,
            None,
            Some(Source::Sdable),
            Kind::UserMessage,
            Some(title),
            None,
        )
        .unwrap()
    };
    assert_ne!(fingerprint("Refine plan"), fingerprint("Other title"));
    assert_eq!(fingerprint("Refine plan"), fingerprint("Refine plan"));
}

#[test]
fn predefined_content_survives_serialization() {
    let parts = sdable_core::session::predefined_message_parts(
        "user:turn:one",
        "Exact task\nHuman guidance",
    );
    let restored: Vec<sdable_core::session::SessionMessagePart> =
        serde_json::from_str(&serde_json::to_string(&parts).unwrap()).unwrap();
    assert_eq!(restored.len(), 1);
    assert_eq!(restored[0].text, "Exact task\nHuman guidance");
    assert_eq!(restored[0].id, "user:turn:one:task");
}

#[test]
fn all_product_input_kinds_share_source_without_elevating_discussion() {
    use sdable_core::session::{SessionEventKind as Kind, SessionMessageSource as Source};
    assert_eq!(
        input_message_source(Kind::UserMessage, None),
        Some(Source::Composer)
    );
    assert_eq!(
        input_message_source(Kind::UserMessage, Some(Source::Sdable)),
        Some(Source::Sdable)
    );
    for kind in [Kind::HumanCommand, Kind::SystemNotice] {
        assert_eq!(input_message_source(kind, None), Some(Source::Sdable));
    }
    assert_eq!(input_message_source(Kind::AssistantMessage, None), None);
}

#[test]
fn source_is_part_of_submission_replay_identity() {
    use sdable_core::session::{SessionEventKind, SessionMessageSource};
    let fingerprint = |source| {
        submission_fingerprint(
            "model",
            None,
            None,
            "same text",
            &[],
            &[],
            sdable_core::session_context::OutputLocale::ZhCn,
            agents::AgentPermissionMode::RequestApproval,
            None,
            source,
            SessionEventKind::UserMessage,
            None,
            None,
        )
        .unwrap()
    };
    assert_ne!(
        fingerprint(Some(SessionMessageSource::Sdable)),
        fingerprint(Some(SessionMessageSource::Composer))
    );
    assert_ne!(
        fingerprint(Some(SessionMessageSource::Sdable)),
        fingerprint(None)
    );
    assert_eq!(
        fingerprint(Some(SessionMessageSource::Sdable)),
        fingerprint(Some(SessionMessageSource::Sdable))
    );
}

fn fingerprint(content: &str, permission_mode: agents::AgentPermissionMode) -> String {
    submission_fingerprint(
        "model",
        Some("high"),
        Some("fast"),
        content,
        &[],
        &[],
        sdable_core::session_context::OutputLocale::ZhCn,
        permission_mode,
        None,
        None,
        sdable_core::session::SessionEventKind::UserMessage,
        None,
        None,
    )
    .unwrap()
}

#[test]
fn legacy_queued_interaction_keeps_admitted_fingerprint() {
    use sdable_core::session::{
        InteractionKind, InteractionResult, QueuedMessageInput, SessionInteraction,
        SessionMessageSource,
    };
    let mut item = SessionInteraction {
        source_call: None,
        interaction_id: "request:one".into(),
        project_id: ProjectId::from("project:test".to_owned()),
        source_session_id: None,
        change_id: None,
        origin_turn_id: None,
        kind: InteractionKind::Url,
        payload: json!({"kind":"url","arguments":{"message":"Review","url":"https://example.com"}}),
        deferred: true,
        revision: 1,
        created_sequence: None,
        result: Some(InteractionResult::Answered {
            response: json!({"action":"accept","content":null}),
        }),
        delivered_to_turn_id: None,
        continuation: None,
    };
    let mut input = QueuedMessageInput {
        image_offsets: Vec::new(),
        intent_snapshot: None,
        model: "model".into(),
        reasoning_effort: None,
        service_tier: None,
        content: "Human processed this interaction; read humanInteractions".into(),
        images: vec![],
        output_locale: "en-US".into(),
        permission_mode: "requestApproval".into(),
    };
    let old = agent_runtime::AgentInputDisplay::for_queued_interaction(
        &input,
        SessionMessageSource::Sdable,
        None,
    )
    .unwrap();
    let current = agent_runtime::AgentInputDisplay::for_queued_interaction(
        &input,
        SessionMessageSource::Sdable,
        Some(&item),
    )
    .unwrap();
    let fingerprint = |title: Option<&str>| {
        submission_fingerprint(
            &input.model,
            None,
            None,
            &input.content,
            &[],
            &[],
            sdable_core::session_context::OutputLocale::EnUs,
            agents::AgentPermissionMode::RequestApproval,
            None,
            Some(SessionMessageSource::Sdable),
            current.kind,
            title,
            None,
        )
        .unwrap()
    };
    let old_fingerprint = fingerprint(old.display_text.as_deref());
    let replay_fingerprint = fingerprint(current.display_text.as_deref());
    assert_eq!(old_fingerprint, replay_fingerprint);
    let mut store = sdable_core::session::SessionStore::default();
    let session = store
        .open_global_session(
            &item.project_id,
            sdable_core::session::SessionSpace::Changes,
            "codex".into(),
            "old-queue".into(),
        )
        .unwrap()
        .id;
    let turn = sdable_core::session::TurnId::from("old-turn".to_owned());
    store
        .begin_turn(
            turn.clone(),
            &session,
            input.model.clone(),
            None,
            None,
            None,
            old_fingerprint,
            "assistant:old".into(),
            1,
        )
        .unwrap();
    assert!(
        store
            .turn_for_submission(&turn, &session, &replay_fingerprint)
            .unwrap()
            .is_some()
    );
    assert!(
        store
            .turn_for_submission(&turn, &session, &fingerprint(None))
            .is_err()
    );
    input.content = agent_runtime::SessionController::ordinary_continuation_content(&item)
        .unwrap()
        .unwrap();
    assert!(
        agent_runtime::AgentInputDisplay::for_queued_interaction(
            &input,
            SessionMessageSource::Sdable,
            Some(&item)
        )
        .unwrap()
        .display_text
        .is_none()
    );
    item.kind = InteractionKind::DefinitionRevision;
    assert!(
        agent_runtime::AgentInputDisplay::for_queued_interaction(
            &input,
            SessionMessageSource::Sdable,
            Some(&item)
        )
        .unwrap()
        .display_text
        .is_some()
    );
}

#[test]
fn submission_fingerprint_preserves_exact_input_and_permission() {
    let first = fingerprint("continue", agents::AgentPermissionMode::RequestApproval);
    assert_eq!(
        first,
        fingerprint("continue", agents::AgentPermissionMode::RequestApproval)
    );
    assert_ne!(
        first,
        fingerprint("changed", agents::AgentPermissionMode::RequestApproval)
    );
    assert_ne!(
        fingerprint("  continue\n", agents::AgentPermissionMode::RequestApproval),
        first
    );
    assert_ne!(
        first,
        fingerprint("continue", agents::AgentPermissionMode::FullAccess)
    );
}

#[test]
fn turn_id_rejects_noncanonical_or_unbounded_values() {
    let turn_id = canonical_turn_id("turn:one".to_string()).unwrap();
    assert_eq!(visible_event_id("user", &turn_id), "user:turn:one");
    assert_eq!(
        visible_event_id("assistant", &turn_id),
        "assistant:turn:one"
    );
    assert!(canonical_turn_id(" turn:one".to_string()).is_err());
    assert!(canonical_turn_id("x".repeat(201)).is_err());
}

#[test]
fn child_dispatch_accepts_only_the_exact_claimed_processed_interaction_input() {
    use sdable_core::session::{
        AgentTurnStatus, InteractionContinuation, InteractionKind, InteractionResult,
        QueuedMessageInput, SessionMessageSource, SessionSpace, SessionStore, TurnId,
    };
    let mut store = SessionStore::default();
    let project = ProjectId::from("child-continuation".to_owned());
    let parent = store
        .open_global_session(
            &project,
            SessionSpace::Changes,
            "agent".into(),
            "parent".into(),
        )
        .unwrap();
    let parent_turn = TurnId::from("parent-turn".to_owned());
    store
        .begin_turn(
            parent_turn.clone(),
            &parent.id,
            "parent-model".into(),
            None,
            None,
            None,
            "parent-input".into(),
            "parent-event".into(),
            1,
        )
        .unwrap();
    store.mark_turn_running(&parent_turn).unwrap();
    let child = store
        .admit_delegated_session(
            &parent.id,
            &parent_turn,
            "create-child",
            "Inspect",
            "agent",
            "child-model",
            None,
            None,
        )
        .unwrap()
        .session;
    store
        .bind_delegated_workspace(&child.id, "/bound/workspace".into())
        .unwrap();
    let child_turn = TurnId::from("child-turn".to_owned());
    store
        .begin_turn(
            child_turn.clone(),
            &child.id,
            "child-model".into(),
            None,
            None,
            None,
            "child-input".into(),
            "child-event".into(),
            2,
        )
        .unwrap();
    store
        .submit_interaction(
            "child-question",
            &child.id,
            Some(&child_turn),
            InteractionKind::Form,
            json!({}),
            false,
        )
        .unwrap();
    store
        .finish_turn(&child_turn, AgentTurnStatus::Completed, None, None, 3)
        .unwrap();
    store
        .process_interaction("child-question", 0, InteractionResult::Ignored)
        .unwrap();
    let turn = TurnId::from("child-continuation".to_owned());
    let input = QueuedMessageInput {
        image_offsets: Vec::new(),
        intent_snapshot: None,
        model: "child-model".into(),
        reasoning_effort: None,
        service_tier: None,
        content: "Continue this processed question".into(),
        images: vec![],
        output_locale: "en-US".into(),
        permission_mode: "requestApproval".into(),
    };
    store
        .enqueue_message(&child.id, turn.clone(), input.clone())
        .unwrap();
    store
        .record_interaction_continuation(
            "child-question",
            InteractionContinuation {
                command_id: "continue".into(),
                turn_id: Some(turn.clone()),
                error: None,
            },
        )
        .unwrap();
    let check = |store: &SessionStore, source, content: &str, replay| {
        require_submission_actor(
            store,
            &child,
            &turn,
            source,
            &sdable_core::action::ActionActor::Human,
            &input.model,
            None,
            None,
            content,
            &[],
            &[],
            sdable_core::session_context::OutputLocale::EnUs,
            agents::AgentPermissionMode::RequestApproval,
            replay,
        )
    };
    assert!(
        check(
            &store,
            Some(SessionMessageSource::Sdable),
            &input.content,
            false,
        )
        .is_err()
    );
    assert_eq!(
        store
            .claim_queued_message(&child.id)
            .unwrap()
            .unwrap()
            .turn_id,
        turn
    );
    assert!(
        check(
            &store,
            Some(SessionMessageSource::Composer),
            &input.content,
            false,
        )
        .is_err()
    );
    assert!(
        check(
            &store,
            Some(SessionMessageSource::Sdable),
            "replace work or permission",
            false,
        )
        .is_err()
    );
    check(
        &store,
        Some(SessionMessageSource::Sdable),
        &input.content,
        false,
    )
    .unwrap();
    store
        .begin_turn(
            turn.clone(),
            &child.id,
            "child-model".into(),
            None,
            None,
            None,
            "continuation-input".into(),
            "continuation-event".into(),
            4,
        )
        .unwrap();
    store.release_queued_message(&child.id, &turn, "response lost".into());
    assert!(
        check(
            &store,
            Some(SessionMessageSource::Sdable),
            &input.content,
            false,
        )
        .is_err()
    );
    assert!(
        store
            .turn_for_submission(&turn, &child.id, "wrong-fingerprint")
            .is_err()
    );
    let replay = store
        .turn_for_submission(&turn, &child.id, "continuation-input")
        .unwrap()
        .is_some();
    assert!(replay);
    check(
        &store,
        Some(SessionMessageSource::Sdable),
        &input.content,
        replay,
    )
    .unwrap();
    assert_eq!(
        store
            .session(&child.id)
            .unwrap()
            .delegated_workspace
            .as_deref(),
        Some("/bound/workspace")
    );
}

#[test]
fn all_submission_entries_prepare_one_display_contract() {
    use sdable_core::session::{SessionEventKind as Kind, SessionMessageSource as Source};
    for (kind, requested, title, expected) in [
        (Kind::UserMessage, None, None, Source::Composer),
        (
            Kind::UserMessage,
            Some(Source::Sdable),
            Some("Refine plan"),
            Source::Sdable,
        ),
        (
            Kind::HumanCommand,
            None,
            Some("Advance current Change"),
            Source::Sdable,
        ),
        (
            Kind::SystemNotice,
            None,
            Some("Review evidence"),
            Source::Sdable,
        ),
        (
            Kind::SystemNotice,
            Some(Source::Delegated),
            Some("Subagent result received"),
            Source::Delegated,
        ),
        (
            Kind::UserMessage,
            Some(Source::Sdable),
            Some(
                crate::i18n::continue_interaction_command(
                    sdable_core::session_context::OutputLocale::ZhCn,
                )
                .title,
            ),
            Source::Sdable,
        ),
        (
            Kind::UserMessage,
            Some(Source::Sdable),
            Some(
                crate::i18n::continue_interaction_command(
                    sdable_core::session_context::OutputLocale::EnUs,
                )
                .title,
            ),
            Source::Sdable,
        ),
    ] {
        let display = prepare_submission_display(
            kind,
            requested,
            title.map(str::to_owned),
            0,
            Vec::new(),
            false,
            None,
        )
        .unwrap();
        let event = display.to_session_event("user:submission".into(), 0, "Exact body", &[]);
        assert_eq!(event.source, Some(expected));
        assert_eq!(event.kind, kind);
        assert_eq!(event.content, title.unwrap_or("Exact body"));
        assert_eq!(
            event.parts.first().map(|part| part.text.as_str()),
            title.map(|_| "Exact body")
        );
    }
    assert!(
        prepare_submission_display(
            Kind::UserMessage,
            Some(Source::Sdable),
            None,
            0,
            Vec::new(),
            false,
            None
        )
        .is_err()
    );
    assert!(
        prepare_submission_display(
            Kind::UserMessage,
            Some(Source::Sdable),
            None,
            0,
            Vec::new(),
            true,
            None
        )
        .is_ok()
    );
    assert!(
        prepare_submission_display(
            Kind::UserMessage,
            Some(Source::Composer),
            None,
            0,
            Vec::new(),
            true,
            None
        )
        .is_err()
    );
    assert!(
        prepare_submission_display(
            Kind::UserMessage,
            None,
            Some("Unexpected title".into()),
            0,
            Vec::new(),
            false,
            None,
        )
        .is_err()
    );
}

#[test]
fn composer_image_input_excludes_review_material_and_delegated_work() {
    use sdable_core::session::{SessionEventKind as Kind, SessionMessageSource as Source};
    assert!(admits_composer_image_input(Kind::UserMessage, None));
    assert!(admits_composer_image_input(
        Kind::UserMessage,
        Some(Source::Composer)
    ));
    assert!(!admits_composer_image_input(
        Kind::SystemNotice,
        None
    ));
    assert!(!admits_composer_image_input(
        Kind::UserMessage,
        Some(Source::Sdable)
    ));
    assert!(!admits_composer_image_input(
        Kind::UserMessage,
        Some(Source::Delegated)
    ));
    assert!(!admits_composer_image_input(
        Kind::HumanCommand,
        Some(Source::Composer)
    ));
}
