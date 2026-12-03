#![cfg(test)]
use super::*;
use crate::control_plane::behavior::tests::fixture;

fn planned(
    controller: &BehaviorController,
    project: &ProjectId,
    global_source: bool,
) -> PrincipleTransfer {
    let source = if global_source { "global" } else { "project" };
    let before = controller
        .create_principle(
            project,
            source,
            PrincipleApplication::Base,
            "Before".into(),
            "original content".into(),
        )
        .unwrap();
    let mut after = before.clone();
    after.revision += 1;
    after.title = "After".into();
    after.content = "approved content".into();
    after.scope = if global_source {
        PrincipleScope::Project {
            project_id: project.clone(),
        }
    } else {
        PrincipleScope::Global
    };
    PrincipleTransfer {
        schema_version: 1,
        project_id: project.clone(),
        before,
        after,
        applied: false,
    }
}
fn publish_intent(
    controller: &BehaviorController,
    project: &ProjectId,
    receipt: &PrincipleTransfer,
) {
    write_json(&controller.transfer_path(project).unwrap(), receipt, true).unwrap();
    write_json(
        &controller.pointer_path(),
        &TransferPointer {
            schema_version: 1,
            project_id: project.clone(),
        },
        true,
    )
    .unwrap();
}
#[test]
fn candidate_project_recovers_original_transfer_without_opening_business() {
    let (_directory, controller, project, _) = fixture();
    let receipt = planned(&controller, &project, false);
    publish_intent(&controller, &project, &receipt);
    let global = controller.global_path.clone();
    let path = controller.project_path(&project).unwrap();
    let transfer = controller.transfer_path(&project).unwrap();
    drop(controller);
    let reopened = BehaviorController::new(
        crate::config_store::principle_fixture(&global),
        global,
        None,
    );
    let lifecycle = crate::control_plane::project_handle::ProjectLifecycle::preparing();
    lifecycle.set("Activating");
    reopened
        .register_with_lifecycle(&project, path, transfer.clone(), lifecycle.clone())
        .unwrap();
    assert!(reopened.snapshot(&project).is_err());
    assert!(
        reopened
            .recover_transfers_for_activation(
                &project,
                &crate::control_plane::project_handle::ProjectLifecycle::preparing()
            )
            .is_err()
    );
    reopened
        .recover_transfers_for_activation(&project, &lifecycle)
        .unwrap();
    assert!(!transfer.exists());
    assert!(reopened.snapshot(&project).is_err());
    lifecycle.set("Active");
    assert!(
        reopened
            .snapshot(&project)
            .unwrap()
            .records()
            .iter()
            .any(|record| record == &receipt.after)
    );
}
#[test]
fn restart_after_each_durable_write_recovers_exact_scope_transfer() {
    for global_source in [false, true] {
        for boundary in 0..5 {
            let (directory, controller, project, other) = fixture();
            let mut receipt = planned(&controller, &project, global_source);
            write_json(&controller.transfer_path(&project).unwrap(), &receipt, true).unwrap();
            if boundary >= 1 {
                write_json(
                    &controller.pointer_path(),
                    &TransferPointer {
                        schema_version: 1,
                        project_id: project.clone(),
                    },
                    true,
                )
                .unwrap();
            }
            if boundary >= 2 {
                controller
                    .update_partition(&project, &receipt.after.scope, |store| {
                        (store.compare_exchange_record(None, Some(&receipt.after)))
                            .map_err(sdable_core::error::ErrorInput::message)
                    })
                    .unwrap();
            }
            if boundary >= 3 {
                controller
                    .update_partition(&project, &receipt.before.scope, |store| {
                        (store.compare_exchange_record(Some(&receipt.before), None))
                            .map_err(sdable_core::error::ErrorInput::message)
                    })
                    .unwrap();
            }
            if boundary >= 4 {
                receipt.applied = true;
                write_json(
                    &controller.transfer_path(&project).unwrap(),
                    &receipt,
                    false,
                )
                .unwrap();
            }
            assert!(controller.snapshot(&other).is_err());
            let global_path = controller.global_path.clone();
            let project_path = controller.project_path(&project).unwrap();
            let other_path = controller.project_path(&other).unwrap();
            drop(controller);
            let reopened = BehaviorController::new(
                crate::config_store::principle_fixture(&global_path),
                global_path,
                None,
            );
            reopened.register(&project, project_path).unwrap();
            reopened.register(&other, other_path).unwrap();
            reopened.recover_transfers(&project).unwrap();
            reopened.recover_transfers(&project).unwrap();
            let view = reopened.snapshot(&project).unwrap();
            assert_eq!(
                view.records()
                    .iter()
                    .find(|record| record.key == receipt.after.key),
                Some(&receipt.after)
            );
            assert!(!reopened.transfer_path(&project).unwrap().exists());
            assert!(!reopened.pointer_path().exists());
            assert!(directory.path().exists());
        }
    }
}
#[test]
fn pending_global_fence_blocks_even_when_owning_project_is_not_activated() {
    let (_directory, controller, project, other) = fixture();
    let receipt = planned(&controller, &project, false);
    publish_intent(&controller, &project, &receipt);
    let global_path = controller.global_path.clone();
    let other_path = controller.project_path(&other).unwrap();
    drop(controller);
    let reopened = BehaviorController::new(
        crate::config_store::principle_fixture(&global_path),
        global_path,
        None,
    );
    reopened.register(&other, other_path).unwrap();
    assert!(
        reopened
            .snapshot(&other)
            .unwrap_err()
            .as_error()
            .to_string()
            .contains("requires recovery")
    );
    assert!(
        reopened
            .create_principle(
                &other,
                "global",
                PrincipleApplication::Base,
                "No".into(),
                "blocked".into()
            )
            .is_err()
    );
}
#[test]
fn recovery_never_overwrites_a_changed_record_or_invents_a_missing_source() {
    for remove_source in [false, true] {
        let (_directory, controller, project, _) = fixture();
        let receipt = planned(&controller, &project, false);
        publish_intent(&controller, &project, &receipt);
        controller
            .update_partition(&project, &receipt.before.scope, |store| {
                if remove_source {
                    store.delete(&project, &receipt.before.key, receipt.before.revision)?;
                } else {
                    store.update(
                        &project,
                        &receipt.before.key,
                        receipt.before.revision,
                        receipt.before.scope.clone(),
                        receipt.before.application,
                        "External".into(),
                        "changed".into(),
                    )?;
                }
                Ok(())
            })
            .unwrap();
        assert!(controller.recover_transfers(&project).is_err());
        assert!(controller.transfer_path(&project).unwrap().exists());
        assert!(
            !controller
                .global_snapshot()
                .unwrap()
                .records()
                .iter()
                .any(|record| record.key == receipt.after.key)
        );
    }
}

