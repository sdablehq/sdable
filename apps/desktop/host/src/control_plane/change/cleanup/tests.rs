#![cfg(test)]
use super::*;
use crate::control_plane::change::tests::{make_controller, reopen_controller};
use sdable_core::authority::{AuthorityStore, CommandId, Stage};
#[test]
fn external_cleanup_failure_and_final_sql_failure_resume_without_restoring_resources() {
    let dir = tempfile::tempdir().unwrap();
    let project = ProjectId::from("p".to_string());
    let mut store = AuthorityStore::default();
    let change = store
        .create_change(
            &project,
            CommandId::from("create".to_string()),
            "Cleanup".into(),
        )
        .unwrap();
    let controller = make_controller(store, dir.path().join("authority.json"));
    let marker = dir.path().join("workspace-removed");
    let first = controller.cleanup_using(
        &project,
        &change.id,
        change.revision,
        CleanupKind::Delete,
        || {},
        |step, _, _| {
            if step == CleanupStep::Workspace {
                std::fs::write(&marker, b"removed").unwrap();
                return Err("acknowledgement lost".into());
            }
            Ok(())
        },
    );
    assert!(first.is_err());
    let path = crate::control_plane::change::tests::database_path(&controller, &project);
    assert_eq!(
        controller
            .authority
            .read_owned(&project, |repository| {
                repository
                    .change(&project, &change.id)
                    .map_err(ErrorInput::from)
            })
            .unwrap()
            .stage,
        Stage::Draft
    );
    drop(controller);
    let controller = reopen_controller(path.clone());
    let fault = rusqlite::Connection::open(&path).unwrap();
    let mut repeated = Vec::new();
    let second=controller.cleanup_using(&project,&change.id,change.revision,CleanupKind::Delete,|| {},|step,_,_| {
        repeated.push(step);
        if step==CleanupStep::Workspace {assert!(marker.exists());}
        if step==CleanupStep::Sessions {fault.execute_batch("CREATE TRIGGER reject_cleanup BEFORE UPDATE OF stage ON changes WHEN NEW.stage='Cancelled' BEGIN SELECT RAISE(ABORT,'final SQL failure'); END;").unwrap();} Ok(())
    });
    assert!(second.is_err());
    assert_eq!(repeated, CleanupStep::ORDER[2..]);
    assert!(marker.exists());
    fault.execute_batch("DROP TRIGGER reject_cleanup").unwrap();
    let deleted = controller
        .cleanup_using(
            &project,
            &change.id,
            change.revision,
            CleanupKind::Delete,
            || {},
            |_, _, _| panic!("acknowledged resources must not be touched"),
        )
        .unwrap();
    assert_eq!(deleted.result.kind, CleanupKind::Delete);
    let removed = controller
        .cleanup_using(
            &project,
            &change.id,
            deleted.result.revision,
            CleanupKind::Remove,
            || {},
            |_, _, _| Ok(()),
        )
        .unwrap();
    drop(controller);
    let controller = reopen_controller(path);
    assert_eq!(
        controller
            .cleanup_using(
                &project,
                &change.id,
                deleted.result.revision,
                CleanupKind::Remove,
                || {},
                |_, _, _| panic!("response replay must not touch resources")
            )
            .unwrap(),
        removed
    );
    assert!(
        controller
            .authority
            .read_owned(&project, |repository| {
                repository
                    .change(&project, &change.id)
                    .map_err(ErrorInput::from)
            })
            .is_err()
    );
}

#[test]
fn cleanup_notifications_expose_persisted_prefix_and_failure_in_list_projection() {
    let dir = tempfile::tempdir().unwrap();
    let project = ProjectId::from("p".to_string());
    let mut store = AuthorityStore::default();
    let change = store
        .create_change(
            &project,
            CommandId::from("create".to_string()),
            "Cleanup".into(),
        )
        .unwrap();
    let controller = make_controller(store, dir.path().join("authority.json"));
    let mut observed = Vec::new();
    let result = controller.cleanup_using(
        &project,
        &change.id,
        change.revision,
        CleanupKind::Delete,
        || {
            let progress = controller
                .authority
                .read_owned(&project, |repository| {
                    let (scope, _) = repository.change_detail_snapshot(&project, &change.id)?;
                    Ok::<_, ErrorInput>(scope.pending_cleanup(&change.id).cloned().unwrap())
                })
                .unwrap();
            observed.push((progress.completed, progress.failure));
        },
        |step, _, _| {
            if step == CleanupStep::Workspace {
                Err("workspace busy".into())
            } else {
                Ok(())
            }
        },
    );
    assert!(result.is_err());
    assert_eq!(observed.len(), 4);
    assert!(observed[0].0.is_empty());
    assert_eq!(observed[1].0, CleanupStep::ORDER[..1]);
    assert_eq!(observed[2].0, CleanupStep::ORDER[..2]);
    assert_eq!(
        observed[3],
        (
            CleanupStep::ORDER[..2].to_vec(),
            Some("workspace busy".into())
        )
    );
}
