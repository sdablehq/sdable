#![cfg(test)]
use super::*;
use crate::commands::definition_materials::test_git;
use std::{fs, path::Path, process::Command};
mod cleanup_recovery;
fn git(path: &Path, args: &[&str]) {
    let result = Command::new("git")
        .arg("-C")
        .arg(path)
        .args(args)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}
#[test]
fn prepared_target_checks_reject_drift_dirty_and_wrong_branch_without_writing() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path();
    git(path, &["init", "-b", "main"]);
    fs::write(path.join("material"), "base").unwrap();
    git(path, &["add", "."]);
    git(
        path,
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
            "commit",
            "-m",
            "base",
        ],
    );
    let head = test_git().resolve_ref(path, "HEAD").unwrap();
    let basis = AcceptIntegrationBasis {
        definition_digest: "definition".into(),
        destination_ref: "main".into(),
        destination_parent: head.clone(),
        final_tree: "unused".into(),
        preparation_id: "accept-test".into(),
        current_spec_paths: vec![],
        original_workspace_cleanup: None,
    };
    verify_target(&test_git(), path, &basis).unwrap();
    fs::write(path.join("dirty"), "preserve").unwrap();
    assert!(verify_target(&test_git(), path, &basis).is_err());
    assert_eq!(fs::read_to_string(path.join("dirty")).unwrap(), "preserve");
    fs::remove_file(path.join("dirty")).unwrap();
    git(path, &["checkout", "-b", "other"]);
    assert!(verify_target(&test_git(), path, &basis).is_err());
    git(path, &["checkout", "main"]);
    let mut changed = basis;
    changed.destination_parent = "different".into();
    assert!(verify_target(&test_git(), path, &changed).is_err());
    assert_eq!(test_git().resolve_ref(path, "HEAD").unwrap(), head);
}

#[test]
fn integrated_target_readback_allows_descendants_and_rejects_dirty_or_unrelated_history() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path();
    git(path, &["init", "-b", "main"]);
    fs::write(path.join("material"), "accepted A").unwrap();
    git(path, &["add", "."]);
    git(
        path,
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
            "commit",
            "-m",
            "Accept A",
        ],
    );
    let accepted_a = test_git().resolve_ref(path, "HEAD").unwrap();
    fs::write(path.join("material"), "accepted B").unwrap();
    git(path, &["add", "."]);
    git(
        path,
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
            "commit",
            "-m",
            "Accept B",
        ],
    );
    let accepted_b = test_git().resolve_ref(path, "HEAD").unwrap();
    super::super::acceptance_integration_guard::verify_integrated_target(
        &test_git(),
        path,
        "main",
        &accepted_a,
    )
    .unwrap();
    assert_eq!(test_git().resolve_ref(path, "HEAD").unwrap(), accepted_b);
    fs::write(path.join("uncommitted"), "preserve actual dirty target").unwrap();
    assert!(
        super::super::acceptance_integration_guard::verify_integrated_target(
            &test_git(),
            path,
            "main",
            &accepted_a
        )
        .is_err()
    );
    fs::remove_file(path.join("uncommitted")).unwrap();
    git(path, &["checkout", "--orphan", "replacement"]);
    git(path, &["add", "."]);
    git(
        path,
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
            "commit",
            "-m",
            "unrelated replacement",
        ],
    );
    assert!(
        super::super::acceptance_integration_guard::verify_integrated_target(
            &test_git(),
            path,
            "replacement",
            &accepted_a
        )
        .is_err()
    );
}

fn read_commit_raw(source: &std::path::Path, commit: &str) -> Vec<u8> {
    let output = std::process::Command::new("git")
        .arg("-C")
        .arg(source)
        .args(["cat-file", "commit", commit])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "git cat-file failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(!output.stdout.is_empty());
    output.stdout
}

