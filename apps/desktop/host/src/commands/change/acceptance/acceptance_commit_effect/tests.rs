#![cfg(test)]
use super::super::acceptance_preflight::tests::QualificationFixture;
use super::super::definition_materials::test_git;
use super::*;

#[test]
fn failed_effect_retry_preserves_old_receipt_and_exact_commit_basis() {
    let f = QualificationFixture::new();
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
    let parent = test_git().resolve_ref(&f.source, "HEAD").unwrap();
    let basis = test_git()
        .prepare_accept_commit_effect(&workspace.path, &parent, "feat: 内容\n\n正文\n")
        .unwrap();
    let description = |command: &str| {
        format!(
            "{PREFIX}{}",
            serde_json::to_string(&ReceiptBasis {
                command: command.into(),
                basis: basis.clone()
            })
            .unwrap()
        )
    };
    let first_desc = description("original");
    let retry_desc = description("retry");
    assert_eq!(decode(&first_desc).unwrap(), decode(&retry_desc).unwrap());
    f.controller
        .update_authority(&f.project, &f.change, &[], &[], |authority| {
            let lease = authority.acquire_writer_lease(&f.project, "receipt-fixture")?;
            let first = authority.prepare_change_effect(
                "effect:first".to_string().into(),
                &lease,
                &f.change,
                first_desc.clone(),
            )?;
            authority.settle_change_effect(
                &first.id,
                &lease,
                &f.change,
                sdable_core::authority::ReceiptState::Failed,
                Some("response lost".into()),
            )?;
            let retry = authority.prepare_change_effect(
                "effect:retry".to_string().into(),
                &lease,
                &f.change,
                retry_desc.clone(),
            )?;
            assert_ne!(first.id, retry.id);
            let old = authority.effect_receipt(&first.id).unwrap();
            assert_eq!(old.state, sdable_core::authority::ReceiptState::Failed);
            assert_eq!(old.description, first_desc);
            assert_eq!(decode(&retry.description).unwrap(), basis);
            authority.release_writer_lease(&lease)?;
            Ok(())
        })
        .unwrap();
}
#[test]
fn persisted_receipt_recovers_original_git_object_after_reopen() {
    let f = QualificationFixture::new();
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
    std::fs::write(workspace.path.join("recovery.txt"), "accepted").unwrap();
    let parent = test_git().resolve_ref(&f.source, "HEAD").unwrap();
    let lease = f
        .controller
        .update_authority(&f.project, &f.change, &[], &[], |authority| {
            let lease = authority.acquire_writer_lease(&f.project, "original")?;
            let mut progress = sdable_core::acceptance::AcceptProgress::new(
                f.project.clone(),
                f.change.clone(),
                change.revision,
                "plan".into(),
            );
            progress.presented_basis = Some(f.presented.clone());
            authority.set_accept_progress(progress)?;
            Ok(lease)
        })
        .unwrap();
    let message = f.presented.final_commit_message.as_deref().unwrap();
    let basis = prepare_in_controller(
        &f.controller,
        &test_git(),
        &lease,
        &f.change,
        &workspace.path,
        &parent,
        message,
        "plan",
    )
    .unwrap();
    f.controller
        .update_authority(&f.project, &f.change, &[], &[], |authority| {
            let mut progress = authority.accept_progress(&f.change).unwrap();
            progress.step_mut(AcceptStep::CommitWorktree).unwrap().state = AcceptStepState::Active;
            authority.set_accept_progress(progress)?;
            Ok(())
        })
        .unwrap();
    let original = test_git()
        .apply_accept_commit_effect(&workspace.path, &basis)
        .unwrap();
    f.controller
        .update_authority(&f.project, &f.change, &[], &[], |authority| {
            authority.release_writer_lease(&lease)?;
            Ok(())
        })
        .unwrap();
    let resources = f.controller.image_resources(&f.project).unwrap();
    f.controller.remove(&f.project).unwrap();
    let reopened = sdable_core::authority_storage::AuthorityRepository::open_project(
        &f._root.path().join("authority.sqlite3"),
        &f.project,
    )
    .unwrap();
    f.controller
        .register(f.project.clone(), reopened, resources)
        .unwrap();
    let retry_lease = f
        .controller
        .update_authority(&f.project, &f.change, &[], &[], |authority| {
            Ok(authority.acquire_writer_lease(&f.project, "retry")?)
        })
        .unwrap();
    let recovered = prepare_in_controller(
        &f.controller,
        &test_git(),
        &retry_lease,
        &f.change,
        &workspace.path,
        &parent,
        message,
        "retry",
    )
    .unwrap();
    assert_eq!(recovered, basis);
    assert_eq!(
        test_git()
            .apply_accept_commit_effect(&workspace.path, &recovered)
            .unwrap(),
        original
    );
    assert_eq!(
        test_git().resolve_ref(&workspace.path, "HEAD").unwrap(),
        original
    );
    let progress = f
        .controller
        .authority
        .read_owned(&f.project, |authority| {
            authority
                .accept_progress(&f.change)
                .map_err(ErrorInput::from)
        })
        .unwrap()
        .unwrap();
    require_known_started_commit(&f.controller, &test_git(), &progress, &workspace.path).unwrap();
    let reset = std::process::Command::new("git")
        .arg("-C")
        .arg(&workspace.path)
        .args(["reset", "--hard", &basis.previous_head])
        .output()
        .unwrap();
    assert!(reset.status.success());
    assert!(
        require_known_started_commit(&f.controller, &test_git(), &progress, &workspace.path)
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
        progress
    );
}
#[test]
fn target_write_readback_settles_only_the_original_recorded_commit() {
    for applied in [false, true] {
        let f = QualificationFixture::new();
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
        std::fs::write(workspace.path.join("integrated.txt"), "accepted").unwrap();
        let parent = test_git().resolve_ref(&f.source, "HEAD").unwrap();
        let lease = f
            .controller
            .update_authority(&f.project, &f.change, &[], &[], |authority| {
                let lease = authority.acquire_writer_lease(&f.project, "target-original")?;
                let mut progress = sdable_core::acceptance::AcceptProgress::new(
                    f.project.clone(),
                    f.change.clone(),
                    change.revision,
                    "target-plan".into(),
                );
                progress.presented_basis = Some(f.presented.clone());
                authority.set_accept_progress(progress)?;
                Ok(lease)
            })
            .unwrap();
        let message = f.presented.final_commit_message.as_deref().unwrap();
        let basis = prepare_in_controller(
            &f.controller,
            &test_git(),
            &lease,
            &f.change,
            &workspace.path,
            &parent,
            message,
            "target-plan",
        )
        .unwrap();
        let original = test_git()
            .apply_accept_commit_effect(&workspace.path, &basis)
            .unwrap();
        f.controller
            .update_authority(&f.project, &f.change, &[], &[], |authority| {
                let mut progress = authority.accept_progress(&f.change).unwrap();
                let commit = progress.step_mut(AcceptStep::CommitWorktree).unwrap();
                let id = commit.receipt_id.clone().unwrap();
                authority.settle_change_effect(
                    &id,
                    &lease,
                    &f.change,
                    sdable_core::authority::ReceiptState::Settled,
                    Some(original.clone()),
                )?;
                commit.state = AcceptStepState::Completed;
                commit.result = Some(original.clone());
                let receipt = authority.prepare_change_effect(
                    "target:ff".to_string().into(),
                    &lease,
                    &f.change,
                    "target original".into(),
                )?;
                let target = progress
                    .step_mut(AcceptStep::FastForwardDestination)
                    .unwrap();
                target.receipt_id = Some(receipt.id);
                target.state = AcceptStepState::Active;
                authority.set_accept_progress(progress)?;
                authority.release_writer_lease(&lease)?;
                Ok(())
            })
            .unwrap();
        if applied {
            super::super::acceptance_integration_guard::fast_forward_accept_target(
                &test_git(),
                &f.source,
                &workspace.branch,
                "main",
                &parent,
                &original,
            )
            .unwrap();
        }
        let progress = f
            .controller
            .authority
            .read_owned(&f.project, |authority| {
                authority
                    .accept_progress(&f.change)
                    .map_err(ErrorInput::from)
            })
            .unwrap()
            .unwrap();
        let settled = reconcile_target_in_controller(
            &f.controller,
            &test_git(),
            &progress,
            &f.source,
            "main",
            "target-retry",
        );
        if applied {
            let settled = settled.unwrap().unwrap();
            let target = settled.step(AcceptStep::FastForwardDestination).unwrap();
            assert_eq!(target.state, AcceptStepState::Completed);
            assert_eq!(target.result.as_deref(), Some(original.as_str()));
            assert_eq!(test_git().resolve_ref(&f.source, "HEAD").unwrap(), original);
        } else {
            assert!(settled.is_err());
            let saved = f
                .controller
                .authority
                .read_owned(&f.project, |authority| {
                    authority
                        .accept_progress(&f.change)
                        .map_err(ErrorInput::from)
                })
                .unwrap()
                .unwrap();
            assert_eq!(saved, progress);
            assert_eq!(test_git().resolve_ref(&f.source, "HEAD").unwrap(), parent);
        }
    }
}
#[test]
fn prepared_receipt_binds_original_oid_and_full_message() {
    let f = QualificationFixture::new();
    let change = f
        .controller
        .authority
        .read_owned(&f.project, |authority| {
            authority
                .change(&f.project, &f.change)
                .map_err(ErrorInput::from)
        })
        .unwrap();
    let parent = test_git().resolve_ref(&f.source, "HEAD").unwrap();
    let tree = test_git().resolve_ref(&f.source, "HEAD^{tree}").unwrap();
    let message = f.presented.final_commit_message.as_deref().unwrap();
    let commit = test_git()
        .commit_accept_tree(&f.source, &tree, &parent, message)
        .unwrap();
    let basis = sdable_core::acceptance::AcceptIntegrationBasis {
        definition_digest: "fixture".into(),
        destination_ref: "main".into(),
        destination_parent: parent,
        final_tree: tree,
        preparation_id: "accept-fixture".into(),
        current_spec_paths: vec![],
        original_workspace_cleanup: None,
    };
    let description = prepared_description("plan", &commit, &basis, message).unwrap();
    f.controller
        .update_authority(&f.project, &f.change, &[], &[], |authority| {
            let lease = authority.acquire_writer_lease(&f.project, "prepared-fixture")?;
            let receipt = authority.prepare_change_effect(
                "prepared:commit".to_string().into(),
                &lease,
                &f.change,
                description.clone(),
            )?;
            let mut progress = sdable_core::acceptance::AcceptProgress::new(
                f.project.clone(),
                f.change.clone(),
                change.revision,
                "prepared-plan".into(),
            );
            let mut presented = f.presented.clone();
            presented.integration = Some(basis.clone());
            progress.presented_basis = Some(presented);
            progress
                .step_mut(AcceptStep::CommitWorktree)
                .unwrap()
                .receipt_id = Some(receipt.id);
            authority.set_accept_progress(progress)?;
            authority.release_writer_lease(&lease)?;
            Ok(())
        })
        .unwrap();
    let progress = f
        .controller
        .authority
        .read_owned(&f.project, |authority| {
            authority
                .accept_progress(&f.change)
                .map_err(ErrorInput::from)
        })
        .unwrap()
        .unwrap();
    assert_eq!(
        prepared_original_commit(&f.controller, &progress, &basis).unwrap(),
        commit
    );
    let mut mismatched = basis.clone();
    mismatched.final_tree = "wrong".into();
    assert!(
        prepared_original_commit(
            &f.controller,
            &progress,
            &mismatched
        )
        .is_err()
    );
}
