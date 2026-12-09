#![cfg(test)]
use super::*;

#[test]
fn lifecycle_defines_every_durable_stage() {
    assert_eq!(
        lifecycle_definitions()
            .iter()
            .map(|item| item.stage)
            .collect::<Vec<_>>(),
        vec![
            Stage::Draft,
            Stage::Running,
            Stage::Ready,
            Stage::Done,
            Stage::Cancelled
        ]
    );
}

#[test]
fn context_change_projection_is_bounded_and_does_not_copy_nested_links() {
    let project = ProjectId::from("project:context-summary".to_string());
    let mut authority = crate::authority::AuthorityStore::default();
    let mut ids = Vec::new();
    for index in 0..6 {
        let change = authority
            .create_change_with_description(
                &project,
                crate::authority::CommandId::from(format!("summary-{index}")),
                format!("Change {index}"),
                "x".repeat(900),
                Vec::new(),
                Vec::new(),
                Vec::new(),
                None,
            )
            .unwrap();
        ids.push(change.id);
    }
    let summary = context_change_summaries(&ids, &authority.changes_for_project(&project));
    assert_eq!(summary.changes.len(), CONTEXT_CHANGE_LIMIT);
    assert_eq!(summary.omitted_count, 1);
    assert_eq!(
        summary.changes[0].description.chars().count(),
        CONTEXT_CHANGE_DESCRIPTION_CHARS
    );
    assert!(summary.changes[0].truncated);
    assert!(
        !serde_json::to_string(&summary.changes)
            .unwrap()
            .contains("contextChangeIds")
    );
}

#[test]
fn feature_prompts_match_the_available_feature_set_once_in_declared_order() {
    let configuration = shipped_internal_prompts();
    let guidance = |features: &[&str]| configuration.feature_guidance(features).collect::<Vec<_>>();

    assert!(guidance(&[]).is_empty());
    let plan_only = guidance(&["Plan"]);
    assert_eq!(plan_only.len(), 1);
    assert!(plan_only[0].contains("fewest plans"));
    assert!(!plan_only[0].contains("whole group together"));
    let initiative_only = guidance(&["Initiative"]);
    assert_eq!(initiative_only.len(), 1);
    assert!(initiative_only[0].contains("whole group together"));
    let combined = guidance(&["Plan", "Initiative"]);
    assert_eq!(combined.len(), 3);
    assert!(combined[0].contains("fewest plans"));
    assert!(combined[1].contains("whole group together"));
    assert!(combined[2].contains("Name the concrete scenarios"));
    assert_eq!(
        guidance(&["Plan", "Initiative", "Preview", "Subagents"]).len(),
        3
    );
}

#[test]
fn shipped_project_work_prompt_leaves_plan_routing_to_feature_guidance() {
    let configuration = shipped_internal_prompts();
    assert!(
        !configuration
            .project_work_prompt
            .contains("sdable_create_definition_plan")
    );
    assert!(
        !configuration
            .project_work_prompt
            .contains("sdable_edit_definition_plan")
    );
    assert!(
        configuration
            .project_work_prompt
            .contains("sdable_create_change")
    );
}

#[test]
fn shipped_internal_configuration_requires_every_prompt_family() {
    let configuration = shipped_internal_prompts();
    assert!(configuration.validate().is_ok());
    assert!(!configuration.project_work_prompt.is_empty());
    assert!(!configuration.peer_session_coordination_prompt.is_empty());
}

#[test]
fn output_locale_is_explicit_and_serializes_as_the_ui_locale() {
    assert_eq!(OutputLocale::ZhCn.key(), "zh-CN");
    assert_eq!(
        serde_json::to_string(&OutputLocale::EnUs).unwrap(),
        "\"en-US\""
    );
    assert_eq!(
        serde_json::to_string(&OutputLocale::ZhCn).unwrap(),
        "\"zh-CN\""
    );
}

#[test]
fn session_scope_is_structured_as_immutable_space_and_subject() {
    assert_eq!(
        serde_json::to_value(SessionSpace::Settings).unwrap(),
        serde_json::json!("settings")
    );
    assert_eq!(
        serde_json::to_value(SessionSubject::Change {
            change_id: ChangeId::from("change:test".to_string()),
        })
        .unwrap(),
        serde_json::json!({ "kind": "change", "changeId": "change:test" })
    );
}