fn unknown_integration_fixture(
    mode: &str,
) -> (
    super::super::acceptance_preflight::tests::QualificationFixture,
    AcceptIntegrationBasis,
    String,
) {
    use super::super::acceptance_preflight::tests::QualificationFixture;
    use sdable_core::authority::{CommandId, ReceiptState};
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
    let deletion = mode.starts_with("deletion-");
    let mode = mode.strip_prefix("deletion-").unwrap_or(mode);
    let missing_oid = mode == "unsettled-legacy";
    let legacy = mode == "descendant-legacy" || missing_oid;
    let message = if legacy {
        format!(
            "chore: Qualification\n\nSDable-Accept: {}",
            change.open_spec_change_name.as_deref().unwrap()
        )
    } else {
        f.presented.final_commit_message.clone().unwrap()
    };
    let commit = if legacy {
        let output = std::process::Command::new("git")
            .arg("-C")
            .arg(&f.source)
            .env("GIT_AUTHOR_NAME", "SDable")
            .env("GIT_AUTHOR_EMAIL", "sdable@local")
            .env("GIT_COMMITTER_NAME", "SDable")
            .env("GIT_COMMITTER_EMAIL", "sdable@local")
            .args(["commit-tree", &tree, "-p", &parent, "-m", &message])
            .output()
            .unwrap();
        assert!(output.status.success());
        String::from_utf8(output.stdout).unwrap().trim().to_owned()
    } else {
        test_git()
            .commit_accept_tree(&f.source, &tree, &parent, &message)
            .unwrap()
    };
    test_git()
        .allocate_ephemeral_worktree(&f.source, "accept-unknown", &commit, None)
        .unwrap();
    let basis = AcceptIntegrationBasis {
        definition_digest: super::super::acceptance_preparation::definition_digest(&change)
            .unwrap(),
        destination_ref: "main".into(),
        destination_parent: parent.clone(),
        final_tree: tree,
        preparation_id: "accept-unknown".into(),
        current_spec_paths: vec![],
        original_workspace_cleanup: deletion.then(|| {
            let original =
                crate::commands::verified_change_workspace(&test_git(), &f.source, &change)
                    .unwrap();
            sdable_core::git_material::WorkspaceCleanupBasis {
                workspace_id: original.id,
                common_directory: original.common_dir,
                commit: original.head.unwrap(),
            }
        }),
    };
    f.controller
        .update_authority(&f.project, &f.change, &[], &[], |authority| {
            let lease = authority.acquire_writer_lease(&f.project, "unknown-fixture")?;
            let mut progress = AcceptProgress::new(
                f.project.clone(),
                f.change.clone(),
                change.revision,
                "unknown-plan".into(),
            );
            let mut presented = f.presented.clone();
            presented.integration = Some(basis.clone());
            progress.presented_basis = Some(presented);
            progress.failed = true;
            for step in &mut progress.steps {
                let description = if step.step == AcceptStep::CommitWorktree && !legacy {
                    super::super::acceptance_commit_effect::prepared_description(
                        "unknown-plan",
                        &commit,
                        &basis,
                        f.presented.final_commit_message.as_deref().unwrap(),
                    )
                    .unwrap()
                } else {
                    super::super::acceptance_steps::accept_step_description(
                        &f.project,
                        &f.change,
                        change.revision,
                        "unknown-plan",
                        step.step,
                    )
                };
                let receipt = authority.prepare_change_effect(
                    CommandId::from(format!("unknown:{:?}", step.step)),
                    &lease,
                    &f.change,
                    description,
                )?;
                if !missing_oid
                    && matches!(step.step, AcceptStep::ArchiveOpenSpec | AcceptStep::CommitWorktree)
                {
                    authority.settle_change_effect(
                        &receipt.id,
                        &lease,
                        &f.change,
                        ReceiptState::Settled,
                        Some(if step.step == AcceptStep::CommitWorktree {
                            commit.clone()
                        } else {
                            basis.final_tree.clone()
                        }),
                    )?;
                    step.state = AcceptStepState::Completed;
                    step.result = Some(if step.step == AcceptStep::CommitWorktree {
                        commit.clone()
                    } else {
                        basis.final_tree.clone()
                    });
                }
                step.receipt_id = Some(receipt.id);
            }
            if !missing_oid {
                progress
                    .step_mut(AcceptStep::FastForwardDestination)
                    .unwrap()
                    .state = AcceptStepState::Active;
            }
            authority.set_accept_progress(progress)?;
            authority.release_writer_lease(&lease)?;
            Ok(())
        })
        .unwrap();
    if legacy {
        let resources = f.controller.image_resources(&f.project).unwrap();
        f.controller.remove(&f.project).unwrap();
        let path = f._root.path().join("authority.sqlite3");
        let db = rusqlite::Connection::open(&path).unwrap();
        db.execute("UPDATE change_accept_progress SET presented_basis_json = json_set(presented_basis_json, '$.finalCommitMessage', null) WHERE change_id = ?1", [f.change.as_str()]).unwrap();
        drop(db);
        let repo =
            sdable_core::authority_storage::AuthorityRepository::open_project(&path, &f.project)
                .unwrap();
        f.controller
            .register(f.project.clone(), repo, resources)
            .unwrap();
    }
    if matches!(mode, "applied" | "descendant" | "descendant-legacy") {
        let branch = crate::git::workspace_branch("accept-unknown").unwrap();
        super::super::acceptance_integration_guard::fast_forward_accept_target(
            &test_git(),
            &f.source,
            &branch,
            "main",
            &parent,
            &commit,
        )
        .unwrap();
        if mode == "descendant" || legacy {
            fs::write(f.source.join("later"), "target later").unwrap();
            git(&f.source, &["add", "."]);
            git(
                &f.source,
                &[
                    "-c",
                    "user.name=Test",
                    "-c",
                    "user.email=test@example.com",
                    "commit",
                    "-m",
                    "later",
                ],
            );
        }
    } else if mode == "advanced" {
        fs::write(f.source.join("target-advanced"), "unaccepted target bytes").unwrap();
        git(&f.source, &["add", "."]);
        git(
            &f.source,
            &[
                "-c",
                "user.name=Test",
                "-c",
                "user.email=test@example.com",
                "commit",
                "-m",
                "target advanced",
            ],
        );
    }
    (f, basis, commit)
}

