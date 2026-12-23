#![cfg(test)]
use super::*;
use serde_json::json;

fn fixture() -> (SessionStore, SessionId, TurnId) {
    let mut store = SessionStore::default();
    let session = store
        .open_global_session(
            &ProjectId::from("native-source".to_owned()),
            SessionSpace::Changes,
            "codex".into(),
            "open".into(),
        )
        .unwrap();
    let turn = TurnId::from("core-turn".to_owned());
    store
        .begin_turn(
            turn.clone(),
            &session.id,
            "model".into(),
            None,
            None,
            None,
            "input".into(),
            "assistant".into(),
            1,
        )
        .unwrap();
    (store, session.id, turn)
}
fn native(id: &str, end: Option<u64>) -> SessionProviderTurn {
    SessionProviderTurn {
        provider_turn_id: id.into(),
        started_at_ms: Some(10),
        completed_at_ms: end,
        duration_ms: end.map(|end| end - 10),
    }
}
fn submit(
    store: &mut SessionStore,
    session: &SessionId,
    turn: &TurnId,
    id: &str,
    invocation: &str,
) {
    store
        .submit_interaction(
            id,
            session,
            Some(turn),
            InteractionKind::Questions,
            json!({"kind":"questions","arguments":{"questions":[]}}),
            false,
        )
        .unwrap();
    store
        .record_interaction_source(id, session, invocation)
        .unwrap();
}

#[test]
fn dispatch_keeps_order_and_native_times_across_sqlite_reload_without_settling_core() {
    let (mut store, session, turn) = fixture();
    let status = store.turn(&turn).unwrap().status;
    store
        .record_provider_turns(
            &turn,
            "native-session",
            &[native("first", None), native("second", Some(30))],
        )
        .unwrap();
    store
        .record_provider_turns(&turn, "native-session", &[native("first", Some(20))])
        .unwrap();
    let missing = SessionProviderTurn {
        provider_turn_id: "first".into(),
        started_at_ms: None,
        completed_at_ms: None,
        duration_ms: None,
    };
    assert!(
        !store
            .record_provider_turns(&turn, "native-session", &[missing])
            .unwrap()
    );
    assert_eq!(store.turn(&turn).unwrap().status, status);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("session.sqlite");
    store.persist(&path).unwrap();
    let loaded = SessionStore::load(&path).unwrap();
    let mapped = loaded
        .turn_for_provider_turn(&session, "native-session", "first")
        .unwrap();
    assert_eq!(mapped.event_id, "assistant");
    assert_eq!(
        mapped.provider_turns,
        vec![native("first", Some(20)), native("second", Some(30))]
    );
    assert!(
        loaded
            .turn_for_provider_turn(&session, "another-session", "first")
            .is_none()
    );
    assert!(mapped.provider_turn_id.is_none());
}

#[test]
fn late_receipt_after_answer_and_restart_binds_only_original_call() {
    let (mut store, session, turn) = fixture();
    submit(&mut store, &session, &turn, "one", "call-one");
    submit(&mut store, &session, &turn, "two", "call-two");
    store
        .record_provider_turns(&turn, "native-session", &[native("native-turn", Some(20))])
        .unwrap();
    store
        .finish_turn(&turn, AgentTurnStatus::Completed, None, None, 2)
        .unwrap();
    let response = json!({"answer":"saved"});
    store
        .process_interaction(
            "one",
            0,
            InteractionResult::Answered {
                response: response.clone(),
            },
        )
        .unwrap();
    store
        .record_interaction_response(
            "one",
            &session,
            Some(&turn),
            "questions",
            store.interaction("one").unwrap().payload,
            response,
            None,
        )
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("session.sqlite");
    store.persist(&path).unwrap();
    let mut loaded = SessionStore::load(&path).unwrap();
    assert!(
        loaded
            .bind_tool_source(
                &session,
                &turn,
                "call-one",
                "native-session",
                "native-turn",
                "original-item"
            )
            .unwrap()
    );
    assert!(
        !loaded
            .bind_tool_source(
                &session,
                &turn,
                "call-one",
                "native-session",
                "native-turn",
                "original-item"
            )
            .unwrap()
    );
    assert!(
        loaded
            .interaction("two")
            .unwrap()
            .source_call
            .unwrap()
            .anchor
            .is_none()
    );
    let fact = loaded.interaction_response("one").unwrap();
    assert_eq!(fact.after_part_id.as_deref(), Some("original-item"));
    loaded.persist(&path).unwrap();
    let reopened = SessionStore::load(&path).unwrap();
    assert_eq!(reopened.interaction_response("one"), Some(fact));
    loaded
        .record_provider_turns(
            &turn,
            "native-session",
            &[native("other-native-turn", Some(30))],
        )
        .unwrap();
    let before = serde_json::to_value(&loaded).unwrap();
    assert!(
        loaded
            .bind_tool_source(
                &session,
                &turn,
                "call-one",
                "native-session",
                "native-turn",
                "conflicting-item"
            )
            .is_err()
    );
    assert_eq!(serde_json::to_value(&loaded).unwrap(), before);
    assert!(
        loaded
            .bind_tool_source(
                &session,
                &turn,
                "call-one",
                "native-session",
                "other-native-turn",
                "original-item"
            )
            .is_err()
    );
    assert_eq!(serde_json::to_value(&loaded).unwrap(), before);
    assert!(
        loaded
            .bind_tool_source(
                &session,
                &turn,
                "call-one",
                "foreign",
                "native-turn",
                "original-item"
            )
            .is_err()
    );
}