#[test]
fn typed_recovery_failure_uses_the_changed_partition_scope() {
    for global_source in [false, true] {
        let (_directory, controller, project, _) = fixture();
        let receipt = planned(&controller, &project, global_source);
        publish_intent(&controller, &project, &receipt);
        controller
            .update_partition(&project, &receipt.before.scope, |store| {
                store
                    .update(
                        &project,
                        &receipt.before.key,
                        receipt.before.revision,
                        receipt.before.scope.clone(),
                        receipt.before.application,
                        "External".into(),
                        "changed".into(),
                    )
                    .map(|_| ())
                    .map_err(sdable_core::error::ErrorInput::from)
            })
            .unwrap();
        let failure = controller
            .recover_transfer_typed(&project, None)
            .unwrap_err();
        assert_eq!(failure.scope, transfer_scope(&receipt.before.scope));
    }
}

#[test]
fn completed_tail_cleanup_does_not_replay_over_a_later_edit() {
    let (_directory, controller, project, _) = fixture();
    let mut receipt = planned(&controller, &project, false);
    publish_intent(&controller, &project, &receipt);
    controller
        .update_partition(&project, &receipt.after.scope, |store| {
            (store.compare_exchange_record(None, Some(&receipt.after)))
                .map_err(sdable_core::error::ErrorInput::message)
        })
        .unwrap();
    controller
        .update_partition(&project, &receipt.before.scope, |store| {
            (store.compare_exchange_record(Some(&receipt.before), None))
                .map_err(sdable_core::error::ErrorInput::message)
        })
        .unwrap();
    receipt.applied = true;
    write_json(
        &controller.transfer_path(&project).unwrap(),
        &receipt,
        false,
    )
    .unwrap();
    remove_durable(&controller.pointer_path()).unwrap();
    let later = controller
        .update_partition(&project, &receipt.after.scope, |store| {
            (store.update(
                &project,
                &receipt.after.key,
                receipt.after.revision,
                receipt.after.scope.clone(),
                receipt.after.application,
                "Later".into(),
                "later content".into(),
            ))
            .map_err(sdable_core::error::ErrorInput::from)
        })
        .unwrap();
    controller.recover_transfers(&project).unwrap();
    assert_eq!(
        controller
            .snapshot(&project)
            .unwrap()
            .records()
            .iter()
            .find(|record| record.key == later.key),
        Some(&later)
    );
}
