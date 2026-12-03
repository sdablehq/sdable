#![cfg(test)]
use super::*;
use sdable_core::{
    authority::{CommandId, CreateChangeInput, Stage},
    authority_storage::AuthorityRepository,
    session::{AgentTurnStatus, SessionAnchorKind, SessionSpace, SessionStore},
};

#[test]
fn preview_reads_no_session_facts_and_serializes_only_preview_fields() {
    let result = read_related(
        ProjectRelatedDomain::Preview,
        vec![],
        |_| panic!("Preview must not acquire Session or Authority"),
        || Ok(((vec![], vec![]), 13)),
    )
    .unwrap();
    assert_eq!(
        serde_json::to_value(result).unwrap(),
        serde_json::json!({"revision":13,"attemptServices":[],"previewCaptures":[]})
    );
}

#[test]
fn session_scope_accepts_limit_and_rejects_overflow_before_reading() {
    let ids: Vec<_> = (0..100).map(|n| format!("change:{n}")).collect();
    let result = read_related(
        ProjectRelatedDomain::Session,
        ids.clone(),
        |selected| {
            assert_eq!(selected.len(), 100);
            assert_eq!(selected[99].as_str(), "change:99");
            Ok((vec![], 1))
        },
        || panic!("Session must not read Preview"),
    )
    .unwrap();
    assert_eq!(
        serde_json::to_value(result).unwrap(),
        serde_json::json!({"revision":1,"sessions":[]})
    );
    let error = read_related(
        ProjectRelatedDomain::Session,
        ids.into_iter().chain(["overflow".into()]).collect(),
        |_| panic!("Oversized scope must not acquire Session or Authority"),
        || panic!("Oversized scope must not read Preview"),
    )
    .err()
    .unwrap();
    assert!(error.as_message().unwrap().contains("batch exceeds limit"));
}

#[test]
fn domain_is_closed_and_failed_reads_preserve_error() {
    assert!(serde_json::from_str::<ProjectRelatedDomain>("\"change\"").is_err());
    assert!(serde_json::from_str::<ProjectRelatedDomain>("\"behavior\"").is_err());
    for domain in [ProjectRelatedDomain::Session, ProjectRelatedDomain::Preview] {
        let error = read_related(
            domain,
            vec![],
            |_| {
                Err(ErrorInput::source(
                    crate::response::NotAdmitted::APPLICATION_CLOSING,
                ))
            },
            || {
                Err(ErrorInput::source(
                    crate::response::NotAdmitted::APPLICATION_CLOSING,
                ))
            },
        )
        .err()
        .unwrap();
        assert!(
            error
                .find_source::<crate::response::NotAdmitted>()
                .is_some()
        );
        assert!(matches!(
            crate::response::CommandError::capture(
                sdable_core::error::ErrorScope::named("get_project_projection"),
                error,
            ),
            crate::response::CommandError::NotAdmitted(_)
        ));
    }
}

fn establish(sessions: &mut SessionStore, id: &sdable_core::session::SessionId, key: &str) {
    let turn = crate::commands::definition_recovery::test_support::human_turn(
        sessions,
        id,
        key,
        SessionAnchorKind::UserMessage,
    );
    sessions
        .finish_turn(&turn.id, AgentTurnStatus::Completed, None, None, 20)
        .unwrap();
}

