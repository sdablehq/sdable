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
fn reserved_and_published_tool_requests_share_the_original_raw_identity() {
    let fixture = Fixture::open();
    let repo = &fixture.repo;
    let request = "raw-request";
    let original = "a".repeat(64);
    let changed = "b".repeat(64);
    repo.reserve_project_submission(
        request,
        None,
        &fixture.review,
        None,
        Some(&original),
        "material",
    )
    .unwrap();
    assert!(
        repo.project_submission_basis(request, None, &fixture.review, None, Some(&changed))
            .is_err()
    );
    let version = repo
        .publish_project_submission_with_initiative(
            fixture.submission(request, None),
            None,
            Some(&original),
            || Ok(()),
            |_, _| {},
        )
        .unwrap();
    let replayed = repo
        .replay_project_tool_submission(
            request,
            &original,
            |_| panic!("exact replay"),
            || panic!("raw receipt"),
        )
        .unwrap()
        .unwrap();
    assert_eq!(replayed.version.version_id, version.version_id);
    let rejected = repo
        .replay_project_tool_submission(request, &changed, |_| Ok(()), || panic!("raw receipt"))
        .unwrap_err();
    assert_eq!(
        rejected
            .operation_rejection()
            .unwrap()
            .data
            .as_ref()
            .unwrap()["reason"],
        "plan-request-mismatch"
    );
    assert_eq!(
        repo.project_plan_versions(&version.plan_id)
            .unwrap()
            .1
            .len(),
        1
    );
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
        repo.replay_project_submission("edit", Some(&plan.plan_id), &fixture.review, None)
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

#[test]
fn workflow_selection_and_first_plan_write_have_one_admission_order() {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc;
    use std::time::Duration;

    let fixture = Fixture::open();
    let repo = &fixture.repo;
    let switched = &AtomicBool::new(false);
    let timeout = Duration::from_secs(5);

    std::thread::scope(|scope| {
        let (inside_commit, entered) = mpsc::channel();
        let (switch_started, starting) = mpsc::channel();
        let selector = scope.spawn(move || {
            entered.recv_timeout(timeout).unwrap();
            switch_started.send(()).unwrap();
            repo.order_project_workflow_selection(|| {
                switched.store(true, Ordering::SeqCst);
                Ok(())
            })
            .unwrap();
        });
        let first = repo
            .publish_project_submission(
                fixture.submission("admitted-first", None),
                || {
                    inside_commit.send(()).unwrap();
                    starting.recv_timeout(timeout).unwrap();
                    assert!(!switched.load(Ordering::SeqCst));
                    Ok(())
                },
                |_, _| {},
            )
            .unwrap();
        selector.join().unwrap();
        assert!(switched.load(Ordering::SeqCst));

        let stale = repo.publish_project_submission(
            fixture.submission("selection-first", None),
            || Err(crate::error::ErrorInput::message("stale workflow")),
            |_, _| panic!("stale submission reached publication"),
        );
        assert!(stale.is_err());
        assert!(
            repo.replay_project_submission("selection-first", None, &fixture.review, None)
                .unwrap()
                .is_none()
        );
        let replay = repo
            .publish_project_submission(
                fixture.submission("admitted-first", None),
                || panic!("a replay must skip current workflow admission"),
                |_, _| {},
            )
            .unwrap();
        assert_eq!(replay.version_id, first.version_id);
    });
}

#[test]
fn two_checked_edits_append_in_registration_order() {
    let fixture = Fixture::open();
    let repo = &fixture.repo;
    let first = repo
        .publish_project_submission(fixture.submission("initial", None), || Ok(()), |_, _| {})
        .unwrap();
    let plan_id = first.plan_id.as_str();
    let ready = std::sync::Barrier::new(2);
    let (left, right) = std::thread::scope(|threads| {
        let edit = |request, title| {
            let mut review = fixture.review.clone();
            review.title = Some(title);
            ready.wait();
            repo.publish_project_submission(
                ProjectPlanSubmission {
                    review: &review,
                    ..fixture.submission(request, Some(plan_id))
                },
                || Ok(()),
                |_, _| {},
            )
            .unwrap()
        };
        let left = threads.spawn(move || edit("left", "Left".into()));
        let right = edit("right", "Right".into());
        (left.join().unwrap(), right)
    });
    let versions = repo.project_plan_versions(plan_id).unwrap().1;
    assert_eq!(
        versions
            .iter()
            .map(|version| version.sequence)
            .collect::<Vec<_>>(),
        vec![1, 2, 3]
    );
    for submitted in [left, right] {
        let stored = &versions[(submitted.sequence - 1) as usize];
        assert_eq!(stored.version_id, submitted.version_id);
        assert_eq!(stored.review, submitted.review);
    }
    assert_eq!(
        repo.latest_project_plan_version(plan_id)
            .unwrap()
            .unwrap()
            .version_id,
        versions[2].version_id
    );
}

#[test]
fn explicit_outcomes_reach_the_same_confirmed_draft_without_openspec_files() {
    use crate::session::ProjectPlanConfirmationRoute;
    let mut fixture = Fixture::open();
    let project = ProjectId::from("project:publication".to_owned());
    let db = fixture._directory.path().join("project.sqlite3");
    fixture.review=serde_json::from_value(serde_json::json!({
        "version":1,"locale":"en-US","title":"Search","description":"Find archived projects",
        "delivery":{"plan":"Include archives in manual search","requirements":[
            {"key":"find","content":"Manual search includes archived projects","scenarios":["Archive, restart, then search"]}],
            "revision":{"kind":"proposed","text":"Archived projects stay searchable"}}
    })).unwrap();
    assert!(fixture.review.uses_delivery_only());
    crate::session::validate_definition_review(&fixture.review).unwrap();
    let repo = &fixture.repo;
    let digest = "d".repeat(64);
    repo.reserve_project_submission(
        "submit",
        None,
        &fixture.review,
        None,
        Some(&digest),
        "material",
    )
    .unwrap();
    let version = repo
        .publish_project_submission_with_initiative(
            fixture.submission("submit", None),
            None,
            Some(&digest),
            || Ok(()),
            |_, _| {},
        )
        .unwrap();
    let confirm = || {
        repo.admit_project_plan_confirmation(
            &version.plan_id,
            &version.version_id,
            &version.fingerprint,
            "confirm",
        )
        .unwrap()
    };
    let ProjectPlanConfirmationRoute::Individual(mut command) = confirm() else {
        panic!("not available")
    };
    let mut authority =
        crate::authority_storage::AuthorityRepository::open_project(&db, &project).unwrap();
    let observation = crate::authority::DraftGitObservation {
        ref_name: "main".into(),
        commit: "material".into(),
    };
    let target = command
        .create_target(&mut authority, &project, &observation, None)
        .unwrap();
    assert_eq!(target.delivery, fixture.review.delivery);
    assert_eq!(
        target.requirements[0].kind,
        crate::authority::RequirementKind::Outcome
    );
    assert!(target.definition_documents.is_none());
    repo.bind_project_plan_confirmation_target("confirm", &target.id)
        .unwrap();
    command.change_id = Some(target.id.clone());
    let action = authority
        .admit_project_plan_creation_action(&project, &command, 3)
        .unwrap();
    assert_eq!(action.status, crate::action::ActionStatus::Completed);
    let ProjectPlanConfirmationRoute::Individual(replayed) = confirm() else {
        panic!("lost receipt")
    };
    assert_eq!(replayed.change_id.as_ref(), Some(&target.id));
    assert_eq!(
        authority.change(&project, &target.id).unwrap().delivery,
        fixture.review.delivery
    );
    // Only the submitting turn can identify the discussion, never an arbitrary linked session.
    let current = authority.change(&project, &target.id).unwrap();
    let revision = current.revision;
    assert!(
        authority
            .discussion_option(&project, &target.id, revision)
            .unwrap()
            .is_none()
    );
    let source = fixture.session.as_str();
    authority
        .db
        .execute(
            "INSERT INTO turns(id,session_id,event_id,status,phase,started_at_ms,revision)
        VALUES('authoring',?1,'authoring',json_quote('running'),json_quote('accepted'),1,1)",
            [source],
        )
        .unwrap();
    authority
        .db
        .execute(
            "INSERT INTO definition_plan_version_sources(request_id,turn_id)
        VALUES('submit','authoring')",
            [],
        )
        .unwrap();
    let option = authority
        .discussion_option(&project, &target.id, revision)
        .unwrap()
        .unwrap();
    assert_eq!(option["source"], source);
    assert_eq!(option["enabled"], false);
    assert!(
        authority
            .set_discussion_option(&project, &target.id, revision, "other", true)
            .is_err()
    );
    assert!(
        authority
            .set_discussion_option(&project, &target.id, revision + 1, source, true)
            .is_err()
    );
    authority
        .set_discussion_option(&project, &target.id, revision, source, true)
        .unwrap();
    assert_eq!(
        authority
            .discussion_option(&project, &target.id, revision)
            .unwrap()
            .unwrap()["enabled"],
        true
    );
    authority
        .set_discussion_option(&project, &target.id, revision, source, false)
        .unwrap();
    assert_eq!(
        authority
            .discussion_option(&project, &target.id, revision)
            .unwrap()
            .unwrap()["enabled"],
        false
    );
    assert_eq!(authority.change(&project, &target.id).unwrap(), current);
    authority
        .set_discussion_option(&project, &target.id, revision, source, true)
        .unwrap();
    let active = authority
        .begin_running_with_basis(
            &project,
            &target.id,
            crate::authority::CommandId::from("activate".to_string()),
            revision,
            crate::authority::AttemptId::from("attempt".to_string()),
            current.workspace.id.unwrap(),
            "main".into(),
            "material".into(),
            "catalog".into(),
            vec![],
        )
        .unwrap();
    assert!(
        authority
            .set_discussion_option(&project, &target.id, revision, source, true)
            .is_err()
    );
    let mut sessions = SessionStore::default();
    let mut worker = sessions
        .open_change_session(
            &project,
            target.id.clone(),
            vec![],
            crate::authority::Stage::Running,
            active.attempt_id.clone(),
            "codex".into(),
            "worker".into(),
        )
        .unwrap();
    worker.trigger = Some(crate::session::AgentTrigger::Run);
    let background = authority.worker_discussion(&worker).unwrap().unwrap();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&background).unwrap()["source"],
        source
    );
    worker.trigger = Some(crate::session::AgentTrigger::EvidenceReview);
    assert!(authority.worker_discussion(&worker).unwrap().is_none());
    worker.trigger = Some(crate::session::AgentTrigger::Run);
    worker.attempt_id = None;
    assert!(authority.worker_discussion(&worker).unwrap().is_none());
}