#[test]
fn historical_native_absence_is_required_explicitly_and_failure_is_not_incomplete() {
    assert!(
        serde_json::from_value::<SessionProviderTurn>(json!({"providerTurnId":"native"})).is_err()
    );
    assert_ne!(
        SessionMessagePartStatus::Failed,
        SessionMessagePartStatus::Incomplete
    );
    assert_eq!(
        serde_json::to_value(SessionMessagePartStatus::Failed).unwrap(),
        json!("failed")
    );
}

#[test]
fn response_audit_fields_do_not_restore_unknown_durable_request_source() {
    let (mut store, session, turn) = fixture();
    let request = json!({"kind":"questions","arguments":{"questions":[]}});
    store
        .submit_interaction(
            "old-request",
            &session,
            Some(&turn),
            InteractionKind::Questions,
            request.clone(),
            false,
        )
        .unwrap();
    let admitted = store
        .record_interaction_response(
            "old-request",
            &session,
            Some(&turn),
            "questions",
            request,
            json!({"answer":"original"}),
            Some(("assistant", "guessed-last-part")),
        )
        .unwrap()
        .fact;
    assert!(store.interaction_source_anchor("old-request").is_none());
    assert_eq!(store.interaction_response("old-request"), Some(admitted));
}

#[test]
fn native_permission_requires_its_original_tool_identity_and_core_turn() {
    let (mut store, session, turn) = fixture();
    let fact = store
        .record_interaction_response(
            "native",
            &session,
            Some(&turn),
            "permission",
            json!({"kind":"permission","arguments":{"toolCall":{"toolCallId":"actual-tool"}}}),
            json!({"outcome":"selected","optionId":"reject"}),
            Some(("assistant", "actual-tool")),
        )
        .unwrap()
        .fact;
    assert_eq!(
        store
            .interaction_source_anchor("native")
            .unwrap()
            .after_part_id,
        "actual-tool"
    );
    for value in [
        InteractionResponseValue::LegacyPermission {
            request: json!({}),
            response: json!({}),
            history_text: "original".into(),
        },
        InteractionResponseValue::LegacyRendered {
            history_text: "original".into(),
            question_answers: None,
        },
        InteractionResponseValue::Validated {
            request: json!({"kind":"permission","arguments":{}}),
            response: json!({}),
        },
    ] {
        store.interaction_responses.get_mut("native").unwrap().value = value;
        assert!(store.interaction_source_anchor("native").is_none());
    }
    store.interaction_responses.insert("native".into(), fact);
    store
        .interaction_responses
        .get_mut("native")
        .unwrap()
        .after_part_id = Some("answer-time-other-part".into());
    assert!(store.interaction_source_anchor("native").is_none());
}

fn tool_message() -> SessionEvent {
    serde_json::from_value(json!({
        "providerTurns":[], "eventId":"assistant", "sequence":1,
        "kind":"assistantMessage", "content":"", "parts":[{
            "id":"tool", "kind":"toolCall", "providerTurnId":null,
            "providerItemId":null
        }]
    }))
    .unwrap()
}

