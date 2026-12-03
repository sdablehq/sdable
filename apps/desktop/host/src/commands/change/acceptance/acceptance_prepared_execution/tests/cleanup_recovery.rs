#![cfg(test)]
use super::*;
use sdable_core::authority::{ReceiptState, Stage};

#[test]
fn cleanup_and_finalization_continue_the_original_integrated_plan() {
    let (f, basis, commit) = unknown_integration_fixture("applied");
    let change = f
        .controller
        .authority
        .read_owned(&f.project, |authority| {
            authority
                .change(&f.project, &f.change)
                .map_err(ErrorInput::from)
        })
        .unwrap();
    let workspace =
        crate::commands::verified_change_workspace(&test_git(), &f.source, &change).unwrap();
    let lease = {
        f.controller
            .authority
            .write_owned(&f.project, |authority| {
        let mut tx = authority
            .begin_change(&f.project, &f.change, &[], &[])
            .unwrap();
        let lease = tx
            .acquire_writer_lease(&f.project, "fixture-recovery")
            .unwrap();
        for (step, value, state) in [
            (
                AcceptStep::FastForwardDestination,
                commit.clone(),
                ReceiptState::Settled,
            ),
            (
                AcceptStep::StopChangeSessions,
                "closed".into(),
                ReceiptState::Settled,
            ),
            (
                AcceptStep::CleanupWorktree,
                "injected cleanup failure".into(),
                ReceiptState::Failed,
            ),
        ] {
            super::super::super::acceptance_steps::settle_accept_step_in_transaction(
                &mut tx,
                &lease,
                &f.change,
                step,
                state,
                Some(value.clone()),
                (state == ReceiptState::Failed).then_some(value),
            )
            .unwrap();
        }
        tx.commit().unwrap();
        Ok::<_, ErrorInput>(lease)
            })
            .unwrap()
    };
    let before = f
        .controller
        .authority
        .read_owned(&f.project, |authority| {
            authority
                .accept_progress(&f.change)
                .map_err(ErrorInput::from)
        })
        .unwrap()
        .unwrap();
    let previous_cleanup = before
        .step(AcceptStep::CleanupWorktree)
        .unwrap()
        .receipt_id
        .clone()
        .unwrap();
    let original_receipts: Vec<_> = [
        AcceptStep::ArchiveOpenSpec,
        AcceptStep::CommitWorktree,
        AcceptStep::FastForwardDestination,
    ]
    .into_iter()
    .map(|s| before.step(s).unwrap().clone())
    .collect();
    let persisted_receipts: Vec<_> = f
        .controller
        .authority
        .read_owned(&f.project, |authority| {
            Ok(original_receipts
                .iter()
                .map(|step| {
                    authority
                        .effect_receipt(step.receipt_id.as_ref().unwrap())
                        .unwrap()
                        .unwrap()
                })
                .chain(std::iter::once(
                    authority
                        .effect_receipt(&previous_cleanup)
                        .unwrap()
                        .unwrap(),
                ))
                .collect())
        })
        .unwrap();
    let head = test_git().resolve_ref(&f.source, "HEAD").unwrap();
    assert_eq!(head, commit);
    super::super::super::acceptance_integration_guard::verify_recovery_postcondition(
        &f.controller,
        &test_git(),
        &f.source,
        &before,
        "main",
    )
    .unwrap();
    let original_cleanup_basis = sdable_core::git_material::WorkspaceCleanupBasis {
        workspace_id: workspace.id.clone(),
        common_directory: workspace.common_dir.clone(),
        commit: workspace.head.clone().unwrap(),
    };
    let mut wrong = original_cleanup_basis.clone();
    wrong.commit = commit.clone();
    assert_ne!(wrong.commit, original_cleanup_basis.commit);
    assert!(
        super::super::super::acceptance_closing::observe_cleanup_target(
            &test_git(),
            &f.source,
            &wrong
        )
        .is_err()
    );
    assert_eq!(
        f.controller
            .authority
            .read_owned(&f.project, |authority| {
                authority
                    .accept_progress(&f.change)
                    .map_err(ErrorInput::from)
            })
            .unwrap()
            .unwrap(),
        before
    );
    std::fs::remove_dir_all(&workspace.path).unwrap();
    assert!(!workspace.path.exists());
    assert!(workspace.git_dir.exists());
    assert!(
        super::super::super::acceptance_closing::observe_cleanup_target(
            &test_git(),
            &f.source,
            &wrong,
        )
        .is_err()
    );
    assert_eq!(
        f.controller
            .authority
            .read_owned(&f.project, |authority| {
                authority
                    .accept_progress(&f.change)
                    .map_err(ErrorInput::from)
            })
            .unwrap()
            .unwrap(),
        before
    );
    assert!(workspace.git_dir.exists());
    super::super::super::acceptance_closing::observe_cleanup_target(
        &test_git(),
        &f.source,
        &original_cleanup_basis,
    )
    .unwrap();
    super::super::super::acceptance_closing::observe_cleanup_target(
        &test_git(),
        &f.source,
        &sdable_core::git_material::WorkspaceCleanupBasis {
            workspace_id: basis.preparation_id.clone(),
            common_directory: workspace.common_dir.clone(),
            commit: commit.clone(),
        },
    )
    .unwrap();
    super::super::super::acceptance_effects::retry_failed_accept_steps_in_controller(
        &f.controller,
        &lease,
        &f.change,
        "cleanup-recovery",
    )
    .unwrap();
    test_git()
        .remove_temporary_workspace(&f.source, &workspace.id, workspace.head.as_deref().unwrap())
        .unwrap();
    test_git()
        .remove_temporary_workspace(&f.source, &basis.preparation_id, &commit)
        .unwrap();
    for cleanup in [
        sdable_core::git_material::WorkspaceCleanupBasis {
            workspace_id: workspace.id.clone(),
            common_directory: workspace.common_dir.clone(),
            commit: workspace.head.clone().unwrap(),
        },
        sdable_core::git_material::WorkspaceCleanupBasis {
            workspace_id: basis.preparation_id.clone(),
            common_directory: workspace.common_dir.clone(),
            commit: commit.clone(),
        },
    ] {
        test_git()
            .verify_workspace_removed_with_basis(&f.source, &cleanup)
            .unwrap();
    }
    {
        f.controller
            .authority
            .write_owned(&f.project, |authority| {
                let mut tx = authority
                    .begin_change(&f.project, &f.change, &[], &[])
                    .unwrap();
                super::super::super::acceptance_steps::settle_accept_step_in_transaction(
                    &mut tx,
                    &lease,
                    &f.change,
                    AcceptStep::CleanupWorktree,
                    ReceiptState::Settled,
                    Some(workspace.path.to_string_lossy().into_owned()),
                    None,
                )
                .unwrap();
                tx.commit().unwrap();
                Ok::<(), ErrorInput>(())
            })
            .unwrap();
    }
    let guide_path = f._root.path().join("cleanup-guide.sqlite3");
    crate::control_plane::create_test_project_file(
        &guide_path,
        &f.project,
        sdable_core::guide::GuideStore::default(),
    );
    let guide = crate::control_plane::guide::GuideController::new();
    guide.register(&f.project, guide_path).unwrap();
    let done = f
        .controller
        .finalize_accept(&guide, &f.project, &f.change, &lease)
        .unwrap();
    assert!(done.done);
    assert_eq!(done.command_id, before.command_id);
    assert_eq!(done.presented_basis, before.presented_basis);
    for original in persisted_receipts {
        assert_eq!(
            f.controller
                .authority
                .read_owned(&f.project, |authority| {
                    authority
                        .effect_receipt(&original.id)
                        .map_err(ErrorInput::from)
                })
                .unwrap(),
            Some(original)
        );
    }
    for (step, original) in [
        AcceptStep::ArchiveOpenSpec,
        AcceptStep::CommitWorktree,
        AcceptStep::FastForwardDestination,
    ]
    .into_iter()
    .zip(original_receipts)
    {
        assert_eq!(done.step(step).unwrap(), &original);
    }
    assert_eq!(
        f.controller
            .authority
            .read_owned(&f.project, |authority| {
                authority
                    .effect_receipt(&previous_cleanup)
                    .map_err(ErrorInput::from)
            })
            .unwrap()
            .unwrap()
            .state,
        ReceiptState::Failed
    );
    assert_eq!(
        f.controller
            .authority
            .read_owned(&f.project, |authority| {
                authority
                    .change(&f.project, &f.change)
                    .map_err(ErrorInput::from)
            })
            .unwrap()
            .stage,
        Stage::Done
    );
    assert!(!workspace.path.exists());
    assert_eq!(test_git().resolve_ref(&f.source, "HEAD").unwrap(), head);
}

