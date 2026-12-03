#![cfg(test)]
use super::super::acceptance_preflight::tests::QualificationFixture;
use super::super::acceptance_preparation_material::{PreparationMaterialContext, prepare_material};
use super::*;
use crate::commands::definition_materials::test_git;
use sdable_core::acceptance::{AcceptProgress, AcceptStepState};
use std::{fs, process::Command};
fn git(path: &std::path::Path, args: &[&str]) {
    let output = Command::new("git")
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
fn owner_admission_checks_exact_identity_and_discard_protects_active_plan() {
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
    let (_, prepared) = prepare_material(
        &PreparationMaterialContext {
            executor: crate::control_plane::process::command_executor().as_ref(),
            git: &test_git(),
            source: &f.source,
            workspace: &workspace,
            change: &change,
            resource_dir: f._root.path(),
            node: None,
            temporary_index: &f._root.path().join("owner.index"),
            id: "accept-owner",
            basis: "presented",
            final_commit_message: "fix: test\n\nSdable-Accept: change:test\n",
            parent: &parent,
            destination_ref: "main",
            current_spec_paths: &[],
        },
        || Ok(()),
        |_| Ok(()),
    )
    .unwrap();
    let prepared = prepared.unwrap();
    let original_commit = super::super::acceptance_prepared_execution::prepared_commit(
        &test_git(),
        &f.source,
        &prepared.integration,
    )
    .unwrap();
    let key = scope(&f.project, &f.change);
    let owner = Mutex::new(AcceptPreparationOwner::default());
    lock_owner(&owner)
        .unwrap()
        .prepared
        .insert(key.clone(), prepared.clone());
    validate_preparation(
        &owner,
        &test_git(),
        &f.source,
        &workspace,
        &change,
        "presented",
        "accept-owner",
    )
    .unwrap();
    assert!(
        validate_preparation(
            &owner,
            &test_git(),
            &f.source,
            &workspace,
            &change,
            "presented",
            "wrong-id"
        )
        .is_err()
    );
    let mut changed = change.clone();
    changed
        .frozen_definition
        .as_mut()
        .unwrap()
        .requirement_keys
        .push("changed-definition".into());
    assert!(
        validate_preparation(
            &owner,
            &test_git(),
            &f.source,
            &workspace,
            &changed,
            "presented",
            "accept-owner"
        )
        .is_err()
    );
    fs::write(workspace.path.join("unreviewed"), "new bytes").unwrap();
    assert!(
        validate_preparation(
            &owner,
            &test_git(),
            &f.source,
            &workspace,
            &change,
            "presented",
            "accept-owner"
        )
        .is_err()
    );
    fs::remove_file(workspace.path.join("unreviewed")).unwrap();
    let other_tree = test_git().resolve_ref(&f.source, "HEAD^{tree}").unwrap();
    let other_parent = test_git()
        .commit_accept_tree(&f.source, &other_tree, &parent, "feat: other parent")
        .unwrap();
    let branch = crate::git::workspace_branch("accept-owner").unwrap();
    let invalid_commit = test_git()
        .commit_accept_tree(&f.source, &other_tree, &other_parent, "feat: wrong parent")
        .unwrap();
    git(
        &f.source,
        &[
            "update-ref",
            &format!("refs/heads/{branch}"),
            &invalid_commit,
            &original_commit,
        ],
    );
    assert!(
        validate_preparation(
            &owner,
            &test_git(),
            &f.source,
            &workspace,
            &change,
            "presented",
            "accept-owner"
        )
        .is_err()
    );
    git(
        &f.source,
        &[
            "update-ref",
            &format!("refs/heads/{branch}"),
            &original_commit,
            &invalid_commit,
        ],
    );
    let mut corrupted = prepared.clone();
    corrupted.integration.final_tree = "different-tree".into();
    lock_owner(&owner)
        .unwrap()
        .prepared
        .insert(key.clone(), corrupted);
    assert!(
        validate_preparation(
            &owner,
            &test_git(),
            &f.source,
            &workspace,
            &change,
            "presented",
            "accept-owner"
        )
        .is_err()
    );
    lock_owner(&owner)
        .unwrap()
        .prepared
        .insert(key.clone(), prepared.clone());
    fs::write(f.source.join("advanced"), "target advanced").unwrap();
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
            "advance",
        ],
    );
    assert!(
        validate_preparation(
            &owner,
            &test_git(),
            &f.source,
            &workspace,
            &change,
            "presented",
            "accept-owner"
        )
        .is_err()
    );
    let preparation_path = crate::git::workspace_path(&f.source, "accept-owner").unwrap();
    lock_owner(&owner).unwrap().busy.insert(key.clone());
    assert!(
        discard_preparation(&owner, &test_git(), &f.source, &key, "accept-owner", || Ok(
            None
        ))
        .is_err()
    );
    lock_owner(&owner).unwrap().busy.remove(&key);
    f.controller
        .update_authority(&f.project, &f.change, &[], &[], |authority| {
            let lease = authority.acquire_writer_lease(&f.project, "owner-fixture")?;
            let mut progress = AcceptProgress::new(
                f.project.clone(),
                f.change.clone(),
                change.revision,
                "owner-plan".into(),
            );
            let mut presented = f.presented.clone();
            presented.integration = Some(prepared.integration.clone());
            progress.presented_basis = Some(presented);
            for step in &mut progress.steps {
                let receipt = authority.prepare_change_effect(
                    sdable_core::authority::CommandId::from(format!("owner:{:?}", step.step)),
                    &lease,
                    &f.change,
                    format!("owner receipt {:?}", step.step),
                )?;
                step.receipt_id = Some(receipt.id);
            }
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
    discard_preparation(&owner, &test_git(), &f.source, &key, "accept-owner", || {
        Ok(Some(progress.clone()))
    })
    .unwrap();
    assert!(preparation_path.exists());
    discard_preparation(
        &owner,
        &test_git(),
        &f.source,
        &(
            "other-project".to_owned().into(),
            "other-change".to_owned().into(),
        ),
        "accept-owner",
        || Ok(None),
    )
    .unwrap();
    assert!(preparation_path.exists());
    let abandoned = f
        .controller
        .authority
        .write_owned(&f.project, |authority| {
            let mut next = authority
                .begin_change(&f.project, &f.change, &[], &[])
                .unwrap();
            let lease = next
                .acquire_writer_lease(&f.project, "owner-abandon")
                .unwrap();
            let abandoned = super::super::acceptance_effects::abandon_in_transaction(
                &mut next,
                &f.project,
                &f.change,
                &lease,
                "unexecuted stale plan",
            )
            .unwrap();
            assert!(
                abandoned
                    .steps
                    .iter()
                    .all(|step| step.state == AcceptStepState::Failed)
            );
            next.release_writer_lease(&lease).unwrap();
            next.commit().unwrap();
            Ok::<_, ErrorInput>(abandoned)
        })
        .unwrap();
    let mut target = test_git().observe(&f.source).unwrap();
    let owned_branch = test_git()
        .observe(&preparation_path)
        .unwrap()
        .branch
        .unwrap();
    assert_eq!(
        owned_branch,
        crate::git::workspace_branch("accept-owner").unwrap()
    );
    assert!(target.refs.contains(&owned_branch));
    target.refs.retain(|branch| branch != &owned_branch);
    let external_heads = target
        .refs
        .iter()
        .map(|name| {
            (
                name.clone(),
                test_git().resolve_ref(&f.source, name).unwrap(),
            )
        })
        .collect::<Vec<_>>();
    discard_preparation(&owner, &test_git(), &f.source, &key, "accept-owner", || {
        Ok(Some(abandoned.clone()))
    })
    .unwrap();
    for (name, head) in external_heads {
        assert_eq!(test_git().resolve_ref(&f.source, &name).unwrap(), head);
    }
    assert!(!preparation_path.exists());
    assert!(workspace.path.exists());
    assert_eq!(test_git().observe(&f.source).unwrap(), target);
}

#[test]
fn poisoned_owner_rejects_access_and_preserves_typed_diagnostic_through_command_scope() {
    let slot = Mutex::new(AcceptPreparationOwner::default());
    let panic = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _guard = slot.lock().unwrap();
        panic!("fixture owner failed while holding its lock");
    }));
    assert!(panic.is_err());
    let produced = match lock_owner(&slot) {
        Ok(_) => panic!("Poisoned owner must not be recovered"),
        Err(error) => error,
    };
    assert!(produced.find_source::<PreparationOwnerPoisoned>().is_some());
    assert!(
        produced
            .find_source::<std::sync::PoisonError<String>>()
            .is_some()
    );
    let consumed =
        ErrorInput::from(sdable_core::error::ErrorScope::named("prepare_accept").capture(produced));
    assert!(consumed.find_source::<PreparationOwnerPoisoned>().is_some());
    assert!(
        consumed
            .as_error()
            .to_string()
            .contains("Accept preparation owner lock poisoned")
    );
    assert!(slot.is_poisoned());
    assert!(lock_owner(&slot).is_err());
}

