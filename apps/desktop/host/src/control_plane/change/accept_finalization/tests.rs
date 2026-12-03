#![cfg(test)]
use super::*;
use sdable_core::{
    acceptance::{AcceptProgress, AcceptStepState},
    authority::{AttemptId, AuthorityStore, CommandId, Stage},
    guide::{GuideSource, GuideStatus, GuideStore},
};

use crate::control_plane::change::tests::make_controller;

fn fixture(
    root: &std::path::Path,
) -> (
    ChangeController,
    GuideController,
    ProjectId,
    ChangeId,
    WriterLease,
) {
    let project = ProjectId::from("project:accept-finalize".to_string());
    let mut store = AuthorityStore::default();
    let change = store
        .create_change_with_description(
            &project,
            CommandId::from("create".to_string()),
            "Finalize".into(),
            "Verify Accept finalization".into(),
            vec![],
            vec![],
            vec![],
            Some("main".into()),
        )
        .unwrap();
    let attempt = AttemptId::from("accept-finalize-attempt".to_string());
    let running = store
        .begin_running_with_basis(
            &project,
            &change.id,
            CommandId::from("run".to_string()),
            change.revision,
            attempt.clone(),
            change.workspace.id.clone().unwrap(),
            "main".into(),
            "basis".into(),
            "catalog".into(),
            vec![],
        )
        .unwrap();
    let (ready, presented) = crate::commands::review_ready_fixture::form_ready(
        &mut store,
        &project,
        &change.id,
        CommandId::from("ready".to_string()),
        running.revision,
        attempt,
        "candidate".into(),
    );
    let mut progress = AcceptProgress::new(
        project.clone(),
        ready.id.clone(),
        ready.revision,
        "human-accept".into(),
    );
    progress.presented_basis = Some(presented);
    for step in &mut progress.steps {
        step.state = AcceptStepState::Completed;
    }
    store.set_accept_progress(progress).unwrap();
    let lease = store.acquire_writer_lease(&project, "host").unwrap();
    let authority_path = root.join("authority.json");
    std::fs::write(&authority_path, serde_json::to_vec(&store).unwrap()).unwrap();
    let mut guide = GuideStore::default();
    guide
        .create_draft(
            project.clone(),
            Some(change.id.clone()),
            Some(sdable_core::authority::RequirementId::from("r".to_string())),
            GuideSource::HumanGuided,
            "Scene".into(),
            "Open settings when testing; settings are visible.".into(),
        )
        .unwrap();
    let guide_path = root.join("guide.json");
    crate::control_plane::project_files::create_test_project_file(&guide_path, &project, guide);
    (
        make_controller(store, authority_path),
        {
            let controller = GuideController::new();
            controller.register(&project, guide_path).unwrap();
            controller
        },
        project,
        ready.id,
        lease,
    )
}

fn owned_fixture(
    root: &std::path::Path,
) -> (
    ChangeController,
    GuideController,
    ProjectId,
    ChangeId,
    WriterLease,
    std::sync::Arc<crate::control_plane::project_handle::ProjectLifecycle>,
    crate::control_plane::project_handle::ProjectContinuation,
) {
    let (controller, guide, project, change, lease) = fixture(root);
    let db = crate::control_plane::change::tests::database_path(&controller, &project);
    controller.remove(&project).unwrap();
    guide.remove(&project).unwrap();
    let lifecycle = crate::control_plane::project_handle::ProjectLifecycle::active_for_test();
    controller
        .register_with_lifecycle(
            project.clone(),
            sdable_core::authority_storage::AuthorityRepository::open_project(&db, &project)
                .unwrap(),
            db.with_extension("resources"),
            lifecycle.clone(),
        )
        .unwrap();
    guide
        .register_with_lifecycle(&project, root.join("guide.json"), lifecycle.clone())
        .unwrap();
    let (_, permit) = controller
        .authority
        .write_owned_admitted(&project, |_| Ok(()))
        .unwrap();
    (controller, guide, project, change, lease, lifecycle, permit)
}