#[test]
fn peer_context_is_bounded_and_never_copies_transcript_content() {
    use crate::{
        authority::{ChangeId, Stage},
        session::{SessionAnchorKind, SessionMessageSource, TurnId},
    };

    let project_id = ProjectId::from("project:peer-context".to_string());
    let change_id = ChangeId::from("change:peer-context".to_string());
    let mut store = SessionStore::default();
    let current = store
        .open_change_session(
            &project_id,
            change_id.clone(),
            Vec::new(),
            Stage::Running,
            None,
            "codex".to_string(),
            "open-current".to_string(),
        )
        .expect("current Session");
    let unrelated = store
        .open_change_session(
            &project_id,
            ChangeId::from("change:unrelated".to_string()),
            Vec::new(),
            Stage::Running,
            None,
            "codex".to_string(),
            "open-unrelated".to_string(),
        )
        .expect("unrelated Session");
    let unrelated_peers = peer_session_context(&unrelated, &store);
    assert!(unrelated_peers.sessions.is_empty());
    assert_eq!(unrelated_peers.omitted_count, 0);

    for index in 0..10 {
        let peer = store
            .open_change_session(
                &project_id,
                change_id.clone(),
                Vec::new(),
                Stage::Running,
                None,
                "codex".to_string(),
                format!("open-peer-{index}"),
            )
            .expect("peer Session");
        let turn_id = TurnId::from(format!("peer-turn-{index}"));
        store
            .begin_turn(
                turn_id.clone(),
                &peer.id,
                "model".into(),
                None,
                None,
                None,
                format!("peer-input-{index}"),
                format!("peer-assistant-{index}"),
                index,
            )
            .expect("peer turn");
        store.admit_human_anchor(&peer.id, &turn_id, &format!("peer-event-{index}"),
            SessionAnchorKind::UserMessage, SessionMessageSource::Composer,
            &format!("Peer task {index} with a deliberately long visible title prefix; private transcript tail must not leak"))
            .expect("peer anchor");
    }

    let peers = peer_session_context(&current, &store);
    let serialized = serde_json::to_string(&peers.sessions).expect("peer JSON");
    assert_eq!(peers.sessions.len(), PEER_SESSION_CONTEXT_LIMIT);
    assert_eq!(peers.omitted_count, 2);
    assert!(
        peers
            .sessions
            .iter()
            .all(|peer| peer.session_id != unrelated.id)
    );
    assert!(!serialized.contains("private transcript tail must not leak"));
    assert!(peers.sessions.iter().all(|peer| peer.event_count == 1));
}

fn shipped_internal_prompts() -> InternalPromptConfiguration {
    InternalPromptConfiguration::load(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../apps/desktop/resources/prompts/manifest.json")
            .as_path(),
    )
    .expect("shipped internal prompts must be valid")
}

#[test]
fn shipped_draft_prompt_keeps_the_change_as_the_definition_subject() {
    let configuration = shipped_internal_prompts();
    let prompt = configuration.stage_prompt(Some(Stage::Draft));

    assert!(prompt.contains("The Change itself is the only required planning input"));
    assert!(prompt.contains("product or engineering commitment"));
    assert!(prompt.contains("rather than Sdable's internal envelope or schema"));
}

#[test]
fn shipped_draft_prompt_resets_meta_focus_for_each_user_turn() {
    let configuration = shipped_internal_prompts();
    let prompt = configuration.stage_prompt(Some(Stage::Draft));

    assert!(prompt.contains("Re-evaluate intent from the current user message on every turn"));
    assert!(prompt.contains("ask the minimum concrete question"));
    assert!(prompt.contains("materially ambiguous"));
}

#[test]
fn shipped_draft_prompt_makes_controlled_materialization_optional() {
    let configuration = shipped_internal_prompts();
    let prompt = configuration.stage_prompt(Some(Stage::Draft));

    assert!(prompt.contains("Requirements and a materialized Definition are optional"));
    assert!(prompt.contains("may approve it directly without calling a Definition tool"));
    assert!(prompt.contains("locale-specific headings"));
    assert!(prompt.contains("Wait for explicit Human confirmation"));
    assert!(prompt.contains("Include only real Requirements"));
    assert!(prompt.contains("needs no negative declaration"));
}

#[test]
fn shipped_running_prompt_treats_change_owned_openspec_files_as_commit_candidates() {
    let configuration = shipped_internal_prompts();
    let prompt = configuration.stage_prompt(Some(Stage::Running));

    assert!(prompt.contains("Implement the current confirmed goal"));
    assert!(prompt.contains("Change-owned OpenSpec artifacts"));
    assert!(prompt.contains("Format only files owned or changed by this task"));
    assert!(prompt.contains("preserve unrelated work"));
}

#[test]
fn shipped_running_prompt_ends_the_turn_after_ready_submission() {
    let configuration = shipped_internal_prompts();
    let prompt = configuration.stage_prompt(Some(Stage::Running));

    assert!(prompt.contains("end the Turn without polling or changing material"));
    assert!(prompt.contains("The Host owns review and any next worker round"));
    assert!(!prompt.contains("poll the returned receipt"));
    assert!(!prompt.contains("automatically create another Turn"));
}
