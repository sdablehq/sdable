#![cfg(test)]
use super::*;
use crate::control_plane::{behavior::BehaviorController, project_handle::ProjectLifecycle};
use sdable_core::authority_storage::AuthorityRepository;

#[test]
fn admitted_owner_releases_its_real_lease_after_quiescing_and_revocation_fails_closed() {
    let temp = tempfile::tempdir().unwrap();
    let project = ProjectId::from("accept-continuation".to_owned());
    let lifecycle = ProjectLifecycle::active_for_test();
    let controller = ChangeController::new(BehaviorController::new(
        crate::config_store::principle_fixture(&temp.path().join("principles.json")),
        temp.path().join("principles.json"),
        None,
    ));
    let resources = temp.path().join("resources");
    std::fs::create_dir(&resources).unwrap();
    controller
        .register_with_lifecycle(
            project.clone(),
            AuthorityRepository::create_project(&temp.path().join("project.sqlite3"), &project)
                .unwrap(),
            resources,
            lifecycle.clone(),
        )
        .unwrap();
    let writer = controller.authority.writer(&project).unwrap();
    let (_, original) = writer.write_admitted(|_| Ok(())).unwrap();
    let (_, recovery) = writer.write_admitted(|_| Ok(())).unwrap();
    let lease = writer
        .write(|authority| {
            let mut next = authority.begin_project(&project, &[], &[])?;
            let lease = next.acquire_writer_lease(&project, "accept-test")?;
            next.commit()?;
            Ok(lease)
        })
        .unwrap();
    lifecycle.set("Quiescing");
    assert!(writer.write(|_| Ok(())).is_err());
    original.revoke();
    assert!(release_owned_lease(&controller, &lease, Some(&original)).is_err());
    assert!(
        controller
            .authority
            .read_owned_continuation(&project, &recovery, |authority| {
                authority.lease_is_current(&lease)
            })
            .unwrap()
    );
    release_owned_lease(&controller, &lease, Some(&recovery)).unwrap();
    assert!(
        !controller
            .authority
            .read_owned_continuation(&project, &recovery, |authority| {
                authority.lease_is_current(&lease)
            })
            .unwrap()
    );
    lifecycle.set("Active");
    let newer = writer
        .write(|authority| {
            let mut next = authority.begin_project(&project, &[], &[])?;
            let newer = next.acquire_writer_lease(&project, "later-owner")?;
            next.commit()?;
            Ok(newer)
        })
        .unwrap();
    lifecycle.set("Quiescing");
    release_owned_lease(&controller, &lease, Some(&recovery)).unwrap();
    assert!(
        controller
            .authority
            .read_owned_continuation(&project, &recovery, |authority| {
                authority.lease_is_current(&newer)
            })
            .unwrap()
    );
    recovery.revoke();
    assert!(
        controller
            .authority
            .read_owned_continuation(&project, &recovery, |authority| {
                authority.lease_is_current(&newer)
            })
            .is_err()
    );
}