#[test]
fn admitted_finalization_commits_guide_and_done_after_project_quiesces() {
    let temp = tempfile::tempdir().unwrap();
    let (controller, guide, project, change, lease, lifecycle, permit) = owned_fixture(temp.path());
    lifecycle.set("Quiescing");
    assert!(
        controller
            .authority
            .write_owned(&project, |_| Ok::<(), ErrorInput>(()))
            .is_err()
    );
    let result = controller
        .finalize_accept_with_continuation(&guide, &project, &change, &lease, &permit)
        .unwrap();
    assert!(result.done);
    assert!(
        controller
            .authority
            .write_owned_continuation(&project, &permit, |repository| {
                repository
                    .accept_progress(&change)
                    .map_err(ErrorInput::from)
            })
            .unwrap()
            .unwrap()
            .done
    );
    lifecycle.set("Active");
    assert!(
        guide
            .snapshot(&project)
            .unwrap()
            .for_project(&project)
            .iter()
            .any(|item| item.status == GuideStatus::Accepted)
    );
    permit.revoke();
    assert!(
        controller
            .authority
            .write_owned_continuation(&project, &permit, |_| Ok::<(), ErrorInput>(()))
            .is_err()
    );
}

#[test]
fn admitted_finalization_failure_preserves_diagnostic_and_records_recoverable_intent() {
    let temp = tempfile::tempdir().unwrap();
    let (controller, guide, project, change, lease, lifecycle, permit) = owned_fixture(temp.path());
    lifecycle.set("Quiescing");
    let error = controller
        .finalize_accept_using_owner(&project, &change, &lease, Some(&permit), |_| {
            Err("guide write failed".into())
        })
        .unwrap_err();
    assert!(error.as_error().to_string().contains("guide write failed"));
    let progress = controller
        .authority
        .write_owned_continuation(&project, &permit, |repository| {
            repository
                .accept_progress(&change)
                .map_err(ErrorInput::from)
        })
        .unwrap()
        .unwrap();
    assert!(!progress.done && progress.failed && progress.finalization_started_at_ms.is_some());
    assert!(
        progress
            .failure
            .as_deref()
            .unwrap_or_default()
            .contains("guide write failed")
    );
    {
        controller
            .authority
            .write_owned_continuation(&project, &permit, |authority| {
                assert!(authority.lease_is_current(&lease).unwrap());
                let mut transaction = authority.begin_project(&project, &[], &[]).unwrap();
                transaction.release_writer_lease(&lease).unwrap();
                transaction.commit().unwrap();
                Ok(())
            })
            .unwrap();
    }
    permit.revoke();
    lifecycle.set("Active");
    let (_, retry) = controller
        .authority
        .write_owned_admitted(&project, |_| Ok(()))
        .unwrap();
    let retry_lease = controller
        .update_authority(&project, &change, &[], &[], |next| {
            next.acquire_writer_lease(&project, "explicit-recovery")
                .map_err(ErrorInput::from)
        })
        .unwrap();
    lifecycle.set("Quiescing");
    assert!(
        controller
            .finalize_accept_with_continuation(&guide, &project, &change, &retry_lease, &permit)
            .is_err()
    );
    assert!(
        controller
            .finalize_accept_with_continuation(&guide, &project, &change, &retry_lease, &retry)
            .unwrap()
            .done
    );
}

#[test]
fn guide_failure_keeps_ready_and_original_intent_for_retry() {
    let temp = tempfile::tempdir().unwrap();
    let (controller, guide, project, id, lease) = fixture(temp.path());
    assert!(
        controller
            .finalize_accept_using(&project, &id, &lease, |_| Err("disk unavailable".into()))
            .is_err()
    );
    let prior = controller
        .authority
        .read_owned(&project, |repository| {
            repository.accept_progress(&id).map_err(ErrorInput::from)
        })
        .unwrap()
        .unwrap();
    assert!(!prior.done && prior.failed);
    assert!(prior.finalization_started_at_ms.is_some());
    assert_eq!(
        controller
            .authority
            .read_owned(&project, |repository| {
                repository
                    .change(&project, &id)
                    .map_err(ErrorInput::from)
            })
            .unwrap()
            .stage,
        Stage::Ready
    );
    let lease = controller
        .update_authority(&project, &id, &[], &[], |next| {
            next.acquire_writer_lease(&project, "retry")
                .map_err(sdable_core::error::ErrorInput::source)
        })
        .unwrap();
    let result = controller
        .finalize_accept(&guide, &project, &id, &lease)
        .unwrap();
    assert!(result.done);
    assert!(
        controller
            .observe_workspace(&project, &id)
            .unwrap()
            .is_none()
    );
    assert_eq!(result.command_id, prior.command_id);
    assert_eq!(
        result.finalization_started_at_ms,
        prior.finalization_started_at_ms
    );
}