#[test]
fn prepared_branch_cannot_replace_a_missing_commit_receipt_result() {
    let (f, basis, commit) = unknown_integration_fixture("unsettled-legacy");
    let snapshot = || {
        f.controller
            .authority
            .read_owned(&f.project, |authority| {
                let progress = authority.accept_progress(&f.change)?.unwrap();
                let id = progress
                    .step(AcceptStep::CommitWorktree)
                    .unwrap()
                    .receipt_id
                    .as_ref()
                    .unwrap();
                let receipt = authority.effect_receipt(id)?.unwrap();
                Ok::<_, ErrorInput>((progress, receipt))
            })
            .unwrap()
    };
    let before = snapshot();
    assert!(before.1.result.is_none());
    assert_eq!(
        prepared_commit(&test_git(), &f.source, &basis).unwrap(),
        commit
    );
    let report = f.try_read().unwrap();
    assert!(!report.eligible);
    assert!(report.checks.iter().any(|check| {
        check.id == "destinationBasis"
            && matches!(&check.state, sdable_core::checks::CheckState::Settled {
                conclusion: sdable_core::checks::CheckConclusion::Failed { error },
            } if error.message.contains("outcome is unknown"))
    }));
    assert_eq!(snapshot(), before);
    assert_eq!(
        test_git().resolve_ref(&f.source, "HEAD").unwrap(),
        basis.destination_parent
    );
}

