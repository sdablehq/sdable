#![cfg(test)]
use super::*;
use crate::{
    authority::CreateChangeInput, authority_storage::AuthorityRepository, error::ErrorInput,
    work_storage::FixtureSelection,
};

#[test]
fn failed_sql_save_rolls_back_complete_review_and_history_then_retry_survives_restart() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("project.sqlite3");
    let project = ProjectId::from("p".to_string());
    let mut repository = AuthorityRepository::create_project(&path, &project).unwrap();
    let change = repository
        .create_change(
            &project,
            "create".to_string().into(),
            CreateChangeInput {
                title: "review persistence".into(),
                description: "atomic formal result".into(),
                destination_ref: Some("main".into()),
                ..Default::default()
            },
        )
        .unwrap();
    let scope = FixtureSelection::Change(change.id.clone());
    let session = SessionId::from("reviewer".to_string());
    let input = repository
        .seed_domains_for_test(&project, &scope, |work| {
            let evidence = &mut work.evidence;
            evidence
                .submit_evidence(
                    &project,
                    &change.id,
                    &"a".to_string().into(),
                    None,
                    EvidenceInput {
                        summary: "Evidence observation".into(),
                        kind: EvidenceKind::Text,
                        content: "actual observation".into(),
                    },
                    vec![EvidenceBindingInput {
                        requirement_key: "r1".into(),
                        applicability_rationale: "observed promised behavior".into(),
                        limitations: vec![],
                    }],
                    "basis".into(),
                    EvidenceProvenance {
                        source: EvidenceSource::AgentReport,
                        source_action_execution: None,
                    },
                    "observation".into(),
                )
                .map_err(ErrorInput::source)?;
            let mut requirements = super::tests::requirements();
            requirements[0].change_id = change.id.clone();
            let input = evidence.review_input(
                &project,
                &change.id,
                &"a".to_string().into(),
                "basis",
                requirements,
                1,
            );
            evidence
                .begin_review(
                    session.clone(),
                    "execution".to_string().into(),
                    "ready:persistence".into(),
                    input.clone(),
                )
                .map_err(ErrorInput::from)?;
            Ok(input)
        })
        .unwrap();
    let connection = rusqlite::Connection::open(&path).unwrap();
    let count = || {
        connection
            .query_row("SELECT COUNT(*) FROM change_history_events", [], |row| {
                row.get::<_, i64>(0)
            })
            .unwrap()
    };
    let initial_history = count();
    connection.execute_batch("CREATE TRIGGER reject_review BEFORE UPDATE ON work_reviews BEGIN SELECT RAISE(ABORT, 'injected review save failure'); END;").unwrap();
    let verdicts = vec![RequirementVerdict {
        summary: Some("Requirement assessment".into()),
        requirement_key: "r1".into(),
        approved: true,
        reason: "actual observation proves the promise".into(),
        evidence_feedback: vec![],
    }];
    let error = repository
        .seed_domains_for_test(&project, &scope, |work| {
            work.evidence
                .finish_requirement_review_fixture(&session, &input, verdicts.clone())
                .map_err(ErrorInput::from)
        })
        .unwrap_err();
    assert!(
        error
            .as_error()
            .to_string()
            .contains("injected review save failure")
    );
    let failed = repository.read_fixture_domains(&project, &scope).unwrap();
    assert!(
        failed
            .evidence
            .review_for_session(&session)
            .unwrap()
            .result
            .is_none()
    );
    assert_eq!(
        failed.evidence.bindings[&input.bindings[0].id],
        input.bindings[0]
    );
    assert_eq!(count(), initial_history);
    connection
        .execute_batch("DROP TRIGGER reject_review;")
        .unwrap();
    let saved = repository
        .seed_domains_for_test(&project, &scope, |work| {
            work.evidence
                .finish_requirement_review_fixture(&session, &input, verdicts.clone())
                .map_err(ErrorInput::from)
        })
        .unwrap();
    let committed_history = count();
    assert!(committed_history > initial_history);
    drop(repository);
    let mut repository = AuthorityRepository::open_project(&path, &project).unwrap();
    let snapshot = repository.read_fixture_domains(&project, &scope).unwrap();
    let current = snapshot.evidence.review_input(
        &project,
        &change.id,
        &input.attempt_id,
        &input.material_basis,
        input.requirements.clone(),
        1,
    );
    let repeated = repository
        .seed_domains_for_test(&project, &scope, |work| {
            work.evidence
                .finish_requirement_review_fixture(&session, &current, verdicts)
                .map_err(ErrorInput::from)
        })
        .unwrap();
    assert_eq!(
        serde_json::to_value(repeated).unwrap(),
        serde_json::to_value(saved).unwrap()
    );
    assert_eq!(count(), committed_history);
    assert_eq!(
        snapshot.evidence.bindings[&input.bindings[0].id],
        input.bindings[0]
    );
    assert!(
        snapshot
            .evidence
            .review_for_session(&session)
            .unwrap()
            .result
            .is_some()
    );
    for (code, requirement) in [(true, true), (false, true), (true, false)] {
        repository
            .seed_domains_for_test(&project, &scope, |work| {
                let review = work.evidence.reviews.get_mut(&session).unwrap();
                review.policy_digest = "prior-policy".into();
                let result = review.result.as_mut().unwrap();
                result.codebase.approved = code;
                result.codebase.summary = None;
                result.verdicts[0].approved = requirement;
                result.verdicts[0].summary = None;
                Ok(())
            })
            .unwrap();
        let before = serde_json::to_value(
            repository
                .read_fixture_domains(&project, &scope)
                .unwrap()
                .evidence,
        )
        .unwrap();
        drop(repository);
        repository = AuthorityRepository::open_project(&path, &project).unwrap();
        let snapshot = repository.read_fixture_domains(&project, &scope).unwrap();
        let review = snapshot
            .evidence
            .only_completed_review_fixture(&current)
            .unwrap();
        assert_eq!(review.policy_digest, "prior-policy");
        assert_eq!(review.result.as_ref().unwrap().codebase.approved, code);
        assert_eq!(
            review.result.as_ref().unwrap().verdicts[0].approved,
            requirement
        );
        assert_eq!(review.result.as_ref().unwrap().codebase.summary, None);
        assert_eq!(serde_json::to_value(snapshot.evidence).unwrap(), before);
    }
}