#[test]
fn cleanup_rejects_new_finalization_without_rewriting_accept_progress() {
    use sdable_core::authority::{
        AuthorityError,
        cleanup::{CleanupConflictAttempt, CleanupKind, OrdinaryMutationOperation},
    };

    let temp = tempfile::tempdir().unwrap();
    let (controller, guide, project, id, lease) = fixture(temp.path());
    let original = controller
        .authority
        .read_owned(&project, |repository| {
            repository.accept_progress(&id).map_err(ErrorInput::from)
        })
        .unwrap()
        .unwrap();
    let revision = controller
        .authority
        .read_owned(&project, |repository| {
            repository
                .change(&project, &id)
                .map(|change| change.revision)
                .map_err(ErrorInput::from)
        })
        .unwrap();
    controller
        .update_authority(&project, &id, &[], &[], |next| {
            next.begin_cleanup(&project, &id, revision, CleanupKind::Delete)
                .map_err(ErrorInput::from)
        })
        .unwrap();

    let error = controller
        .finalize_accept(&guide, &project, &id, &lease)
        .unwrap_err();
    assert!(matches!(
        error
            .find_source::<AuthorityError>()
            .map(AuthorityError::root_failure),
        Some(AuthorityError::CleanupConflict {
            attempt: CleanupConflictAttempt::OrdinaryMutation(
                OrdinaryMutationOperation::StartAcceptFinalization
            ),
            ..
        })
    ));
    let after = controller
        .authority
        .read_owned(&project, |repository| {
            repository.accept_progress(&id).map_err(ErrorInput::from)
        })
        .unwrap()
        .unwrap();
    assert_eq!(after, original);
}

#[test]
fn cleanup_review_rejection_preserves_typed_owner_identity() {
    use sdable_core::authority::{
        AuthorityError,
        cleanup::{
            CleanupConflictAttempt, CleanupKind, OrdinaryMutationOperation,
        },
        review::ReviewComments,
    };

    let temp = tempfile::tempdir().unwrap();
    let (controller, _guide, project, id, _lease) = fixture(temp.path());
    let change = controller
        .authority
        .read_owned(&project, |repository| {
            repository.change(&project, &id).map_err(ErrorInput::from)
        })
        .unwrap();
    controller
        .update_authority(&project, &id, &[], &[], |next| {
            next.begin_cleanup(&project, &id, change.revision, CleanupKind::Delete)
                .map_err(ErrorInput::from)
        })
        .unwrap();

    let error = controller
        .authority
        .write_owned(&project, |repository| {
            repository.save_review_draft(
                &project,
                &id,
                "candidate",
                change.review_revision,
                ReviewComments::default(),
                CommandId::from("review".to_string()),
            )
        })
        .unwrap_err();
    let error = error.find_source::<AuthorityError>().unwrap().root_failure();
    assert!(matches!(
        error,
        AuthorityError::CleanupConflict {
            request,
            attempt: CleanupConflictAttempt::OrdinaryMutation(
                OrdinaryMutationOperation::Review
            ),
            ..
        } if request.project_id == project && request.change_id == id
    ));
}

