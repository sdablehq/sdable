#![cfg(test)]
use super::*;
use crate::authority::CreateChangeInput;
use crate::session::{DefinitionReviewBundle, SessionSpace, SessionStore, TurnId};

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
        .record_view_source("invocation", &draft.initiative_id, &version_id, turn.as_str())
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
    assert_eq!(entry.initiative_anchors[0].initiative_id, draft.initiative_id);
    assert_eq!(entry.initiative_anchors[0].version_id, version_id);
    assert_eq!(entry.initiative_anchors[0].title, "专项方案目标");
    assert_eq!(entry.initiative_anchors[0].source_anchor.after_part_id, "tool");
    let other = authority
        .project_plan_reader_entry(&project, b.id.as_str())
        .unwrap();
    assert!(other.initiative_anchors.is_empty());
}

#[test]
fn closed_session_entry_reads_current_source_and_only_its_own_creation_receipt() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("project.sqlite");
    let project = ProjectId::from("project".to_owned());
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
    let repo = DefinitionPlanRepository::open(&path, &project).unwrap();
    let mut authority = AuthorityRepository::open_project(&path, &project).unwrap();
    let review: DefinitionReviewBundle = serde_json::from_value(serde_json::json!({
        "version":1, "locale":"en-US", "title":"Exact title", "description":"The body",
        "documents":{"proposal":"proposal","design":"design","tasks":"tasks","specs":[]}
    }))
    .unwrap();
    let submit = |id, target, session, turn| {
        repo.publish_project_submission(
            ProjectPlanSubmission {
                request_id: id,
                target,
                review: &review,
                source_ref: "HEAD",
                material_commit: "commit",
                source_session: Some(session),
                source_turn: turn,
            },
            || Ok(()),
            |_, _| {},
        )
        .unwrap()
    };
    let read = |authority: &AuthorityRepository, session: &str| {
        authority
            .project_plan_reader_entry(&project, session)
            .unwrap()
    };
    assert!(!read(&authority, a.id.as_str()).available);
    let plan = submit("create", None, a.id.as_str(), Some(&turn));
    let entry = read(&authority, a.id.as_str());
    assert!(entry.available);
    assert!(entry.anchors.is_empty());
    assert_eq!(
        entry.latest_versions.get(&plan.plan_id),
        Some(&plan.sequence)
    );
    repo.with_write(|db| db.execute("UPDATE definition_plan_version_sources SET anchor_json=?1 WHERE request_id='create'",
        [r#"{"providerSessionId":null,"providerTurnId":null,"assistantEventId":"assistant","afterPartId":"tool"}"#])
        .map(|_| ()).map_err(fail)).unwrap();
    let entry = read(&authority, a.id.as_str());
    assert_eq!(entry.anchors.len(), 1);
    assert_eq!(entry.anchors[0].proposal_event_id, plan.version_id);
    assert_eq!(entry.anchors[0].title.as_deref(), Some("Exact title"));
    assert_eq!(entry.anchors[0].source_anchor.after_part_id, "tool");
    assert!(!entry.complete);
    assert!(!read(&authority, b.id.as_str()).available);
    let admitted = repo
        .admit_project_plan_confirmation(
            &plan.plan_id,
            &plan.version_id,
            &plan.fingerprint,
            "confirm",
        )
        .unwrap()
        .unwrap();
    let create = |authority: &mut AuthorityRepository, command, title: &str| {
        authority
            .create_change(
                &project,
                command,
                CreateChangeInput {
                    title: title.into(),
                    ..Default::default()
                },
            )
            .unwrap()
    };
    let unrelated = create(&mut authority, "unrelated".to_owned().into(), "Unrelated");
    assert!(!read(&authority, a.id.as_str()).complete);
    let created = create(&mut authority, admitted.creation_command(), "Exact title");
    assert_ne!(created.id, unrelated.id);
    assert!(read(&authority, a.id.as_str()).complete);
    let extra = submit("independent", None, a.id.as_str(), None);
    assert!(!read(&authority, a.id.as_str()).complete);
    repo.abandon_project_plan(&extra.plan_id, |_| {}).unwrap();
    assert!(read(&authority, a.id.as_str()).complete);
    repo.bind_project_plan_confirmation_target("confirm", &unrelated.id)
        .unwrap();
    assert!(!read(&authority, a.id.as_str()).complete);
    let edit = submit("edit", Some(&plan.plan_id), b.id.as_str(), None);
    let latest = read(&authority, a.id.as_str());
    assert!(latest.available && latest.anchors.is_empty() && !latest.complete);
    assert_eq!(
        latest.latest_versions,
        BTreeMap::from([(edit.plan_id, edit.sequence)])
    );
    assert!(read(&authority, b.id.as_str()).available);
}