#[test]
fn part_binding_replays_after_reload_with_null_native_fields() {
    let (mut store, session, turn) = fixture();
    submit(&mut store, &session, &turn, "one", "call");
    let message = tool_message();
    assert!(
        store
            .bind_tool_source_to_part(&session, &turn, "call", "tool", &message)
            .unwrap()
    );
    let anchor = store.interaction_source_anchor("one").unwrap();
    let json = serde_json::to_value(&anchor).unwrap();
    assert!(json["providerSessionId"].is_null());
    assert!(json["providerTurnId"].is_null());
    assert_eq!(
        serde_json::from_value::<SessionSourceAnchor>(json).unwrap(),
        anchor
    );
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("session.sqlite");
    store.persist(&path).unwrap();
    let mut loaded = SessionStore::load(&path).unwrap();
    assert!(
        !loaded
            .bind_tool_source_to_part(&session, &turn, "call", "tool", &message)
            .unwrap()
    );
    assert_eq!(loaded.interaction_source_anchor("one"), Some(anchor));
}

#[test]
fn part_binding_rejects_invalid_facts_without_writes() {
    let (mut store, session, turn) = fixture();
    submit(&mut store, &session, &turn, "one", "call");
    let message = tool_message();
    let before = serde_json::to_value(&store).unwrap();
    let mut invalid = vec![message.clone(); 4];
    invalid[0].event_id = "foreign".into();
    invalid[1].kind = SessionEventKind::UserMessage;
    invalid[2].parts[0].kind = SessionMessagePartKind::Text;
    invalid[3].parts.push(message.parts[0].clone());
    for message in invalid {
        assert!(
            store
                .bind_tool_source_to_part(&session, &turn, "call", "tool", &message)
                .is_err()
        );
        assert_eq!(serde_json::to_value(&store).unwrap(), before);
    }
    for (session, turn, invocation, part) in [
        (
            SessionId::from("foreign".to_owned()),
            turn.clone(),
            "call",
            "tool",
        ),
        (
            session.clone(),
            TurnId::from("foreign".to_owned()),
            "call",
            "tool",
        ),
        (session.clone(), turn.clone(), "unknown", "tool"),
        (session.clone(), turn.clone(), "call", "missing"),
    ] {
        assert!(
            store
                .bind_tool_source_to_part(&session, &turn, invocation, part, &message)
                .is_err()
        );
        assert_eq!(serde_json::to_value(&store).unwrap(), before);
    }
    store
        .record_provider_turns(&turn, "native-session", &[native("native-turn", None)])
        .unwrap();
    store
        .bind_tool_source(
            &session,
            &turn,
            "call",
            "native-session",
            "native-turn",
            "tool",
        )
        .unwrap();
    let before = serde_json::to_value(&store).unwrap();
    assert!(
        !store
            .bind_tool_source_to_part(&session, &turn, "call", "tool", &message)
            .unwrap()
    );
    assert_eq!(serde_json::to_value(&store).unwrap(), before);
    let mut conflicting = message;
    conflicting.parts[0].id = "other".into();
    assert!(
        store
            .bind_tool_source_to_part(&session, &turn, "call", "other", &conflicting)
            .is_err()
    );
    assert_eq!(serde_json::to_value(&store).unwrap(), before);
}

#[test]
fn shared_binding_conflict_does_not_partially_bind_other_owners() {
    let (mut store, session, turn) = fixture();
    submit(&mut store, &session, &turn, "one", "call");
    store
        .bind_tool_source_to_part(&session, &turn, "call", "tool", &tool_message())
        .unwrap();
    submit(&mut store, &session, &turn, "two", "call");
    let mut message = tool_message();
    message.parts[0].id = "other".into();
    let before = serde_json::to_value(&store).unwrap();
    assert!(
        store
            .bind_tool_source_to_part(&session, &turn, "call", "other", &message)
            .is_err()
    );
    assert_eq!(serde_json::to_value(&store).unwrap(), before);
    assert!(store.interaction_source_anchor("two").is_none());
}

