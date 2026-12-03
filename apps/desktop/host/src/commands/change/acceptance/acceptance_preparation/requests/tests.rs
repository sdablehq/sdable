#![cfg(test)]
use super::super::super::acceptance_preparation::recheck_tests::{advance_target, prepare};
use super::*;
use crate::commands::acceptance_preflight::tests::QualificationFixture;
use crate::commands::definition_materials::test_git;
use sdable_core::{authority_storage::AuthorityRepository, orchestration::*};

fn request(f: &QualificationFixture, id: &str) -> PreparationRequest {
    let current = f.read();
    PreparationRequest {
        command_id: id.into(),
        project_id: f.project.clone(),
        change_id: f.change.clone(),
        revision: current.revision,
        acceptance_basis: current.acceptance_basis.unwrap(),
    }
}
fn journal(f: &QualificationFixture) -> AuthorityRepository {
    AuthorityRepository::open_project(&f._root.path().join("authority.sqlite3"), &f.project)
        .unwrap()
}
fn managed_request(
    f: &QualificationFixture,
    repo: &mut AuthorityRepository,
    id: &str,
) -> PreparationRequest {
    let cfg = repo
        .orchestration_read()
        .orchestration_snapshot(&f.project)
        .unwrap()
        .configuration;
    repo.orchestration()
        .configure_orchestration(&f.project, cfg.revision, 1, 0)
        .unwrap();
    let cfg = repo
        .orchestration_read()
        .orchestration_snapshot(&f.project)
        .unwrap()
        .configuration;
    repo.orchestration()
        .play_orchestration(
            &f.project,
            cfg.revision,
            Delegation {
                id: "test-human-grant".into(),
                policy: POLICY.into(),
                granted_at_ms: 1,
            },
        )
        .unwrap();
    let subscription = OrchestrationSubscription {
        id: "already-managed".into(),
        project_id: f.project.clone(),
        change_id: f.change.clone(),
        source: OrchestrationSource::prepared_marker("original-mark".into()),
        group: Group::Work,
        waiting_reason: None,
        acceptance_wait: None,
        active_operation_id: None,
        last_operation_id: None,
        continue_intents: vec![],
        handed_over: false,
        settled_reason: None,
        auto_advance: AutoAdvance::default(),
    };
    let db = rusqlite::Connection::open(f._root.path().join("authority.sqlite3")).unwrap();
    db.execute(
        "INSERT INTO orchestration_subscriptions VALUES(?1,?2,?3,?4,1,?5)",
        rusqlite::params![
            subscription.id,
            f.project.as_str(),
            f.change.as_str(),
            subscription.source.key(),
            serde_json::to_string(&subscription).unwrap()
        ],
    )
    .unwrap();
    let req = request(f, id);
    repo.orchestration()
        .admit_orchestration_operation(
            &f.project,
            &subscription.id,
            id,
            OperationKind::PrepareAccept,
            serde_json::json!({"revision":req.revision,"acceptanceBasis":req.acceptance_basis}),
        )
        .unwrap()
        .unwrap();
    req
}
fn consume(
    repo: &mut AuthorityRepository,
    req: &PreparationRequest,
    receipt: PreparationReceipt,
) -> Result<Option<AcceptPreparation>, ErrorInput> {
    crate::commands::orchestration::preparation::consume(receipt, false, None, |state, result| {
        repo.orchestration().settle_orchestration_operation(
            &req.project_id,
            &req.command_id,
            state,
            Some(result),
        )?;
        Ok(())
    })
}
fn release_handover(repo: &mut AuthorityRepository, req: &PreparationRequest) {
    repo.orchestration()
        .update_orchestration_subscription(&req.project_id, "already-managed", None, None, false)
        .unwrap();
    assert_eq!(
        repo.orchestration_read()
            .orchestration_snapshot(&req.project_id)
            .unwrap()
            .work_count(),
        0
    );
}
fn read(
    slot: &Mutex<AcceptPreparationOwner>,
    repo: &mut AuthorityRepository,
    req: &PreparationRequest,
) -> PreparationReceipt {
    reconcile(slot, req, |pending| {
        if let Some(pending) = pending {
            repo.accept_preparation_requests().finish(req, pending)?;
        }
        Ok(repo.accept_preparation_requests().reconcile(req)?)
    })
    .unwrap()
}
#[test]
fn interrupted_before_call_is_closed_and_active_worker_is_never_reinterpreted_as_absent() {
    let f = QualificationFixture::new();
    let mut repo = journal(&f);
    let slot = Mutex::new(AcceptPreparationOwner::default());
    let req = managed_request(&f, &mut repo, "before-call");
    lock_owner(&slot)
        .unwrap()
        .begin(&scope(&req.project_id, &req.change_id))
        .unwrap();
    lock_owner(&slot).unwrap().active_requests.insert(
        scope(&req.project_id, &req.change_id),
        req.command_id.clone(),
    );
    assert!(matches!(
        read(&slot, &mut repo, &req),
        PreparationReceipt::Running
    ));
    let unknown = read(&slot, &mut repo, &req);
    consume(&mut repo, &req, unknown).unwrap();
    let s = repo
        .orchestration_read()
        .orchestration_snapshot(&req.project_id)
        .unwrap();
    assert_eq!(s.work_count(), 1);
    assert_eq!(
        s.operations
            .iter()
            .find(|r| r.id == req.command_id)
            .unwrap()
            .state,
        OperationState::Unknown
    );
    finish_preparation(&slot, &scope(&req.project_id, &req.change_id), Ok(())).unwrap();
    repo.orchestration()
        .handover_orchestration(&req.project_id, &req.change_id)
        .unwrap();
    consume(&mut repo, &req, read(&slot, &mut journal(&f), &req)).unwrap();
    release_handover(&mut repo, &req);
    assert!(matches!(
        read(&slot, &mut repo, &req),
        PreparationReceipt::NotAdmitted
    ));
    assert!(repo.accept_preparation_requests().begin(&req).is_err());
    let running = PreparationRequest {
        command_id: "admitted-unknown".into(),
        ..req
    };
    repo.accept_preparation_requests().begin(&running).unwrap();
    assert!(matches!(
        read(&slot, &mut repo, &running),
        PreparationReceipt::Running
    ));
}
#[test]
fn completed_material_survives_lost_return_and_owner_write_failure_without_reexecution() {
    let f = QualificationFixture::new();
    advance_target(&f, "target-after-ready");
    let mut repo = journal(&f);
    let slot = Mutex::new(AcceptPreparationOwner::default());
    let req = managed_request(&f, &mut repo, "prepared-original");
    repo.accept_preparation_requests().begin(&req).unwrap();
    let (response, prepared) = prepare(&f, "receipt-material", || {}).unwrap();
    let prepared = prepared.unwrap();
    let key = scope(&req.project_id, &req.change_id);
    lock_owner(&slot)
        .unwrap()
        .prepared
        .insert(key.clone(), prepared.clone());
    let failed = finish_with(&slot, &req, Ok(response.clone()), |_| {
        Err("injected owner write failure".into())
    });
    assert!(failed.is_err());
    {
        let mut owner = lock_owner(&slot).unwrap();
        owner.busy.insert(key.clone());
        owner
            .active_requests
            .insert(key.clone(), "later-manual-preparation".into());
    }
    let receipt = read(&slot, &mut repo, &req);
    assert!(matches!(&receipt, PreparationReceipt::Finished {result:Ok(p),..} if p==&response));
    let db = rusqlite::Connection::open(f._root.path().join("authority.sqlite3")).unwrap();
    db.execute_batch("CREATE TRIGGER fail_orchestration_settle BEFORE UPDATE ON orchestration_operations BEGIN SELECT RAISE(ABORT,'injected orchestration settlement failure'); END").unwrap();
    assert!(consume(&mut repo, &req, receipt.clone()).is_err());
    assert_eq!(
        repo.orchestration_read()
            .orchestration_snapshot(&req.project_id)
            .unwrap()
            .subscriptions[0]
            .active_operation_id
            .as_deref(),
        Some(req.command_id.as_str())
    );
    db.execute_batch("DROP TRIGGER fail_orchestration_settle")
        .unwrap();
    finish_preparation(&slot, &key, Ok(())).unwrap();
    drop(repo);
    let mut repo = journal(&f);
    let reopened = Mutex::new(AcceptPreparationOwner::default());
    let receipt = read(&reopened, &mut repo, &req);
    assert!(matches!(&receipt, PreparationReceipt::Finished {result:Ok(p),..} if p==&response));
    repo.orchestration()
        .handover_orchestration(&req.project_id, &req.change_id)
        .unwrap();
    let recovered = consume(&mut repo, &req, receipt).unwrap().unwrap();
    assert_eq!(recovered, response);
    release_handover(&mut repo, &req);
    let restored = lock_owner(&reopened).unwrap().snapshot(&key);
    assert_eq!(
        restored.prepared.as_ref().unwrap().integration,
        prepared.integration
    );
    let change = f
        .controller
        .authority
        .read_owned(&f.project, |authority| {
            authority
                .change(&f.project, &f.change)
                .map_err(ErrorInput::from)
        })
        .unwrap();
    let workspace = verified_change_workspace(&test_git(), &f.source, &change).unwrap();
    restored
        .validate(
            &test_git(),
            &f.source,
            &workspace,
            &change,
            &response.acceptance_basis,
            "receipt-material",
        )
        .unwrap();
    assert!(repo.accept_preparation_requests().begin(&req).is_err());
    discard_preparation(
        &reopened,
        &test_git(),
        &f.source,
        &key,
        "receipt-material",
        || Ok(None),
    )
    .unwrap();
}
#[test]
fn original_failure_identity_survives_owner_result_readback() {
    let f = QualificationFixture::new();
    advance_target(&f, "failure-target");
    let mut repo = journal(&f);
    let req = managed_request(&f, &mut repo, "failed-original");
    let slot = Mutex::new(AcceptPreparationOwner::default());
    repo.accept_preparation_requests().begin(&req).unwrap();
    let failed = prepare(&f, "failed-material", || {
        std::fs::write(
            f.source.join("new-dirty-target"),
            "changes during preparation",
        )
        .unwrap();
    });
    let error = match failed {
        Err(error) => error,
        Ok(_) => panic!("changed target must reject preparation"),
    };
    let original = sdable_core::error::ErrorScope::named("prepare_accept").capture(error);
    let error_id = original.error_id().unwrap().to_owned();
    assert!(
        finish_with(&slot, &req, Err(original.into()), |r| Ok(repo
            .accept_preparation_requests()
            .finish(&req, r)?))
        .is_err()
    );
    let receipt = read(&slot, &mut repo, &req);
    assert!(consume(&mut repo, &req, receipt.clone()).unwrap().is_none());
    let s = repo
        .orchestration_read()
        .orchestration_snapshot(&req.project_id)
        .unwrap();
    assert!(s.subscriptions[0].active_operation_id.is_none());
    assert_eq!(
        s.subscriptions[0].waiting_reason.as_deref(),
        Some("operationFailed")
    );
    assert!(sdable_core::orchestration::acceptance_retry_required(
        s.operations
            .iter()
            .find(|operation| operation.id == req.command_id),
        None,
    ));
    assert!(
        !crate::git::workspace_path(&f.source, "failed-material")
            .unwrap()
            .exists()
    );
    let PreparationReceipt::Finished {
        result: Err(error), ..
    } = receipt
    else {
        panic!("failure missing")
    };
    assert_eq!(
        crate::response::error_from_response(&error)
            .unwrap()
            .error_id(),
        Some(error_id.as_str())
    );
}