#[test]
fn session_navigation_reads_only_change_identity_and_fifty_globals() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("project.sqlite3");
    let project = ProjectId::from("related:test".to_owned());
    let mut authority = AuthorityRepository::create_project(&path, &project).unwrap();
    let mut sessions = SessionStore::default();
    let mut changes = vec![];
    let mut selected_session = None;
    let mut unrelated_session = None;
    for n in 0..2 {
        let change = authority
            .create_change(
                &project,
                CommandId::from(format!("create:{n}")),
                CreateChangeInput {
                    title: format!("Draft {n}"),
                    ..Default::default()
                },
            )
            .unwrap();
        let session = sessions
            .open_change_session(
                &project,
                change.id.clone(),
                vec![],
                Stage::Draft,
                None,
                "codex".into(),
                format!("session:{n}"),
            )
            .unwrap();
        establish(&mut sessions, &session.id, &format!("turn:{n}"));
        if n == 0 {
            selected_session = Some(session.id);
        } else {
            unrelated_session = Some(session.id);
        }
        changes.push(change.id);
    }
    for n in 0..55 {
        let session = sessions
            .open_global_session(
                &project,
                SessionSpace::Changes,
                "codex".into(),
                format!("global:{n}"),
            )
            .unwrap();
        establish(&mut sessions, &session.id, &format!("global-turn:{n}"));
    }
    let db = rusqlite::Connection::open(&path).unwrap();
    db.execute("UPDATE changes SET frozen_definition_json='{}'", [])
        .unwrap();
    db.execute(
        "ALTER TABLE changes RENAME COLUMN stage TO unavailable_stage",
        [],
    )
    .unwrap();
    db.execute("ALTER TABLE changes DROP COLUMN title", [])
        .unwrap();
    let rows = read_sessions(&project, &sessions, &authority, &changes[..1]).unwrap();
    assert_eq!(rows.len(), 51);
    assert!(
        rows.iter()
            .any(|s| Some(s.session_id()) == selected_session.as_ref())
    );
    assert!(
        rows.iter()
            .all(|s| Some(s.session_id()) != unrelated_session.as_ref())
    );
    let missing = read_sessions(
        &project,
        &sessions,
        &authority,
        &[ChangeId::from("missing".to_owned())],
    )
    .unwrap();
    assert_eq!(missing.len(), 50);
    db.execute("ALTER TABLE changes RENAME TO unavailable_changes", [])
        .unwrap();
    assert!(read_sessions(&project, &sessions, &authority, &changes[..1]).is_err());
}

#[test]
fn family_read_isolates_broken_sibling_and_preserves_its_own_storage_error() {
    let dir = tempfile::tempdir().unwrap();
    let project = ProjectId::from("related:families".to_owned());
    let authority_path = dir.path().join("authority.sqlite3");
    let session_path = dir.path().join("sessions.sqlite3");
    let mut authority = AuthorityRepository::create_project(&authority_path, &project).unwrap();
    let mut initial = SessionStore::default();
    let mut roots = vec![];
    for key in ["a", "b"] {
        let change = authority
            .create_change(
                &project,
                CommandId::from(format!("create:{key}")),
                CreateChangeInput {
                    title: key.into(),
                    ..Default::default()
                },
            )
            .unwrap();
        let root = initial
            .open_change_session(
                &project,
                change.id,
                vec![],
                Stage::Draft,
                None,
                "codex".into(),
                key.into(),
            )
            .unwrap();
        establish(&mut initial, &root.id, &format!("turn:{key}"));
        roots.push(root.id);
    }
    let parent_turn = crate::commands::definition_recovery::test_support::human_turn(
        &mut initial,
        &roots[0],
        "delegate-a",
        SessionAnchorKind::UserMessage,
    );
    let child = initial
        .admit_delegated_session(
            &roots[0],
            &parent_turn.id,
            "child-a",
            "family isolation",
            "codex",
            "fixture",
            None,
            None,
        )
        .unwrap()
        .session;
    initial
        .finish_turn(&parent_turn.id, AgentTurnStatus::Completed, None, None, 25)
        .unwrap();
    SessionStore::create_project_database(&session_path, &project, &initial).unwrap();
    let controller = crate::agent_runtime::SessionController::new();
    controller.register(&project, session_path.clone()).unwrap();
    let db = rusqlite::Connection::open(&session_path).unwrap();
    db.execute(
        "UPDATE sessions SET status='\"broken-sibling-status\"' WHERE id=?1",
        [roots[1].as_str()],
    )
    .unwrap();
    let authority_db = rusqlite::Connection::open(&authority_path).unwrap();
    authority_db
        .execute("ALTER TABLE changes DROP COLUMN title", [])
        .unwrap();
    let a = controller.lock_family(&roots[0]).unwrap();
    assert!(a.session(&roots[1]).is_none());
    let family = family_for_project(&project, &a, &roots[0]).unwrap();
    let rows = read_family_sessions(&project, &a, &authority, family).unwrap();
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().any(|row| row.session_id() == &roots[0]));
    assert!(rows.iter().any(|row| row.session_id() == &child.id));
    let from_child = read_family_sessions(
        &project,
        &a,
        &authority,
        family_for_project(&project, &a, &child.id).unwrap(),
    )
    .unwrap();
    assert_eq!(from_child.len(), 2);
    assert!(family_for_project(&ProjectId::from("other".to_owned()), &a, &roots[0]).is_err());
    assert!(family_for_project(&project, &a, &roots[1]).is_err());
    drop(a);
    assert!(controller.lock_family(&roots[1]).is_err());
    db.execute(
        "UPDATE sessions SET status='\"broken-target-status\"' WHERE id=?1",
        [roots[0].as_str()],
    )
    .unwrap();
    let error = read_related(
        ProjectRelatedDomain::Session,
        vec![],
        |_| {
            let sessions = controller.lock_family(&roots[0])?;
            let family = family_for_project(&project, &sessions, &roots[0])?;
            read_family_sessions(&project, &sessions, &authority, family).map(|rows| (rows, 0))
        },
        || panic!("Family failure must not fall back to Preview"),
    )
    .err()
    .unwrap();
    assert!(
        error
            .find_source::<sdable_core::session::SessionError>()
            .is_some()
    );
    let original = error.find_source::<serde_json::Error>().unwrap().to_string();
    assert!(original.contains("broken-target-status"));
    let transported = crate::response::CommandError::capture(
        sdable_core::error::ErrorScope::named("get_project_projection"),
        error,
    );
    assert!(
        transported
            .failure()
            .diagnostic_data()["sources"]
            .as_array()
            .unwrap()
            .iter()
            .any(|source| source["message"].as_str() == Some(original.as_str()))
    );
}