#[test]
fn guide_write_and_failure_settlement_errors_reach_response_without_losing_recovery() {
    let temp = tempfile::tempdir().unwrap();
    let (controller, guide, project, id, lease) = fixture(temp.path());
    let guide_fault = sdable_core::authority_storage::AuthorityRepository::open_project(
        &temp.path().join("guide.json"),
        &project,
    )
    .unwrap();
    guide_fault
        .configure_test_writer(
            "CREATE TEMP TRIGGER reject_guide BEFORE UPDATE ON configuration_values
             BEGIN SELECT RAISE(ABORT,'injected Guide write failure'); END;",
        )
        .unwrap();
    let authority_fault = sdable_core::authority_storage::AuthorityRepository::open_project(
        &crate::control_plane::change::tests::database_path(&controller, &project),
        &project,
    )
    .unwrap();
    authority_fault
        .configure_test_writer(
            "CREATE TEMP TRIGGER reject_failure BEFORE UPDATE ON change_accept_progress
             WHEN NEW.failed=1
             BEGIN SELECT RAISE(ABORT,'injected failure settlement error'); END;",
        )
        .unwrap();

    let error = controller
        .finalize_accept(&guide, &project, &id, &lease)
        .unwrap_err();
    assert!(
        error
            .find_source::<sdable_core::managed_storage::StorageError>()
            .is_some()
    );
    let response = crate::response::diagnostic("accept_change", error);
    let primary_sources = response["data"]["sources"].as_array().unwrap();
    assert!(primary_sources.iter().any(|source| {
        source["message"]
            .as_str()
            .is_some_and(|message| message.contains("injected Guide write failure"))
    }));
    let handling = response["data"]["handlingErrors"].as_array().unwrap();
    assert_eq!(handling.len(), 1);
    assert!(
        handling[0]["data"]["sources"]
            .as_array()
            .unwrap()
            .iter()
            .any(|source| {
                source["message"]
                    .as_str()
                    .is_some_and(|message| message.contains("injected failure settlement error"))
            })
    );
    let prior = controller
        .authority
        .read_owned(&project, |repository| {
            repository.accept_progress(&id).map_err(ErrorInput::from)
        })
        .unwrap()
        .unwrap();
    assert!(!prior.done && !prior.failed);
    assert!(prior.finalization_started_at_ms.is_some());
    assert_eq!(
        controller
            .authority
            .read_owned(&project, |repository| {
                repository
                    .current_writer_lease(&project)
                    .map_err(ErrorInput::from)
            })
            .unwrap(),
        Some(lease.clone())
    );
    assert_eq!(
        guide.snapshot(&project).unwrap().for_project(&project)[0].status,
        GuideStatus::Draft
    );

    guide_fault
        .configure_test_writer("DROP TRIGGER reject_guide")
        .unwrap();
    authority_fault
        .configure_test_writer("DROP TRIGGER reject_failure")
        .unwrap();
    let result = controller
        .finalize_accept(&guide, &project, &id, &lease)
        .unwrap();
    assert!(result.done);
    assert_eq!(
        result.finalization_started_at_ms,
        prior.finalization_started_at_ms
    );
    assert!(
        controller
            .authority
            .read_owned(&project, |repository| {
                repository
                    .current_writer_lease(&project)
                    .map_err(ErrorInput::from)
            })
            .unwrap()
            .is_none()
    );
}

#[test]
fn change_finalization_skips_a_guide_already_reviewed_by_human() {
    let temp = tempfile::tempdir().unwrap();
    let (controller, guide, project, id, lease) = fixture(temp.path());
    let mut records = guide.snapshot(&project).unwrap().for_project(&project);
    let draft = records.remove(0);
    let accepted = guide
        .update(&project, |next| {
            (next.accept_direct(&project, &draft.id, draft.revision, 42))
                .map_err(sdable_core::error::ErrorInput::from)
        })
        .unwrap();

    let progress = controller
        .finalize_accept(&guide, &project, &id, &lease)
        .unwrap();
    assert!(progress.done);
    assert_eq!(accepted.accepted_at_ms, Some(42));
    let persisted: GuideStore = crate::control_plane::project_files::read_test_project_file(
        &temp.path().join("guide.json"),
        &project,
    );
    assert_eq!(persisted.for_project(&project), vec![accepted]);
}

