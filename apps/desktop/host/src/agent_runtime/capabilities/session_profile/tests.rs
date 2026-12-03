#![cfg(test)]
use super::*;
use sdable_core::{
    authority::Stage,
    session::{SessionStore, TurnId},
};

#[test]
fn persisted_session_identity_selects_context_tools_and_permission_ceiling() {
    let mut sessions = SessionStore::default();
    let project = sdable_core::ProjectId::from("capability-profile".to_owned());
    let parent = sessions
        .open_change_session(
            &project,
            "change".to_owned().into(),
            vec![],
            Stage::Running,
            Some("attempt".to_owned().into()),
            "codex".into(),
            "parent".into(),
        )
        .unwrap();
    let turn = TurnId::from("parent-turn".to_owned());
    sessions
        .begin_turn(
            turn.clone(),
            &parent.id,
            "model".into(),
            None,
            None,
            None,
            "input".into(),
            "event".into(),
            1,
        )
        .unwrap();
    let child = sessions
        .admit_delegated_session(
            &parent.id,
            &turn,
            "delegate",
            "Inspect one responsibility",
            "codex",
            "model",
            None,
            None,
        )
        .unwrap()
        .session;
    let reviewer = sessions
        .open_change_session(
            &project,
            "change".to_owned().into(),
            vec![],
            Stage::Running,
            Some("attempt".to_owned().into()),
            "codex".into(),
            "review".into(),
        )
        .unwrap();
    let reviewer = sessions
        .bind_intent(&reviewer.id, AgentTrigger::EvidenceReview)
        .unwrap();

    let root = for_session(&parent);
    assert_eq!(root.identity, RoleIdentity::Root);
    assert_eq!(root.context, ContextSource::Session);
    assert!(root.allows(StandardTools) && root.allows(ManageSubagents));
    assert!(root.allows(SubmitReady) && root.allows(QueryReady));
    assert_eq!(root.approval.residual, ResidualApproval::Human);
    assert!(root.require(SubmitEvidenceReview).is_err());
    assert_eq!(
        sdable_core::session::session_role_revision(&root.stamp_prompt("prompt")),
        Some(root.revision)
    );

    let delegated = for_session(&child);
    assert_eq!(delegated.identity, RoleIdentity::Delegated);
    assert_eq!(delegated.context, ContextSource::Session);
    assert!(delegated.allows(StandardTools) && delegated.allows(MessageParent));
    assert!(delegated.allows(QueryReady) && !delegated.allows(SubmitReady));
    assert_eq!(delegated.approval.residual, ResidualApproval::Human);
    assert!(delegated.require(SubmitReady).is_err());
    assert!(delegated.require(ManageSubagents).is_err());
    assert!(delegated.require(SubmitEvidenceReview).is_err());
    assert!(delegated.instructions.contains("parent"));

    let review = for_session(&reviewer);
    assert_eq!(review.identity, RoleIdentity::Reviewer);
    assert_eq!(review.context, ContextSource::EvidenceReview);
    assert_eq!(review.grants, [SubmitEvidenceReview]);
    assert_eq!(review.approval.residual, ResidualApproval::Deny);
    assert!(!review.allows(QueryReady) && !review.allows(SubmitReady));
    assert!(review.require(StandardTools).is_err());
    assert!(
        review
            .instructions
            .contains("sdable_submit_evidence_review")
    );
    assert!(
        sessions
            .children_of(&parent.id)
            .iter()
            .all(|s| s.id != reviewer.id)
    );
}