#[test]
fn invocation_owner_is_exact_session_scoped_and_unique() {
    let (mut store, session, turn) = fixture();
    submit(&mut store, &session, &turn, "one", "call");
    submit(&mut store, &session, &turn, "two", "call");
    assert_eq!(
        store.tool_source_turn(&session, "call").unwrap(),
        Some(turn.clone())
    );
    assert_eq!(store.tool_source_turn(&session, "unknown").unwrap(), None);
    assert_eq!(store.tool_source_turn(&session, "cal").unwrap(), None);
    assert_eq!(
        store
            .tool_source_turn(&SessionId::from("foreign".to_owned()), "call")
            .unwrap(),
        None
    );
    store.interactions.get_mut("two").unwrap().origin_turn_id =
        Some(TurnId::from("other".to_owned()));
    assert!(store.tool_source_turn(&session, "call").is_err());
}

#[test]
fn whole_prompt_duration_is_persisted_without_inventing_a_native_turn() {
    let (mut store, _, turn) = fixture();
    let before_status = store.turn(&turn).unwrap().status;
    assert!(
        store
            .record_provider_duration(&turn, "native-session", Some(1234))
            .unwrap()
    );
    assert!(
        !store
            .record_provider_duration(&turn, "native-session", Some(1234))
            .unwrap()
    );
    assert!(
        store
            .record_provider_duration(&turn, "other-session", Some(9876))
            .is_err()
    );
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("project.sqlite3");
    let project = ProjectId::from("native-source".to_owned());
    SessionStore::create_project_database(&path, &project, &store).unwrap();
    let mut recovered = SessionStore::read_project_snapshot(&path, &project).unwrap();
    let observed = recovered.turn(&turn).unwrap();
    assert_eq!(observed.provider_duration_ms, Some(1234));
    assert_eq!(observed.provider_turns, vec![]);
    assert_eq!(observed.status, before_status);
    assert!(
        recovered
            .record_provider_duration(&turn, "native-session", None)
            .unwrap()
    );
    assert_eq!(recovered.turn(&turn).unwrap().provider_duration_ms, None);
}

#[test]
fn project_plan_versions_bind_independent_parts_in_one_turn_and_replay_after_reopen() {
    let (mut store, session, turn) = fixture();
    store.mark_turn_running(&turn).unwrap();
    let project = store.session(&session).unwrap().project_id;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("project.sqlite3");
    SessionStore::create_project_database(&path, &project, &store).unwrap();
    let repo = DefinitionPlanRepository::open(&path, &project).unwrap();
    for request in ["one", "two"] {
        let review = serde_json::from_value(json!({
            "version":1,"locale":"en-US","description":request,"title":request,
            "documents":{"proposal":"Proposal","design":"Design","tasks":"Task","specs":[]}
        }))
        .unwrap();
        repo.publish_project_submission(
            ProjectPlanSubmission {
                request_id: request,
                target: None,
                review: &review,
                material_commit: "material",
                source_ref: "HEAD",
                source_session: Some(session.as_str()),
                source_turn: Some(&turn),
            },
            || Ok(()),
            |_, _| {},
        )
        .unwrap();
    }
    let read = || {
        SessionStore::read_project_scope(
            &path,
            &project,
            &SessionReadScope::Session(session.clone()),
        )
        .unwrap()
    };
    let previous = read();
    let mut next = previous.clone();
    let mut message = tool_message();
    let mut second = message.parts[0].clone();
    second.id = "second".into();
    message.parts.push(second);
    for (request, part) in [("two", "second"), ("one", "tool")] {
        assert_eq!(
            next.tool_source_turn(&session, request).unwrap().as_ref(),
            Some(&turn)
        );
        assert!(
            next.bind_tool_source_to_part(&session, &turn, request, part, &message)
                .unwrap()
        );
    }
    assert!(
        next.bind_tool_source_to_part(&session, &turn, "two", "tool", &message)
            .is_err()
    );
    next.persist_project_delta(&path, &project, &previous)
        .unwrap();
    let mut reopened = read();
    assert!(
        !reopened
            .bind_tool_source_to_part(&session, &turn, "two", "second", &message)
            .unwrap()
    );
    let plans = repo.linked_project_plans(session.as_str()).unwrap();
    let anchors: Vec<_> = plans
        .iter()
        .map(|plan| plan.source_anchor.as_ref().unwrap().after_part_id.as_str())
        .collect();
    assert_eq!(anchors, ["tool", "second"]);
}

