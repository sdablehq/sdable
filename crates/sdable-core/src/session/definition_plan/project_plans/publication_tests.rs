#![cfg(test)]
use super::*;
use crate::session::{SessionId, SessionSpace, SessionStore};

struct Fixture {
    _directory: tempfile::TempDir,
    repo: DefinitionPlanRepository,
    session: SessionId,
    review: DefinitionReviewBundle,
}

impl Fixture {
    fn open() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let database = directory.path().join("project.sqlite3");
        let project = ProjectId::from("project:publication".to_owned());
        let mut store = SessionStore::default();
        let session = store
            .open_global_session(&project, SessionSpace::Changes, "codex".into(), "a".into())
            .unwrap();
        SessionStore::create_project_database(&database, &project, &store).unwrap();
        Self {
            _directory: directory,
            repo: DefinitionPlanRepository::open(&database, &project).unwrap(),
            session: session.id,
            review: serde_json::from_value(serde_json::json!({
                "version":1,"locale":"en-US","title":"Plan","description":"Review",
                "documents":{"proposal":"Proposal","design":"Design","tasks":"Tasks","specs":[]}
            }))
            .unwrap(),
        }
    }

    fn submission<'a>(
        &'a self,
        request: &'a str,
        target: Option<&'a str>,
    ) -> ProjectPlanSubmission<'a> {
        ProjectPlanSubmission {
            request_id: request,
            target,
            review: &self.review,
            material_commit: "material",
            source_ref: "HEAD",
            source_session: Some(self.session.as_str()),
            source_turn: None,
        }
    }
}

#[test]
fn bound_publication_finishes_before_abandon_and_receipt_replay_stays_silent() {
    use std::sync::mpsc;
    let deadline = std::time::Duration::from_secs(5);
    let fixture = Fixture::open();
    let repo = &fixture.repo;
    let session = fixture.session.as_str();
    let (events, received) = mpsc::channel();
    let (plan_tx, plan_rx) = mpsc::channel::<String>();
    let (started, competing) = mpsc::channel();
    std::thread::scope(|scope| {
        let changes = events.clone();
        scope.spawn(move || {
            let plan = plan_rx.recv_timeout(deadline).unwrap();
            started.send(()).unwrap();
            repo.abandon_project_plan(&plan, |linked| {
                assert_eq!(linked, session);
                assert!(!repo.has_linked_project_plan(session).unwrap());
                changes.send("changed").unwrap();
            })
            .unwrap();
        });
        let first = repo
            .publish_project_submission(
                fixture.submission("one", None),
                || Ok(()),
                |version, linked| {
                    assert_eq!(linked, session);
                    let plan = version.plan_id.as_str();
                    assert!(repo.has_linked_project_plan(session).unwrap());
                    plan_tx.send(plan.to_owned()).unwrap();
                    competing.recv_timeout(deadline).unwrap();
                    let competing_write = repo
                        .abandon_project_plan(plan, |_| panic!("abandon overtook binding"))
                        .unwrap_err();
                    assert!(matches!(
                        crate::error::ErrorInput::source(competing_write)
                            .find_source::<crate::project_storage::WriteAdmissionError>(),
                        Some(crate::project_storage::WriteAdmissionError::Reentrant)
                    ));
                    assert!(repo.has_linked_project_plan(session).unwrap());
                    events.send("bound").unwrap();
                },
            )
            .unwrap();
        assert_eq!(received.recv_timeout(deadline).unwrap(), "bound");
        assert_eq!(received.recv_timeout(deadline).unwrap(), "changed");
        let replay = repo
            .publish_project_submission(
                fixture.submission("one", None),
                || panic!("a receipt replay must not validate a new commit"),
                |_, _| panic!("a receipt replay must not rebind an abandoned plan"),
            )
            .unwrap();
        assert_eq!(first.version_id, replay.version_id);
        repo.abandon_project_plan(&first.plan_id, |_| {
            panic!("repeated abandon did not change the plan")
        })
        .unwrap();
        assert!(!repo.has_linked_project_plan(session).unwrap());
    });
}

#[test]
fn recipient_query_failure_rolls_back_edit_and_abandon_before_delivery() {
    let fixture = Fixture::open();
    let repo = &fixture.repo;
    let plan = repo
        .publish_project_submission(fixture.submission("one", None), || Ok(()), |_, _| {})
        .unwrap();
    let db = Connection::open(&repo.path).unwrap();
    let configure = |sql| crate::project_storage::service::configure_test_writer(&db, sql).unwrap();
    configure("CREATE TEMP VIEW definition_plan_session_links AS
        SELECT CAST(session_id AS BLOB) AS session_id,plan_id FROM main.definition_plan_session_links");
    let edit = || ProjectPlanSubmission {
        source_session: None,
        ..fixture.submission("edit", Some(&plan.plan_id))
    };
    let error = repo
        .publish_project_submission(edit(), || Ok(()), |_, _| panic!("failed edit notified"))
        .unwrap_err();
    let failed_recipient_read = |error| {
        matches!(
            crate::error::ErrorInput::source(error).find_source::<rusqlite::Error>(),
            Some(rusqlite::Error::InvalidColumnType(
                _,
                _,
                rusqlite::types::Type::Blob
            ))
        )
    };
    assert!(failed_recipient_read(error));
    let error = repo
        .abandon_project_plan(&plan.plan_id, |_| panic!("failed abandon notified"))
        .unwrap_err();
    assert!(failed_recipient_read(error));
    assert!(
        repo.replay_project_submission("edit", Some(&plan.plan_id), &fixture.review)
            .unwrap()
            .is_none()
    );
    assert!(
        repo.has_linked_project_plan(fixture.session.as_str())
            .unwrap()
    );
    configure("DROP VIEW temp.definition_plan_session_links");
    let mut published = Vec::new();
    let version = repo
        .publish_project_submission(
            edit(),
            || Ok(()),
            |version, linked| published.push((linked.to_owned(), version.sequence)),
        )
        .unwrap();
    assert_eq!(version.sequence, 2);
    assert_eq!(published, vec![(fixture.session.as_str().to_owned(), 2)]);
}