#[test]
fn turn_surface_is_the_sole_published_tool_authority() {
    use serde_json::json;
    use std::path::Path;

    let mut sessions = SessionStore::default();
    let project = sdable_core::ProjectId::from("turn-surface".to_owned());
    let reviewer = sessions
        .open_change_session(
            &project,
            "change".to_owned().into(),
            vec![],
            Stage::Running,
            Some("attempt".to_owned().into()),
            "claude".into(),
            "review".into(),
        )
        .unwrap();
    let reviewer = sessions
        .bind_intent(&reviewer.id, AgentTrigger::EvidenceReview)
        .unwrap();
    let role = for_session(&reviewer);
    let turn = TurnId::from("turn-1".to_owned());
    let execution = execution_boundary(Path::new("/workspace"), &[]);
    let surface = TurnSurface::assemble(
        &role,
        &turn,
        [
            "sdable_submit_evidence_review".to_owned(),
            "sdable_list_capabilities".to_owned(),
        ],
        execution.clone(),
        agents::AgentPermissionMode::RequestApproval,
    );
    assert_eq!(surface.role_identity, RoleIdentity::Reviewer);
    assert_eq!(surface.role_contract_revision, role.revision);
    assert_eq!(
        surface.published_tool_identity("sdable_submit_evidence_review"),
        Some("sdable_submit_evidence_review")
    );
    assert_eq!(
        surface.published_tool_identity("sdable_submit_evidence"),
        None
    );
    assert_eq!(
        surface.published_tool_identity("Bash"),
        None,
        "a built-in name is never a published MCP identity"
    );
    let request: agents::AgentPermissionRequest = serde_json::from_value(json!({
        "toolCall": {
            "toolCallId": "call-1",
            "name": "sdable_submit_evidence_review"
        },
        "options": [{"optionId":"allow-once","name":"Yes","kind":"allow_once"}],
        "_meta": {"claudeCode":{"toolName":"sdable_submit_evidence_review"}}
    }))
    .unwrap();
    assert_eq!(
        surface.published_tool_for_request(&request),
        Some("sdable_submit_evidence_review")
    );
    let residual: agents::AgentPermissionRequest = serde_json::from_value(json!({
        "toolCall": {"toolCallId": "call-2", "name": "sdable_request_ready"},
        "options": [{"optionId":"allow-once","name":"Yes","kind":"allow_once"}]
    }))
    .unwrap();
    assert_eq!(surface.published_tool_for_request(&residual), None);
    let nested_meta: agents::AgentPermissionRequest = serde_json::from_value(json!({
        "toolCall": {
            "toolCallId": "call-3",
            "_meta": {"claudeCode":{"toolName":"sdable_submit_evidence_review"}}
        },
        "options": [{"optionId":"allow-once","name":"Yes","kind":"allow_once"}]
    }))
    .unwrap();
    assert_eq!(surface.published_tool_for_request(&nested_meta), None);

    let same = TurnSurface::assemble(
        &role,
        &TurnId::from("turn-2".to_owned()),
        [
            "sdable_list_capabilities".to_owned(),
            "sdable_submit_evidence_review".to_owned(),
        ],
        execution,
        agents::AgentPermissionMode::RequestApproval,
    );
    assert_eq!(
        same.digest, surface.digest,
        "tool order and turn identity are not projection identity"
    );
    let tool_changed = TurnSurface::assemble(
        &role,
        &turn,
        ["sdable_submit_evidence_review".to_owned()],
        execution_boundary(Path::new("/workspace"), &[]),
        agents::AgentPermissionMode::RequestApproval,
    );
    assert_eq!(
        tool_changed.digest, surface.digest,
        "the MCP tool catalog is delivered by the bridge, not the provider session projection"
    );
    let basis_changed = TurnSurface::assemble(
        &role,
        &turn,
        ["sdable_submit_evidence_review".to_owned()],
        execution_boundary(Path::new("/other-workspace"), &[]),
        agents::AgentPermissionMode::RequestApproval,
    );
    assert_ne!(
        basis_changed.digest, surface.digest,
        "the execution boundary is part of the provider session projection"
    );
    let mode_changed = TurnSurface::assemble(
        &role,
        &turn,
        ["sdable_submit_evidence_review".to_owned()],
        execution_boundary(Path::new("/workspace"), &[]),
        agents::AgentPermissionMode::FullAccess,
    );
    assert_ne!(mode_changed.digest, surface.digest);
    assert_eq!(surface.projection_digest(false), surface.digest);
    assert_eq!(
        same.projection_digest(true),
        surface.projection_digest(true),
        "a native tool-policy projection is stable across turn identity and tool order"
    );
    assert_ne!(
        tool_changed.projection_digest(true),
        surface.projection_digest(true),
        "a native allowlist must re-project when the published tool catalog changes"
    );
}