#[test]
fn initiative_registration_and_submission_keep_independent_message_sources_after_reopen() {
    use crate::initiative_plan::{
        InitiativePlanCreate, InitiativePlanRepository, InitiativePlanTarget, InitiativePlanUpdate,
    };
    let (store, session, turn) = fixture();
    let project = store.session(&session).unwrap().project_id;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("project.sqlite3");
    SessionStore::create_project_database(&path, &project, &store).unwrap();
    let repo = InitiativePlanRepository::open(&path, &project).unwrap();
    let register = |request, title| {
        repo.create_draft_with_source(
            InitiativePlanCreate {
                request_id: request,
                title,
                description: "Goal",
                target: &InitiativePlanTarget::Create,
                destination_ref: "refs/heads/main",
                base_commit: "base",
                members: &[],
                source_session: Some(session.as_str()),
            },
            Some(turn.as_str()),
        )
    };
    assert!(register("failed", "").is_err());
    let draft = register("register", "Original").unwrap();
    let initial = draft.current.unwrap();
    let plans = DefinitionPlanRepository::open(&path, &project).unwrap();
    let members = ["A", "B"].map(|name| {
        let review = serde_json::from_value(json!({
            "version":1, "locale":"en-US", "title":name, "description":name,
            "documents":{"proposal":"P","design":"D","tasks":"T","specs":[]},
        }))
        .unwrap();
        let version = plans
            .publish_project_submission(
                ProjectPlanSubmission {
                    request_id: name,
                    target: None,
                    review: &review,
                    material_commit: "base",
                    source_ref: "refs/heads/main",
                    source_session: Some(session.as_str()),
                    source_turn: None,
                },
                || Ok(()),
                |_, _| {},
            )
            .unwrap();
        crate::initiative_plan::InitiativeMemberRequest {
            member: crate::initiative_plan::InitiativeMemberInput::Plan {
                plan_id: version.plan_id,
                version_id: version.version_id,
            },
            depends_on: vec![],
        }
    });
    let latest = repo
        .update_draft(InitiativePlanUpdate {
            request_id: "edit",
            initiative_id: &draft.initiative_id,
            title: "Latest",
            description: "Updated goal",
            members: &members,
        })
        .unwrap();
    assert_eq!(
        register("register", "Original").unwrap().current.unwrap(),
        initial
    );
    for request in ["submit:z", "submit:a", "submit:a"] {
        repo.record_view_source(
            request,
            &draft.initiative_id,
            &latest.version_id,
            turn.as_str(),
        )
        .unwrap();
    }
    let read = || {
        SessionStore::read_project_scope(
            &path,
            &project,
            &SessionReadScope::Session(session.clone()),
        )
        .unwrap()
    };
    let previous = read();
    assert_eq!(previous.tool_source_turn(&session, "failed").unwrap(), None);
    let mut next = previous.clone();
    let mut message = tool_message();
    let mut second = message.parts[0].clone();
    second.id = "second".into();
    message.parts.push(second);
    let mut third = message.parts[0].clone();
    third.id = "third".into();
    message.parts.push(third);
    for (request, part) in [
        ("register", "tool"),
        ("submit:z", "second"),
        ("submit:a", "third"),
    ] {
        assert!(
            next.bind_tool_source_to_part(&session, &turn, request, part, &message)
                .unwrap()
        );
    }
    next.persist_project_delta(&path, &project, &previous)
        .unwrap();
    let mut reopened = read();
    assert!(
        !reopened
            .bind_tool_source_to_part(&session, &turn, "register", "tool", &message)
            .unwrap()
    );

    let authority =
        crate::authority_storage::AuthorityRepository::open_project(&path, &project).unwrap();
    let entry = authority
        .project_plan_reader_entry(&project, session.as_str())
        .unwrap();
    assert_eq!(entry.initiative_entries.len(), 1);
    assert_eq!(entry.initiative_entries[0].version_id, latest.version_id);
    assert!(!entry.initiative_entries[0].complete);
    assert_eq!(entry.initiative_anchors.len(), 3);
    for (request, registered, version, part) in [
        ("register", true, initial.version_id, "tool"),
        ("submit:z", false, latest.version_id.clone(), "second"),
        ("submit:a", false, latest.version_id, "third"),
    ] {
        let anchor = entry
            .initiative_anchors
            .iter()
            .find(|anchor| anchor.request_id == request)
            .unwrap();
        assert_eq!(anchor.registered, registered);
        assert_eq!(anchor.source_anchor.after_part_id, part);
        assert_eq!(anchor.review_identity, draft.initiative_id);
        assert_eq!(anchor.version_id, version);
    }
}
