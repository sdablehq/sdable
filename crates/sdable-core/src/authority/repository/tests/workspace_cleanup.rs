#![cfg(test)]
use super::*;
use crate::authority::cleanup::{CleanupKind, CleanupStep};
use crate::git_material::WorkspaceCleanupBasis;

#[test]
fn deletion_basis_is_atomic_immutable_and_retained_after_sql_reopen() {
    let (dir, mut repo, draft) = repo();
    let progress = repo
        .update_change(&p(), &draft.id, &[], &[], |store| {
            let progress =
                store.begin_cleanup(&p(), &draft.id, draft.revision, CleanupKind::Delete)?;
            let key = progress.key();
            store.acknowledge_cleanup_step(&key, CleanupStep::SessionsStopped)?;
            store.acknowledge_cleanup_step(&key, CleanupStep::RuntimeBindings)?;
            Ok(store.cleanup_request(&key).unwrap())
        })
        .unwrap();
    let key = progress.key();
    let basis = WorkspaceCleanupBasis {
        workspace_id: draft.workspace.id.as_ref().unwrap().as_str().into(),
        common_directory: dir.path().join("repository/.git"),
        commit: "a".repeat(40),
    };
    let failed: Result<(), crate::error::ErrorInput> =
        repo.update_change(&p(), &draft.id, &[], &[], |store| {
            store.record_cleanup_workspace(&key, basis.clone())?;
            Err("injected transaction failure before commit".into())
        });
    assert!(failed.is_err());
    assert!(
        repo.change_snapshot(&p(), &draft.id)
            .unwrap()
            .cleanup_request(&key)
            .unwrap()
            .workspace_cleanup
            .is_none()
    );
    repo.update_change(&p(), &draft.id, &[], &[], |store| {
        store.record_cleanup_workspace(&key, basis.clone())?;
        store.fail_cleanup(
            &key,
            CleanupStep::Workspace,
            "Git branch tail remains".into(),
        )?;
        Ok(())
    })
    .unwrap();
    drop(repo);
    let mut reopened =
        AuthorityRepository::open_project(&dir.path().join("authority.sqlite3"), &p()).unwrap();
    let retained = reopened
        .change_snapshot(&p(), &draft.id)
        .unwrap()
        .cleanup_request(&key)
        .unwrap();
    assert_eq!(
        retained.workspace_cleanup.as_ref(),
        Some(&basis.clone().into())
    );
    assert_eq!(retained.next_step(), Some(CleanupStep::Workspace));
    assert_eq!(retained.failure.as_deref(), Some("Git branch tail remains"));
    let mut changed = basis.clone();
    changed.commit = "b".repeat(40);
    assert!(
        reopened
            .update_change(&p(), &draft.id, &[], &[], |store| {
                store
                    .record_cleanup_workspace(&key, changed)
                    .map_err(Into::into)
            })
            .is_err()
    );
    reopened
        .update_change(&p(), &draft.id, &[], &[], |store| {
            store.record_cleanup_workspace(&key, basis.clone())?;
            store.acknowledge_cleanup_step(&key, CleanupStep::Workspace)?;
            Ok(())
        })
        .unwrap();
    let after = reopened
        .change_snapshot(&p(), &draft.id)
        .unwrap()
        .cleanup_request(&key)
        .unwrap();
    assert_eq!(after.workspace_cleanup, Some(basis.into()));
    assert_eq!(after.next_step(), Some(CleanupStep::Sessions));
}
