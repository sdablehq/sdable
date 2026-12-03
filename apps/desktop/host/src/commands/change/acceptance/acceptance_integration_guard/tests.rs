#![cfg(test)]
use super::*;
use crate::commands::acceptance_preflight::tests::QualificationFixture;
use crate::commands::definition_materials::test_git;
use sdable_core::acceptance::{
    AcceptIntegrationBasis, AcceptProgress, AcceptStep, AcceptStepState,
};
use sdable_core::authority::ReceiptState;

fn git(path: &std::path::Path, args: &[&str]) {
    let output = std::process::Command::new("git")
        .arg("-C")
        .arg(path)
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn session_only_recovery_requires_original_commit_after_workspace_removal() {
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
    let workspace =
        crate::commands::verified_change_workspace(&test_git(), &f.source, &change).unwrap();
    let parent = test_git().resolve_ref(&f.source, "HEAD").unwrap();
    let tree = test_git().resolve_ref(&f.source, "HEAD^{tree}").unwrap();
    let message = f.presented.final_commit_message.as_deref().unwrap();
    let commit = test_git()
        .commit_accept_tree(&f.source, &tree, &parent, message)
        .unwrap();
    let integration = AcceptIntegrationBasis {
        definition_digest: "fixture".into(),
        destination_ref: "main".into(),
        destination_parent: parent.clone(),
        final_tree: tree,
        preparation_id: "accepted".into(),
        current_spec_paths: vec![],
        original_workspace_cleanup: None,
    };
    let description = super::super::acceptance_commit_effect::prepared_description(
        "plan",
        &commit,
        &integration,
        message,
    )
    .unwrap();
    let progress = f
        .controller
        .update_authority(&f.project, &f.change, &[], &[], |authority| {
            let lease = authority.acquire_writer_lease(&f.project, "postcondition-test")?;
            let mut progress = AcceptProgress::new(
                f.project.clone(),
                f.change.clone(),
                change.revision,
                "plan".into(),
            );
            let mut presented = f.presented.clone();
            presented.integration = Some(integration.clone());
            progress.presented_basis = Some(presented);
            for step in &mut progress.steps {
                if step.step == AcceptStep::ArchiveOpenSpec {
                    step.state = AcceptStepState::Skipped;
                    continue;
                }
                let desc = if step.step == AcceptStep::CommitWorktree {
                    description.clone()
                } else {
                    format!("fixture {:?}", step.step)
                };
                let receipt = authority.prepare_change_effect(
                    format!("fixture:{:?}", step.step).into(),
                    &lease,
                    &f.change,
                    desc,
                )?;
                step.receipt_id = Some(receipt.id.clone());
                if matches!(
                    step.step,
                    AcceptStep::CommitWorktree
                        | AcceptStep::FastForwardDestination
                        | AcceptStep::CleanupWorktree
                ) {
                    let result = if step.step == AcceptStep::CleanupWorktree {
                        "removed".to_string()
                    } else {
                        commit.clone()
                    };
                    authority.settle_change_effect(
                        &receipt.id,
                        &lease,
                        &f.change,
                        ReceiptState::Settled,
                        Some(result.clone()),
                    )?;
                    step.state = AcceptStepState::Completed;
                    step.result = Some(result);
                }
            }
            authority.set_accept_progress(progress.clone())?;
            authority.release_writer_lease(&lease)?;
            Ok(progress)
        })
        .unwrap();
    assert!(progress.integration_effects_complete());
    assert!(!progress.external_effects_complete());
    git(&f.source, &["merge", "--ff-only", &commit]);
    test_git()
        .remove_temporary_workspace(&f.source, &workspace.id, workspace.head.as_deref().unwrap())
        .unwrap();
    assert!(!workspace.path.exists());
    let good =
        verify_recovery_postcondition(&f.controller, &test_git(), &f.source, &progress, "main");
    std::fs::create_dir_all(&workspace.path).unwrap();
    assert!(
        verify_recovery_postcondition(&f.controller, &test_git(), &f.source, &progress, "main")
            .is_err(),
        "a recreated Workspace must not be treated as already cleaned"
    );
    std::fs::remove_dir(&workspace.path).unwrap();
    let mut contradictory = progress.clone();
    contradictory
        .step_mut(AcceptStep::FastForwardDestination)
        .unwrap()
        .receipt_id = contradictory
        .step(AcceptStep::CommitWorktree)
        .unwrap()
        .receipt_id
        .clone();
    assert!(
        verify_recovery_postcondition(
            &f.controller,
            &test_git(),
            &f.source,
            &contradictory,
            "main"
        )
        .is_err(),
        "a commit receipt cannot substitute for the integration receipt"
    );
    git(&f.source, &["reset", "--hard", &parent]);
    let bad =
        verify_recovery_postcondition(&f.controller, &test_git(), &f.source, &progress, "main");
    assert!(good.is_ok(), "original target must allow closing: {good:?}");
    assert!(bad.is_err(), "reset target must not authorize closing");
    let after = f
        .controller
        .authority
        .read_owned(&f.project, |authority| {
            authority
                .accept_progress(&f.change)
                .map_err(ErrorInput::from)
        })
        .unwrap()
        .unwrap();
    assert_eq!(after, progress);
    assert!(!after.done);
}