#[test]
fn deletion_observes_issued_target_and_preserves_unknown_result() {
    use sdable_core::authority::cleanup::CleanupKind;
    for mode in ["descendant", "advanced", "refused", "stopped"] {
        let (f, basis, commit) = unknown_integration_fixture(&format!("deletion-{mode}"));
        let change = f
            .controller
            .authority
            .read_owned(&f.project, |repo| {
                repo.change(&f.project, &f.change).map_err(ErrorInput::from)
            })
            .unwrap();
        f.controller
            .update_authority(&f.project, &f.change, &[], &[], |next| {
                next.begin_cleanup(&f.project, &f.change, change.revision, CleanupKind::Delete)
                    .map_err(ErrorInput::from)
            })
            .unwrap();
        if matches!(mode, "refused" | "stopped") {
            let git = if mode == "stopped" {
                test_git().with_executor(std::sync::Arc::new(
                    super::super::super::acceptance_execution::StopAtMerge,
                ))
            } else {
                fs::write(f.source.join("local-edit"), "keep").unwrap();
                test_git()
            };
            let error =
                super::super::super::acceptance_integration_guard::fast_forward_accept_target(
                    &git,
                    &f.source,
                    &crate::git::workspace_branch(&basis.preparation_id).unwrap(),
                    &basis.destination_ref,
                    &basis.destination_parent,
                    &commit,
                )
                .unwrap_err();
            let (failure, detail) =
                super::super::super::acceptance_effects::step_failure_detail(error).unwrap();
            let message = failure.0.technical_detail;
            f.controller
                .update_authority(&f.project, &f.change, &[], &[], |next| {
                    let lease = next.acquire_writer_lease(&f.project, "accept-receipt-owner")?;
                    next.settle_accept_step(
                        &f.change,
                        &lease,
                        AcceptStep::FastForwardDestination,
                        ReceiptState::Failed,
                        Some(message.clone()),
                        Some(message),
                        Some(detail),
                    )?;
                    next.release_writer_lease(&lease)?;
                    Ok(())
                })
                .unwrap();
        }
        let resources = f.controller.image_resources(&f.project).unwrap();
        f.controller.remove(&f.project).unwrap();
        let repo = sdable_core::authority_storage::AuthorityRepository::open_project(
            &f._root.path().join("authority.sqlite3"),
            &f.project,
        )
        .unwrap();
        f.controller
            .register(f.project.clone(), repo, resources)
            .unwrap();
        if mode == "descendant" {
            git(
                &f.source,
                &[
                    "checkout",
                    "-b",
                    "other-checkout",
                    &basis.destination_parent,
                ],
            );
            fs::write(f.source.join("local-edit"), "keep").unwrap();
        }
        let head = test_git().resolve_ref(&f.source, "HEAD").unwrap();
        let preparations = std::sync::Mutex::default();
        let result = super::super::super::acceptance_execution::settle_for_deletion(
            &f.controller,
            &test_git(),
            &f.project,
            &change,
            &f.source,
            &preparations,
        );
        assert_eq!(result.is_ok(), mode != "advanced", "{result:?}");
        let cleanup = sdable_core::git_material::WorkspaceCleanupBasis {
            workspace_id: basis.preparation_id.clone(),
            common_directory: basis
                .original_workspace_cleanup
                .as_ref()
                .unwrap()
                .common_directory
                .clone(),
            commit,
        };
        assert_eq!(
            test_git()
                .verify_workspace_removed_with_basis(&f.source, &cleanup)
                .is_ok(),
            mode != "advanced"
        );
        if result.is_ok() {
            super::super::super::acceptance_execution::settle_for_deletion(
                &f.controller,
                &test_git(),
                &f.project,
                &change,
                &f.source,
                &preparations,
            )
            .unwrap();
        }
        assert_eq!(test_git().resolve_ref(&f.source, "HEAD").unwrap(), head);
        if mode == "descendant" {
            let settled = f
                .controller
                .authority
                .read_owned(&f.project, |repo| repo.accept_progress(&f.change))
                .unwrap()
                .unwrap();
            assert_eq!(
                settled
                    .step(AcceptStep::FastForwardDestination)
                    .unwrap()
                    .state,
                AcceptStepState::Completed
            );
            assert_eq!(
                fs::read_to_string(f.source.join("local-edit")).unwrap(),
                "keep"
            );
        }
        if mode == "advanced" {
            f.controller
                .authority
                .read_owned(&f.project, |repo| {
                    assert!(repo.accept_progress(&f.change)?.is_some());
                    assert_eq!(
                        repo.pending_change_cleanups(&f.project)?,
                        vec![f.change.clone()]
                    );
                    Ok(())
                })
                .unwrap();
        }
    }
}
