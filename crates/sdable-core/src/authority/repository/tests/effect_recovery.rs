#![cfg(test)]

use super::*;

fn prepare(
    repo: &mut AuthorityRepository,
    change: &ChangeRecord,
    lease: &WriterLease,
    command: &CommandId,
    change_scoped: bool,
) -> EffectReceipt {
    if change_scoped {
        repo.prepare_change_effect(command.clone(), lease, &change.id, "current effect".into())
            .unwrap()
    } else {
        repo.update_project_effects(&p(), std::slice::from_ref(command), &[], |store| {
            store
                .prepare_effect(command.clone(), lease, "current effect".into())
                .map_err(crate::error::ErrorInput::from)
        })
        .unwrap()
    }
}

fn command_response(repo: &AuthorityRepository, command: &CommandId) -> String {
    repo.db
        .query_row(
            "SELECT outcome_json FROM authority_command_receipts WHERE domain='authority' AND command_id=?1",
            [command.as_str()],
            |row| row.get(0),
        )
        .unwrap()
}

#[test]
fn restart_preserves_settled_effects_and_prepare_responses() {
    for change_scoped in [false, true] {
        for state in [ReceiptState::Settled, ReceiptState::Failed] {
            let (dir, mut repo, change) = repo();
            let command = c("prepare");
            let lease = repo.acquire_writer_lease(&p(), "host").unwrap();
            let prepared = prepare(&mut repo, &change, &lease, &command, change_scoped);
            let original_response = command_response(&repo, &command);
            let result = Some(format!("effect finished as {state:?}"));
            let settled = if change_scoped {
                repo.update_change(&p(), &change.id, &[], &[], |store| {
                    store
                        .settle_change_effect(
                            &prepared.id,
                            &lease,
                            &change.id,
                            state,
                            result.clone(),
                        )
                        .map_err(crate::error::ErrorInput::from)
                })
                .unwrap()
            } else {
                repo.update_project_effects(
                    &p(),
                    &[],
                    std::slice::from_ref(&prepared.id),
                    |store| {
                        store
                            .settle_effect(&prepared.id, &lease, state, result.clone())
                            .map_err(crate::error::ErrorInput::from)
                    },
                )
                .unwrap()
            };
            assert_eq!(command_response(&repo, &command), original_response);
            assert_eq!(
                prepare(&mut repo, &change, &lease, &command, change_scoped),
                prepared
            );
            assert_eq!(
                repo.effect_receipt(&prepared.id).unwrap(),
                Some(settled.clone())
            );

            let path = dir.path().join("authority.sqlite3");
            for _ in 0..2 {
                drop(repo);
                repo = AuthorityRepository::open_project(&path, &p()).unwrap();
                repo.recover_after_restart().unwrap();
                assert!(!repo.lease_is_current(&lease).unwrap());
                assert_eq!(
                    repo.effect_receipt(&prepared.id).unwrap(),
                    Some(settled.clone())
                );
                assert_eq!(command_response(&repo, &command), original_response);

                let successor = repo.acquire_writer_lease(&p(), "host").unwrap();
                assert_eq!(
                    prepare(&mut repo, &change, &successor, &command, change_scoped),
                    prepared
                );
                assert_eq!(
                    repo.effect_receipt(&prepared.id).unwrap(),
                    Some(settled.clone())
                );
            }
        }
    }
}

#[test]
fn failed_effect_settlement_rolls_back_and_recovers_after_retry() {
    let (dir, mut repo, change) = repo();
    let command = c("prepare");
    let lease = repo.acquire_writer_lease(&p(), "host").unwrap();
    let prepared = prepare(&mut repo, &change, &lease, &command, true);
    let original_response = command_response(&repo, &command);
    repo.configure_test_writer(
        "CREATE TEMP TRIGGER reject_effect_settlement BEFORE UPDATE ON effect_receipts
         BEGIN SELECT RAISE(ABORT,'injected settlement failure'); END;",
    )
    .unwrap();

    let failed = repo.update_change(&p(), &change.id, &[], &[], |store| {
        store
            .settle_change_effect(
                &prepared.id,
                &lease,
                &change.id,
                ReceiptState::Settled,
                Some("completed".into()),
            )
            .map_err(crate::error::ErrorInput::from)
    });
    assert!(
        failed
            .unwrap_err()
            .as_error()
            .to_string()
            .contains("injected settlement failure")
    );
    assert_eq!(
        repo.effect_receipt(&prepared.id).unwrap(),
        Some(prepared.clone())
    );
    assert_eq!(command_response(&repo, &command), original_response);

    repo.configure_test_writer("DROP TRIGGER reject_effect_settlement")
        .unwrap();
    let settled = repo
        .update_change(&p(), &change.id, &[], &[], |store| {
            store
                .settle_change_effect(
                    &prepared.id,
                    &lease,
                    &change.id,
                    ReceiptState::Settled,
                    Some("completed".into()),
                )
                .map_err(crate::error::ErrorInput::from)
        })
        .unwrap();
    drop(repo);
    let mut reopened =
        AuthorityRepository::open_project(&dir.path().join("authority.sqlite3"), &p()).unwrap();
    reopened.recover_after_restart().unwrap();
    assert_eq!(
        reopened.effect_receipt(&prepared.id).unwrap(),
        Some(settled)
    );
    assert_eq!(command_response(&reopened, &command), original_response);
}

#[test]
fn startup_rejects_retired_effect_protocol_without_rewriting_original_receipt() {
    for description in ["allocate-worktree|old", "openspec-new-change|old"] {
        let (_dir, mut repo, _draft) = repo();
        repo.db.execute(
            "INSERT INTO effect_receipts VALUES ('legacy-receipt','p',NULL,'{}',?1,'Prepared',NULL)",
            [description],
        ).unwrap();
        assert!(
            repo.recover_after_restart()
                .unwrap_err()
                .as_error()
                .to_string()
                .contains("explicit offline conversion")
        );
        let persisted: (String, String) = repo
            .db
            .query_row(
                "SELECT description,state FROM effect_receipts WHERE id='legacy-receipt'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        assert_eq!(persisted, (description.into(), "Prepared".into()));
    }
}

#[test]
fn startup_rejects_retired_accept_protocol_without_rewriting_original_progress() {
    let (_dir, mut repo, change) = repo();
    let steps = r#"[{"step":"adoptBaseline","state":"pending","receiptId":null,"result":null,"error":null}]"#;
    repo.db.execute(
        "INSERT INTO change_accept_progress
         (change_id,revision,command_id,failed,done,steps_json) VALUES (?1,0,'legacy-accept',0,0,?2)",
        (change.id.as_str(), steps),
    ).unwrap();
    assert!(
        repo.recover_after_restart()
            .unwrap_err()
            .as_error()
            .to_string()
            .contains("explicit offline conversion")
    );
    let persisted: String = repo
        .db
        .query_row(
            "SELECT steps_json FROM change_accept_progress WHERE change_id=?1",
            [change.id.as_str()],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(persisted, steps);
}