#[test]
fn unknown_fast_forward_reads_git_and_settles_original_receipt_without_replaying() {
    use sdable_core::authority::ReceiptState;
    for mode in ["applied", "descendant", "not-applied", "reset", "advanced"] {
        let (f, basis, commit) = unknown_integration_fixture(mode);
        if mode == "reset" {
            git(&f.source, &["merge", "--ff-only", &commit]);
            git(&f.source, &["reset", "--hard", &basis.destination_parent]);
        }
        let target_before = test_git().observe(&f.source).unwrap();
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
        let receipt_id = progress
            .step(AcceptStep::FastForwardDestination)
            .unwrap()
            .receipt_id
            .clone()
            .unwrap();
        let mut settlements = 0;
        let result = reconcile_unknown_integration(
            &test_git(),
            &f.source,
            &basis,
            &progress,
            &commit,
            |state, result, error| {
                settlements += 1;
                f.controller
                    .authority
                    .write_owned(&f.project, |authority| {
                        let mut next = authority
                            .begin_change(&f.project, &f.change, &[], &[])
                            .unwrap();
                        let lease = next
                            .acquire_writer_lease(&f.project, "unknown-readback")
                            .unwrap();
                        super::super::acceptance_steps::settle_accept_step_in_transaction(
                            &mut next,
                            &lease,
                            &f.change,
                            AcceptStep::FastForwardDestination,
                            state,
                            result,
                            error,
                        )
                        .map(|_| ())
                        .map_err(ErrorInput::from)?;
                        next.release_writer_lease(&lease).unwrap();
                        next.commit().unwrap();
                        Ok(())
                    })
            },
        );
        if matches!(mode, "advanced" | "not-applied" | "reset") {
            assert!(result.is_err());
            assert_eq!(settlements, 0);
        } else {
            result.unwrap();
            assert_eq!(settlements, 1);
        }
        let receipt = f
            .controller
            .authority
            .read_owned(&f.project, |authority| {
                authority
                    .effect_receipt(&receipt_id)
                    .map_err(ErrorInput::from)
            })
            .unwrap()
            .unwrap();
        let settled_progress = f
            .controller
            .authority
            .read_owned(&f.project, |authority| {
                authority
                    .accept_progress(&f.change)
                    .map_err(ErrorInput::from)
            })
            .unwrap()
            .unwrap();
        let ff = settled_progress
            .step(AcceptStep::FastForwardDestination)
            .unwrap();
        match mode {
            "applied" | "descendant" => {
                assert_eq!(receipt.state, ReceiptState::Settled);
                assert_eq!(ff.state, AcceptStepState::Completed);
                assert_eq!(ff.result.as_deref(), Some(commit.as_str()));
            }
            _ => {
                assert_eq!(receipt.state, ReceiptState::Prepared);
                assert_eq!(ff.state, AcceptStepState::Active);
            }
        }
        assert_eq!(test_git().observe(&f.source).unwrap(), target_before);
        assert_eq!(settled_progress.presented_basis, progress.presented_basis);
    }
}

#[cfg(test)]
mod pending_operation;

