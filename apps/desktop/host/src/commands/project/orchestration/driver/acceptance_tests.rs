#![cfg(test)]
use super::*;

#[test]
fn acceptance_admission_rechecks_committed_human_gate_and_revision() {
    use crate::commands::acceptance_preflight::tests::QualificationFixture;
    use crate::commands::work_round::CoordinatorRead;
    use sdable_core::session::{InteractionKind, InteractionResult, SessionStore};
    let fixture = QualificationFixture::new();
    let preflight = fixture.read();
    let failed = OrchestrationOperation {
        id: "previous".into(),
        subscription_id: "previous-task".into(),
        kind: OperationKind::Accept,
        state: OperationState::Failed,
        source: OperationSource::Delegation {
            authorization: Delegation {
                id: "original-grant".into(),
                policy: POLICY.into(),
                granted_at_ms: 0,
            },
        },
        basis: serde_json::json!({"acceptanceBasis":preflight.acceptance_basis}),
        result: None,
    };
    assert!(acceptance_retry_required(Some(&failed), None));
    assert!(acceptance_retry_required(Some(&failed), Some(&preflight)));
    let mut unrelated_revision = preflight.clone();
    unrelated_revision.revision += 1;
    assert!(acceptance_retry_required(
        Some(&failed),
        Some(&unrelated_revision)
    ));
    let path = fixture._root.path().join("authority.sqlite3");
    let mut initial = SessionStore::default();
    let session = initial
        .open_change_session(
            &fixture.project,
            fixture.change.clone(),
            vec![],
            sdable_core::authority::Stage::Ready,
            None,
            "codex".into(),
            "open".into(),
        )
        .unwrap();
    initial
        .persist_project_delta(&path, &fixture.project, &SessionStore::default())
        .unwrap();
    let sessions = agent_runtime::SessionController::new();
    sessions.register(&fixture.project, path).unwrap();
    let task = fixture
        .controller
        .authority
        .write_owned(&fixture.project, |repo| {
            repo.orchestration().play_orchestration(
                &fixture.project,
                0,
                Delegation {
                    id: "grant".into(),
                    policy: POLICY.into(),
                    granted_at_ms: 1,
                },
            )?;
            let revision = repo
                .orchestration_read()
                .orchestration_snapshot(&fixture.project)?
                .configuration
                .revision;
            repo.orchestration()
                .configure_orchestration(&fixture.project, revision, 2, 0)?;
            repo.observe_change_lifecycle(&fixture.project, &fixture.change)?;
            Ok(repo.orchestration().adopt_orchestration_change(
                &fixture.project,
                &fixture.change,
                "adopt",
                1,
            )?)
        })
        .unwrap();
    let snapshot = fixture
        .controller
        .authority
        .read_owned(&fixture.project, |repo| {
            Ok(repo
                .orchestration_read()
                .orchestration_snapshot(&fixture.project)?)
        })
        .unwrap();
    let ready = BTreeMap::from([(fixture.change.clone(), (Some(1), preflight.revision))]);
    let mut observed = BTreeMap::new();
    assert!(
        observation::next_ready_observation(&snapshot, &ready, &mut observed, "free")
            .unwrap()
            .is_some()
    );
    {
        let mut guard = sessions.lock(&fixture.project).unwrap();
        let mut next = guard.clone();
        next.submit_interaction(
            "human-gate",
            &session.id,
            None,
            InteractionKind::Questions,
            serde_json::json!({}),
            true,
        )
        .unwrap();
        guard.persist(next).unwrap();
    }
    let basis = serde_json::json!({"revision":preflight.revision,"acceptanceBasis":preflight.acceptance_basis});
    fixture
        .controller
        .authority
        .write_owned(&fixture.project, |repo| {
            repo.orchestration().record_orchestration_preflight(
                &fixture.project,
                &task.id,
                preflight.clone(),
            )?;
            assert_eq!(
                repo.observe_change_lifecycle(&fixture.project, &fixture.change)?
                    .revision,
                preflight.revision
            );
            assert!(
                boundary::admit_acceptance_operation(
                    &CoordinatorRead::from_test_sessions(&sessions),
                    repo,
                    &fixture.project,
                    &task,
                    "accept",
                    OperationKind::Accept,
                    basis.clone()
                )?
                .is_none()
            );
            assert!(
                repo.orchestration_read()
                    .orchestration_snapshot(&fixture.project)?
                    .operations
                    .is_empty()
            );
            Ok(())
        })
        .unwrap();
    {
        let mut guard = sessions.lock(&fixture.project).unwrap();
        let mut next = guard.clone();
        next.process_interaction(
            "human-gate",
            0,
            InteractionResult::Answered {
                response: serde_json::json!({"answer":"resolved"}),
            },
        )
        .unwrap();
        guard.persist(next).unwrap();
    }
    assert!(
        observation::next_ready_observation(&snapshot, &ready, &mut observed, "free")
            .unwrap()
            .is_none()
    );
    observation::invalidate_changed_observations(
        &snapshot,
        &std::collections::BTreeSet::from([fixture.change.clone()]),
        &mut observed,
    );
    assert!(
        observation::next_ready_observation(&snapshot, &ready, &mut observed, "free")
            .unwrap()
            .is_some()
    );
    assert!(
        observation::next_ready_observation(&snapshot, &ready, &mut observed, "free")
            .unwrap()
            .is_none()
    );
    fixture
        .controller
        .authority
        .write_owned(&fixture.project, |repo| {
            let mut stale = basis.clone();
            stale["revision"] = serde_json::json!(preflight.revision + 1);
            assert!(
                boundary::admit_acceptance_operation(
                    &CoordinatorRead::from_test_sessions(&sessions),
                    repo,
                    &fixture.project,
                    &task,
                    "stale",
                    OperationKind::Accept,
                    stale
                )?
                .is_none()
            );
            assert!(
                boundary::admit_acceptance_operation(
                    &CoordinatorRead::from_test_sessions(&sessions),
                    repo,
                    &fixture.project,
                    &task,
                    "accept",
                    OperationKind::Accept,
                    basis
                )?
                .is_some()
            );
            assert_eq!(
                repo.orchestration_read()
                    .orchestration_snapshot(&fixture.project)?
                    .operations
                    .len(),
                1
            );
            Ok(())
        })
        .unwrap();
}
