#![cfg(test)]
use super::super::acceptance_preflight::tests::QualificationFixture;
use super::super::acceptance_preparation_material::{PreparationMaterialContext, prepare_material};
use super::*;
use crate::commands::definition_materials::test_git;
use sdable_core::acceptance::{AcceptExecution, AcceptPreflightBlocker};
use std::{fs, process::Command};

pub(in crate::commands) fn advance_target(fixture: &QualificationFixture, name: &str) {
    fs::write(fixture.source.join(name), name).unwrap();
    for args in [
        vec!["add", name],
        vec![
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
            "commit",
            "-m",
            name,
        ],
    ] {
        let output = Command::new("git")
            .arg("-C")
            .arg(&fixture.source)
            .args(args)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

fn execution(f: &QualificationFixture) -> AcceptExecution {
    AcceptExecution {
        execution_id: "test:preparing".into(),
        project_id: f.project.clone(),
        change_id: f.change.clone(),
        command_id: "prepare:test".into(),
        step: None,
        stopping: false,
        stop_failure: None,
    }
}

pub(in crate::commands) fn prepare(
    f: &QualificationFixture,
    id: &str,
    before_recheck: impl FnOnce(),
) -> Result<(AcceptPreparation, Option<PreparedAccept>), ErrorInput> {
    let (change, initial) = f.with_execution(execution(f), |read, runtime| {
        Ok((runtime.change.clone(), read.qualify(runtime)?))
    })?;
    assert!(initial.eligible, "{:?}", initial.blockers);
    assert!(initial.basis_changes.is_some());
    let basis = initial.acceptance_basis.unwrap();
    let parent = initial.destination_observation.unwrap().head.unwrap();
    let workspace = verified_change_workspace(&test_git(), &f.source, &change)?;
    prepare_material(
        &PreparationMaterialContext {
            executor: crate::control_plane::process::command_executor().as_ref(),
            git: &test_git(),
            source: &f.source,
            workspace: &workspace,
            change: &change,
            resource_dir: f._root.path(),
            node: None,
            temporary_index: &f._root.path().join(format!("{id}.index")),
            id,
            basis: &basis,
            final_commit_message: "fix: test\n\nSdable-Accept: change:test\n",
            parent: &parent,
            destination_ref: "main",
            current_spec_paths: &[],
        },
        || {
            before_recheck();
            f.with_execution(execution(f), |read, runtime| {
                recheck_preparation(read, runtime, initial.revision, &basis, &parent)
            })
        },
        |_| Ok(()),
    )
}

#[test]
fn admitted_preparation_rechecks_its_basis_while_duplicate_operations_stay_blocked() {
    let f = QualificationFixture::new();
    advance_target(&f, "initial-target-advance");
    let target = test_git().observe(&f.source).unwrap();
    let key = scope(&f.project, &f.change);
    let slot = Mutex::new(AcceptPreparationOwner::default());
    lock_owner(&slot).unwrap().begin(&key).unwrap();
    let (response, prepared) = prepare(&f, "self-recheck", || {
        let error = lock_owner(&slot).unwrap().begin(&key).unwrap_err();
        assert_eq!(
            error.as_error().to_string(),
            "Accept preparation is in progress"
        );
        let observed = f
            .with_execution(execution(&f), |read, runtime| read.observe(runtime))
            .unwrap();
        assert!(!observed.eligible);
        assert_eq!(
            observed.blockers,
            vec![AcceptPreflightBlocker::AcceptInProgress]
        );
        assert!(observed.acceptance_basis.is_none());
    })
    .expect("the admitted preparation must not block its own final check");
    assert_eq!(response.preparation_id.as_deref(), Some("self-recheck"));
    assert!(response.conflicts.is_empty());
    lock_owner(&slot)
        .unwrap()
        .prepared
        .insert(key.clone(), prepared.unwrap());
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
    let error = tests::validate_preparation(
        &slot,
        &test_git(),
        &f.source,
        &workspace,
        &change,
        &response.acceptance_basis,
        "self-recheck",
    )
    .unwrap_err();
    assert_eq!(
        error.as_error().to_string(),
        "Accept preparation is in progress"
    );
    finish_preparation(&slot, &key, Ok(())).unwrap();
    tests::validate_preparation(
        &slot,
        &test_git(),
        &f.source,
        &workspace,
        &change,
        &response.acceptance_basis,
        "self-recheck",
    )
    .unwrap();
    assert_eq!(test_git().observe(&f.source).unwrap().head, target.head);
    assert_eq!(change.stage, sdable_core::authority::Stage::Ready);
    assert!(
        f.controller
            .authority
            .read_owned(&f.project, |authority| {
                authority
                    .accept_progress(&f.change)
                    .map_err(ErrorInput::from)
            })
            .unwrap()
            .is_none()
    );
    discard_preparation(&slot, &test_git(), &f.source, &key, "self-recheck", || {
        Ok(None)
    })
    .unwrap();
    assert!(
        !crate::git::workspace_path(&f.source, "self-recheck")
            .unwrap()
            .exists()
    );
}

#[test]
fn preparation_recheck_retains_revision_and_acceptance_basis_guards() {
    let f = QualificationFixture::new();
    advance_target(&f, "initial-target-advance");
    f.with_execution(execution(&f), |read, runtime| {
        let current = read.qualify(runtime)?;
        let basis = current.acceptance_basis.unwrap();
        let parent = current.destination_observation.unwrap().head.unwrap();
        recheck_preparation(read, runtime, current.revision, &basis, &parent)?;
        assert!(recheck_preparation(read, runtime, current.revision + 1, &basis, &parent).is_err());
        assert!(
            recheck_preparation(
                read,
                runtime,
                current.revision,
                "old-acceptance-basis",
                &parent
            )
            .is_err()
        );
        Ok(())
    })
    .unwrap();
}
