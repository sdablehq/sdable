#![cfg(test)]
use super::*;
use crate::commands::acceptance_preflight::tests::QualificationFixture;
use sdable_core::acceptance::AcceptProgress;

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "Concurrency contract owns and joins the exact retirement thread after releasing its reader."
)]
fn admitted_accept_keeps_material_reads_unavailable_across_cleanup_and_reopen() {
    let fixture = QualificationFixture::new();
    let controller = &fixture.controller;
    let usage = controller
        .observe_workspace(&fixture.project, &fixture.change)
        .unwrap()
        .unwrap();
    controller
        .update_authority(&fixture.project, &fixture.change, &[], &[], |store| {
            let revision = store
                .changes()
                .find(|record| record.id == fixture.change)
                .unwrap()
                .revision;
            let mut progress = AcceptProgress::new(
                fixture.project.clone(),
                fixture.change.clone(),
                revision,
                "human-accept".into(),
            );
            progress.presented_basis = Some(fixture.presented.clone());
            store.set_accept_progress(progress)?;
            Ok(())
        })
        .unwrap();
    assert!(
        controller
            .observe_workspace(&fixture.project, &fixture.change)
            .unwrap()
            .is_none()
    );
    let record = controller
        .authority
        .read_owned(&fixture.project, |repository| {
            repository
                .change(&fixture.project, &fixture.change)
                .map_err(ErrorInput::from)
        })
        .unwrap();
    let workspace = crate::git::workspace_path(
        &fixture.source,
        record.workspace.id.as_ref().unwrap().as_str(),
    )
    .unwrap();
    let workspace_id = record.workspace.id.as_ref().unwrap();
    let expected_commit = record.workspace.base_head.as_deref().unwrap();
    std::thread::scope(|threads| {
        let (done, completion) = std::sync::mpsc::channel();
        let fixture = &fixture;
        let removal = threads.spawn(move || {
            controller
                .retire_workspace(&fixture.project, &fixture.change, || {
                    crate::git::test_session()
                        .remove_temporary_workspace(
                            &fixture.source,
                            workspace_id.as_str(),
                            expected_commit,
                        )
                        .map_err(ErrorInput::source)
                })
                .unwrap();
            done.send(()).unwrap();
        });
        let key = (fixture.project.clone(), fixture.change.clone());
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while controller.workspace_access.try_use(&key).unwrap().is_some() {
            assert!(std::time::Instant::now() < deadline);
            std::thread::yield_now();
        }
        assert!(completion.try_recv().is_err());
        assert!(workspace.join("openspec/specs/example/spec.md").is_file());
        drop(usage);
        completion
            .recv_timeout(std::time::Duration::from_secs(5))
            .unwrap();
        removal.join().unwrap();
    });
    assert!(!workspace.exists());
    let database = crate::control_plane::change::tests::database_path(controller, &fixture.project);
    drop(fixture.controller);
    let reopened = crate::control_plane::change::tests::reopen_controller(database);
    assert!(
        reopened
            .observe_workspace(&fixture.project, &fixture.change)
            .unwrap()
            .is_none()
    );
    assert!(
        reopened
            .authority
            .read_owned(&fixture.project, |repository| {
                repository
                    .accept_progress(&fixture.change)
                    .map_err(ErrorInput::from)
            })
            .unwrap()
            .is_some()
    );
}

#[test]
fn operation_runtime_reads_accept_progress_during_workspace_retirement() {
    let fixture = QualificationFixture::new();
    fixture
        .controller
        .update_authority(&fixture.project, &fixture.change, &[], &[], |store| {
            let revision = store
                .changes()
                .find(|record| record.id == fixture.change)
                .unwrap()
                .revision;
            let mut progress = AcceptProgress::new(
                fixture.project.clone(),
                fixture.change.clone(),
                revision,
                "human-accept".into(),
            );
            progress.presented_basis = Some(fixture.presented.clone());
            store.set_accept_progress(progress)?;
            Ok(())
        })
        .unwrap();
    let runtime = fixture
        .controller
        .operation_runtime(&fixture.project, &fixture.change, None)
        .unwrap();
    assert_eq!(runtime.change.id, fixture.change);
    assert!(runtime.accept_progress.is_some());
}