#[test]
fn unknown_target_rejects_changed_preparation_ref_even_with_same_tree_and_message() {
    let (f, basis, original) = unknown_integration_fixture("not-applied");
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
    // An identical Accept request recovers the original OID. Model an
    // independent Git writer with a different committer date instead.
    let output = Command::new("git")
        .arg("-C")
        .arg(&f.source)
        .env("GIT_COMMITTER_DATE", "2001-01-01T00:00:00Z")
        .args([
            "commit-tree",
            &basis.final_tree,
            "-p",
            &basis.destination_parent,
            "-m",
            f.presented.final_commit_message.as_deref().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(output.status.success(), "{:?}", output.stderr);
    let other = String::from_utf8(output.stdout).unwrap().trim().to_owned();
    let message = |oid: &str| {
        let bytes = read_commit_raw(&f.source, oid);
        let offset = bytes.windows(2).position(|pair| pair == b"\n\n").unwrap();
        bytes[offset + 2..].to_vec()
    };
    assert_eq!(message(&original), message(&other));
    assert_ne!(other, original);
    let branch = crate::git::workspace_branch(&basis.preparation_id).unwrap();
    git(
        &f.source,
        &[
            "update-ref",
            &format!("refs/heads/{branch}"),
            &other,
            &original,
        ],
    );
    let target_before = test_git().resolve_ref(&f.source, "HEAD").unwrap();
    let mut settlements = 0;
    let result = reconcile_unknown_integration(
        &test_git(),
        &f.source,
        &basis,
        &progress,
        &original,
        |_, _, _| {
            settlements += 1;
            Ok(())
        },
    );
    assert!(result.is_err());
    assert_eq!(settlements, 0);
    assert_eq!(
        test_git().resolve_ref(&f.source, "HEAD").unwrap(),
        target_before
    );
}

#[test]
fn descendant_preflight_recovers_active_and_failed_with_target_guards() {
    use sdable_core::acceptance::AcceptPreflightOperation;
    use sdable_core::authority::ReceiptState;
    for failed in [false, true] {
        let (f, basis, commit) = unknown_integration_fixture("descendant");
        if failed {
            f.controller
                .authority
                .write_owned(&f.project, |authority| {
                    let mut tx = authority
                        .begin_change(&f.project, &f.change, &[], &[])
                        .unwrap();
                    let lease = tx
                        .acquire_writer_lease(&f.project, "failed-fixture")
                        .unwrap();
                    super::super::acceptance_steps::settle_accept_step_in_transaction(
                        &mut tx,
                        &lease,
                        &f.change,
                        AcceptStep::FastForwardDestination,
                        ReceiptState::Failed,
                        Some("write response lost".into()),
                        Some("write response lost".into()),
                    )
                    .unwrap();
                    tx.release_writer_lease(&lease).unwrap();
                    tx.commit().unwrap();
                    Ok::<(), ErrorInput>(())
                })
                .unwrap();
        }
        let before = test_git().resolve_ref(&f.source, "HEAD").unwrap();
        let raw = read_commit_raw(&f.source, &commit);
        let preflight = f.try_read().unwrap();
        assert!(
            preflight.eligible,
            "failed={failed}: {:?}",
            preflight.blockers
        );
        assert_eq!(preflight.operation, AcceptPreflightOperation::Recover);
        fs::write(f.source.join("dirty"), "x").unwrap();
        assert!(!f.try_read().unwrap().eligible);
        fs::remove_file(f.source.join("dirty")).unwrap();
        git(&f.source, &["checkout", "-b", "wrong-branch"]);
        assert!(!f.try_read().unwrap().eligible);
        git(&f.source, &["checkout", "main"]);
        crate::git::leave_clean_pending_pick(&f.source);
        assert!(!f.try_read().unwrap().eligible);
        git(&f.source, &["cherry-pick", "--quit"]);
        assert_eq!(test_git().resolve_ref(&f.source, "HEAD").unwrap(), before);
        assert_eq!(
            prepared_commit(&test_git(), &f.source, &basis).unwrap(),
            commit
        );
        assert_eq!(read_commit_raw(&f.source, &commit), raw);
    }
}

#[test]
fn failed_descendant_retries_original_receipt_for_current_and_legacy() {
    use sdable_core::authority::ReceiptState;
    for mode in ["descendant", "descendant-legacy"] {
        let (f, basis, commit) = unknown_integration_fixture(mode);
        let (lease, old_id) = {
            f.controller
                .authority
                .write_owned(&f.project, |authority| {
                    let mut tx = authority
                        .begin_change(&f.project, &f.change, &[], &[])
                        .unwrap();
                    let lease = tx
                        .acquire_writer_lease(&f.project, "integration-recovery")
                        .unwrap();
                    let progress =
                        super::super::acceptance_steps::settle_accept_step_in_transaction(
                            &mut tx,
                            &lease,
                            &f.change,
                            AcceptStep::FastForwardDestination,
                            ReceiptState::Failed,
                            Some("response lost".into()),
                            Some("response lost".into()),
                        )
                        .unwrap();
                    let old_id = progress
                        .step(AcceptStep::FastForwardDestination)
                        .unwrap()
                        .receipt_id
                        .clone()
                        .unwrap();
                    tx.commit().unwrap();
                    Ok::<_, ErrorInput>((lease, old_id))
                })
                .unwrap()
        };
        let original_progress = f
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
            super::super::acceptance_commit_effect::prepared_original_commit(
                &f.controller,
                &original_progress,
                &basis
            )
            .unwrap(),
            commit
        );
        let old = f
            .controller
            .authority
            .read_owned(&f.project, |authority| {
                authority
                    .effect_receipt(&old_id)
                    .map_err(ErrorInput::from)
            })
            .unwrap()
            .unwrap();
        let head = test_git().resolve_ref(&f.source, "HEAD").unwrap();
        let raw = || read_commit_raw(&f.source, &commit);
        let before = raw();
        test_git()
            .verify_accept_commit(
                &f.source,
                &commit,
                &basis.destination_parent,
                &basis.final_tree,
            )
            .unwrap();
        if let Some(message) = original_progress
            .presented_basis
            .as_ref()
            .unwrap()
            .final_commit_message
            .as_deref()
        {
            test_git()
                .verify_host_commit(
                    &f.source,
                    &commit,
                    &basis.final_tree,
                    &basis.destination_parent,
                    message,
                )
                .unwrap();
        } else {
            let old_message = test_git()
                .historical_accept_message(&f.source, &commit)
                .unwrap();
            let change = f
                .controller
                .authority
                .read_owned(&f.project, |authority| {
                    authority
                        .change(&f.project, &f.change)
                        .map_err(ErrorInput::from)
                })
                .unwrap();
            assert_eq!(
                old_message.trim_end(),
                format!(
                    "chore: Qualification\n\nSDable-Accept: {}",
                    change.open_spec_change_name.unwrap()
                )
            );
        }
        let possibly_applied =
            f.controller
                .authority
                .read_owned(&f.project, |authority| {
                    has_unsettled_integration(&original_progress, |id| authority.effect_receipt(id))
                })
                .unwrap();
        assert!(possibly_applied);
        super::super::acceptance_effects::retry_failed_accept_steps_in_controller(
            &f.controller,
            &lease,
            &f.change,
            "recovery-command",
        )
        .unwrap();
        finish_prepared_integration(
            &test_git(),
            &f.source,
            &basis,
            &commit,
            possibly_applied,
            |result| {
                f.controller
                    .authority
                    .write_owned(&f.project, |authority| {
                        let mut tx =
                            authority.begin_change(&f.project, &f.change, &[], &[])?;
                        super::super::acceptance_steps::settle_accept_step_in_transaction(
                            &mut tx,
                            &lease,
                            &f.change,
                            AcceptStep::FastForwardDestination,
                            ReceiptState::Settled,
                            Some(result),
                            None,
                        )?;
                        tx.commit()?;
                        Ok(())
                    })
            },
            |_| panic!("must not fast-forward"),
        )
        .unwrap();
        let (after, old_receipt, new_receipt) = f
            .controller
            .authority
            .read_owned(&f.project, |authority| {
                let after = authority.accept_progress(&f.change).unwrap().unwrap();
                let step = after.step(AcceptStep::FastForwardDestination).unwrap();
                let new_id = step.receipt_id.as_ref().unwrap();
                let old_receipt = authority.effect_receipt(&old_id).unwrap();
                let new_receipt = authority.effect_receipt(new_id).unwrap();
                Ok((after, old_receipt, new_receipt))
            })
            .unwrap();
        let step = after.step(AcceptStep::FastForwardDestination).unwrap();
        assert_eq!(step.state, AcceptStepState::Completed);
        assert_eq!(step.result.as_deref(), Some(commit.as_str()));
        let new_id = step.receipt_id.as_ref().unwrap();
        assert_ne!(*new_id, old_id);
        assert_eq!(old_receipt.unwrap(), old);
        let new_receipt = new_receipt.unwrap();
        assert_eq!(new_receipt.state, ReceiptState::Settled);
        assert_eq!(new_receipt.result.as_deref(), Some(commit.as_str()));
        assert_eq!(
            after
                .presented_basis
                .as_ref()
                .unwrap()
                .final_commit_message
                .is_none(),
            mode == "descendant-legacy"
        );
        super::super::acceptance_effects::retry_failed_accept_steps_in_controller(
            &f.controller,
            &lease,
            &f.change,
            "repeat-command",
        )
        .unwrap();
        let again = f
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
            again
                .step(AcceptStep::FastForwardDestination)
                .unwrap()
                .receipt_id
                .as_ref(),
            Some(new_id)
        );
        assert_eq!(test_git().resolve_ref(&f.source, "HEAD").unwrap(), head);
        assert_eq!(raw(), before);
        f.controller
            .update_authority(&f.project, &f.change, &[], &[], |a| {
                a.release_writer_lease(&lease)?;
                Ok(())
            })
            .unwrap();
    }
}