#[test]
fn reviewer_family_reads_the_ready_request_and_requester_outside_its_family() {
    use sdable_core::session::{AgentTrigger, SessionReadScope};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("project.sqlite3");
    let project = ProjectId::from("review-family".to_owned());
    let mut authority = AuthorityRepository::create_project(&path, &project).unwrap();
    let change = authority
        .create_change(
            &project,
            CommandId::from("create".to_owned()),
            CreateChangeInput {
                title: "Review family".into(),
                ..Default::default()
            },
        )
        .unwrap();
    let mut canonical = SessionStore::default();
    let worker = canonical
        .open_change_session(
            &project,
            change.id.clone(),
            vec![],
            Stage::Draft,
            None,
            "codex".into(),
            "worker".into(),
        )
        .unwrap();
    establish(&mut canonical, &worker.id, "worker-turn");
    let reviewer = canonical
        .open_change_session(
            &project,
            change.id.clone(),
            vec![],
            Stage::Running,
            Some("attempt".to_owned().into()),
            "codex".into(),
            "reviewer".into(),
        )
        .unwrap();
    canonical
        .bind_intent(&reviewer.id, AgentTrigger::EvidenceReview)
        .unwrap();
    canonical
        .persist_project_delta(&path, &project, &SessionStore::default())
        .unwrap();
    let db = rusqlite::Connection::open(&path).unwrap();
    db.execute(
        "INSERT INTO work_round_submissions(id,change_id,action_id,session_id,record_json)
         VALUES ('request',?1,'execution',?2,?3)",
        rusqlite::params![
            change.id.as_str(),
            worker.id.as_str(),
            serde_json::json!({"requesterSessionId": worker.id, "createdAtMs": 1}).to_string(),
        ],
    )
    .unwrap();
    db.execute(
        "INSERT INTO work_reviews(id,change_id,action_id,session_id,record_json)
         VALUES (?1,?2,'execution',?1,?3)",
        rusqlite::params![
            reviewer.id.as_str(),
            change.id.as_str(),
            serde_json::json!({
                "readyRequestId": "request",
                "input": {"attemptId": "attempt", "materialBasis": "basis"},
                "failure": null, "verdicts": null, "policyDigest": "policy",
            })
            .to_string(),
        ],
    )
    .unwrap();
    let family = authority
        .read_session_scope(&project, &SessionReadScope::Family(reviewer.id.clone()))
        .unwrap();
    assert!(family.session(&worker.id).is_none());
    let rows = read_family_sessions(
        &project,
        &family,
        &authority,
        family_for_project(&project, &family, &reviewer.id).unwrap(),
    )
    .unwrap();
    let [row] = rows.as_slice() else {
        panic!("expected only the selected reviewer");
    };
    assert_eq!(row.session_id(), &reviewer.id);
    let review = &serde_json::to_value(row).unwrap()["evidenceReview"];
    assert_eq!(review["readyRequestId"], "request");
    assert_eq!(review["requesterSessionId"], worker.id.as_str());
}