#[test]
fn authority_commit_failure_does_not_restore_guide_and_restart_finishes() {
    let temp = tempfile::tempdir().unwrap();
    let (controller, guide, project, id, lease) = fixture(temp.path());
    let authority_path = crate::control_plane::change::tests::database_path(&controller, &project);
    let fault = sdable_core::authority_storage::AuthorityRepository::open_project(
        &authority_path,
        &project,
    )
    .unwrap();
    let result = controller.finalize_accept_using(&project, &id, &lease, |at| {
        guide.update(&project, |next| {
            next.accept_change(&project, &id, at);
            Ok(())
        })?;
        fault.configure_test_writer("CREATE TEMP TRIGGER reject_done BEFORE UPDATE OF stage ON changes WHEN NEW.stage='Done' BEGIN SELECT RAISE(ABORT,'injected final commit failure'); END;").unwrap();
        Ok(())
    });
    assert!(result.is_err());
    assert_eq!(
        controller
            .authority
            .read_owned(&project, |repository| {
                repository
                    .change(&project, &id)
                    .map_err(ErrorInput::from)
            })
            .unwrap()
            .stage,
        Stage::Ready
    );
    let persisted_guide = crate::control_plane::project_files::read_test_project_file::<GuideStore>(
        &temp.path().join("guide.json"),
        &project,
    );
    assert_eq!(
        persisted_guide.for_project(&project)[0].status,
        GuideStatus::Accepted
    );
    fault
        .configure_test_writer("DROP TRIGGER reject_done")
        .unwrap();
    let prior = controller
        .authority
        .read_owned(&project, |repository| {
            repository.accept_progress(&id).map_err(ErrorInput::from)
        })
        .unwrap()
        .unwrap();
    assert!(!prior.done);
    drop(controller);
    drop(guide);
    let restarted = crate::control_plane::change::tests::reopen_controller(authority_path.clone());
    restarted
        .authority
        .write_owned(&project, |repository| {
            repository
                .recover_after_restart()
                .map_err(ErrorInput::from)
        })
        .unwrap();
    let lease = restarted
        .update_authority(&project, &id, &[], &[], |next| {
            next.acquire_writer_lease(&project, "restarted")
                .map_err(sdable_core::error::ErrorInput::source)
        })
        .unwrap();
    let guide = GuideController::new();
    guide
        .register(&project, temp.path().join("guide.json"))
        .unwrap();
    let result = restarted
        .finalize_accept(&guide, &project, &id, &lease)
        .unwrap();
    assert!(result.done);
    assert_eq!(
        result.finalization_started_at_ms,
        prior.finalization_started_at_ms
    );
    assert_eq!(
        crate::control_plane::project_files::read_test_project_file::<GuideStore>(
            &temp.path().join("guide.json"),
            &project,
        )
        .for_project(&project),
        persisted_guide.for_project(&project)
    );
    assert_eq!(
        sdable_core::authority_storage::AuthorityRepository::open(&authority_path)
            .unwrap()
            .change(&project, &id)
            .unwrap()
            .stage,
        Stage::Done
    );
}

#[test]
fn deletion_retry_after_guide_write_finishes_original_accept_without_cleaning() {
    use sdable_core::authority::cleanup::CleanupKind;
    let root = tempfile::tempdir().unwrap();
    let (controller, guide, project, id, lease) = fixture(root.path());
    let prior = controller
        .update_authority(&project, &id, &[], &[], |next| {
            next.prepare_accept_finalization(&project, &id, &lease)
                .map_err(ErrorInput::from)
        })
        .unwrap();
    guide
        .update(&project, |next| {
            next.accept_change(&project, &id, prior.finalization_started_at_ms.unwrap());
            Ok(())
        })
        .unwrap();
    let receipt = controller
        .update_authority(&project, &id, &[], &[], |next| {
            next.begin_cleanup(&project, &id, prior.revision, CleanupKind::Delete)
                .map_err(ErrorInput::from)
        })
        .unwrap();
    let database = crate::control_plane::change::tests::database_path(&controller, &project);
    drop(controller);
    drop(guide);
    let controller = crate::control_plane::change::tests::reopen_controller(database);
    controller
        .authority
        .write_owned(&project, |repo| {
            assert_eq!(repo.current_writer_lease(&project)?, Some(lease));
            repo.recover_after_restart()
        })
        .unwrap();
    let guide = GuideController::new();
    guide
        .register(&project, root.path().join("guide.json"))
        .unwrap();
    assert_eq!(
        guide.snapshot(&project).unwrap().for_project(&project)[0].accepted_at_ms,
        prior.finalization_started_at_ms
    );
    controller
        .settle_registered_finalization(&guide, &project, &id)
        .unwrap();
    controller
        .authority
        .read_owned(&project, |repo| {
            let settled = repo.accept_progress(&id)?.unwrap();
            assert!(settled.done);
            assert_eq!(settled.command_id, prior.command_id);
            assert_eq!(
                settled.finalization_started_at_ms,
                prior.finalization_started_at_ms
            );
            assert!(repo.pending_change_cleanups(&project)?.is_empty());
            Ok(())
        })
        .unwrap();
    let mut executed = Vec::new();
    let error = controller
        .cleanup_using(
            &project,
            &id,
            receipt.expected_revision,
            CleanupKind::Delete,
            || {},
            |step, _, _| {
                executed.push(step);
                Ok(())
            },
        )
        .unwrap_err();
    assert!(executed.is_empty(), "{executed:?}");
    assert!(matches!(
        error
            .find_source::<sdable_core::authority::AuthorityError>()
            .map(|error| error.root_failure()),
        Some(sdable_core::authority::AuthorityError::InvalidTransition {
            from: Stage::Done,
            to: Stage::Cancelled
        })
    ));
}
