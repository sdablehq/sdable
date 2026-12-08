#![cfg(test)]
use super::*;
use crate::session::{SessionSpace, SessionStore, TurnId};

#[test]
fn initiative_anchors_are_read_only_from_the_submitting_session() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("project.sqlite");
    let project = ProjectId::from("project:initiative-anchor".to_owned());
    let mut sessions = SessionStore::default();
    let a = sessions
        .open_global_session(&project, SessionSpace::Changes, "codex".into(), "a".into())
        .unwrap();
    let b = sessions
        .open_global_session(&project, SessionSpace::Changes, "codex".into(), "b".into())
        .unwrap();
    let turn = TurnId::from("turn".to_owned());
    sessions
        .begin_turn(
            turn.clone(),
            &a.id,
            "model".into(),
            None,
            None,
            None,
            "input".into(),
            "assistant".into(),
            1,
        )
        .unwrap();
    SessionStore::create_project_database(&path, &project, &sessions).unwrap();
    let repository =
        crate::initiative_plan::InitiativePlanRepository::open(&path, &project).unwrap();
    let draft = repository
        .create_draft(crate::initiative_plan::InitiativePlanCreate {
            request_id: "initiative-draft",
            title: "专项方案目标",
            description: "专项说明",
            target: &crate::initiative_plan::InitiativePlanTarget::Create,
            destination_ref: "refs/heads/main",
            base_commit: "commit:base",
            members: &[],
            source_session: Some(a.id.as_str()),
        })
        .unwrap();
    let version_id = draft.current.as_ref().unwrap().version_id.clone();
    repository
        .record_view_source(
            "invocation",
            &draft.initiative_id,
            &version_id,
            turn.as_str(),
        )
        .unwrap();
    rusqlite::Connection::open(&path)
        .unwrap()
        .execute(
            "UPDATE initiative_plan_view_sources SET anchor_json=?1 WHERE request_id='invocation'",
            [r#"{"providerSessionId":null,"providerTurnId":null,"assistantEventId":"assistant","afterPartId":"tool"}"#],
        )
        .unwrap();
    let authority = AuthorityRepository::open_project(&path, &project).unwrap();
    let entry = authority
        .project_plan_reader_entry(&project, a.id.as_str())
        .unwrap();
    assert_eq!(entry.initiative_anchors.len(), 1);
    assert_eq!(
        entry.initiative_anchors[0].initiative_id,
        draft.initiative_id
    );
    assert_eq!(entry.initiative_anchors[0].version_id, version_id);
    assert_eq!(entry.initiative_anchors[0].title, "专项方案目标");
    assert_eq!(
        entry.initiative_anchors[0].source_anchor.after_part_id,
        "tool"
    );
    let other = authority
        .project_plan_reader_entry(&project, b.id.as_str())
        .unwrap();
    assert!(other.initiative_anchors.is_empty());
}