#[test]
fn preparation_cleanup_preserves_primary_failure_and_reports_poison_to_command_consumer() {
    let slot = Mutex::new(AcceptPreparationOwner::default());
    let key = scope(
        &ProjectId::from("project".to_owned()),
        &sdable_core::authority::ChangeId::from("change".to_owned()),
    );
    slot.lock().unwrap().busy.insert(key.clone());
    assert_eq!(finish_preparation(&slot, &key, Ok(7)).unwrap(), 7);
    assert!(!slot.lock().unwrap().busy.contains(&key));
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _guard = slot.lock().unwrap();
        panic!("fixture cleanup lock failed");
    }));
    let primary = sdable_core::error::ErrorScope::named("discard_accept_preparation")
        .message("original preparation failure");
    let primary_id = primary.error_id().unwrap().to_string();
    let failure = finish_preparation::<()>(&slot, &key, Err(primary.into())).unwrap_err();
    let consumed = sdable_core::error::ErrorScope::named("prepare_accept").capture(failure);
    assert_eq!(consumed.error_id(), Some(primary_id.as_str()));
    assert_eq!(consumed.code.get(), 80105);
    assert!(
        consumed
            .technical_detail
            .contains("original preparation failure")
    );
    let data = consumed.diagnostic_data();
    assert_eq!(data["handlingErrors"].as_array().unwrap().len(), 1);
    assert!(
        data["handlingErrors"][0]["message"]
            .as_str()
            .unwrap()
            .contains("Accept preparation owner lock poisoned")
    );
    let failure = finish_preparation(&slot, &key, Ok(7)).unwrap_err();
    assert!(failure.find_source::<PreparationOwnerPoisoned>().is_some());
    assert!(slot.is_poisoned());
}

pub(super) fn validate_preparation(
    slot: &Mutex<AcceptPreparationOwner>,
    git: &crate::git::GitSession,
    source: &std::path::Path,
    workspace: &crate::git::VerifiedWorkspace,
    change: &sdable_core::authority::ChangeRecord,
    basis: &str,
    id: &str,
) -> Result<AcceptIntegrationBasis, ErrorInput> {
    let claim = PreparationUse::claim(slot, &scope(&change.project_id, &change.id))?;
    let result = claim
        .basis
        .validate(git, source, workspace, change, basis, id);
    claim.finish(result)
}

pub(super) fn retire_previous(
    slot: &Mutex<AcceptPreparationOwner>,
    git: &crate::git::GitSession,
    source: &std::path::Path,
    key: &PreparationScope,
    progress: Option<&sdable_core::acceptance::AcceptProgress>,
) -> Result<(), ErrorInput> {
    let claim = PreparationUse::claim(slot, key)?;
    let result = claim.basis.remove(slot, git, source, key, None, progress);
    claim.finish(result)
}
