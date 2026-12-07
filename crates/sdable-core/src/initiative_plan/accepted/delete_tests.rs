#![cfg(test)]
use super::*;
use crate::authority::cleanup::{CleanupKind, CleanupStep};

#[test]
fn delete_settlement_unlinks_membership_atomically_and_replays_after_retry() {
    let fixture = Fixture::new("delete-member");
    let target = fixture.change("target", "Member to delete");
    let successor = fixture.change("successor", "Successor");
    let predecessor = fixture.change("predecessor", "Predecessor");
    let draft = fixture.create(
        "draft",
        &InitiativePlanTarget::Create,
        &[
            change_member(&predecessor, &[]),
            change_member(&target, &[predecessor.as_str()]),
            change_member(&successor, &[target.as_str(), predecessor.as_str()]),
        ],
    );
    let original = fixture.confirm(
        "confirm",
        &draft,
        &[&target, &successor, &predecessor]
            .map(|id| (id.as_str().to_owned(), id.as_str().to_owned())),
    );
    let plans = fixture.repository();
    let update = |command_id: &str, members: &[InitiativeMember]| {
        plans
            .update_initiative(InitiativeUpdate {
                command_id,
                initiative_id: &original.initiative_id,
                title: &original.title,
                description: &original.description,
                members,
                basis: None,
            })
            .unwrap()
    };
    let expected = update(
        "manual-removal",
        &[
            accepted(predecessor.as_str(), &[]),
            accepted(successor.as_str(), &[predecessor.as_str()]),
        ],
    );
    let manual_membership = plans.initiative_for_change(target.as_str()).unwrap();
    assert_eq!(update("restore", &original.members), original);
    let change = fixture.record(&target);
    let open = || AuthorityRepository::open_project(&fixture.database, &fixture.project).unwrap();
    let mut repository = open();
    let admitted = repository
        .update_change(&fixture.project, &target, &[], &[], |store| {
            let request = store.begin_cleanup(
                &fixture.project,
                &target,
                change.revision,
                CleanupKind::Delete,
            )?;
            for step in CleanupStep::ORDER {
                store.acknowledge_cleanup_step(&request.key(), step)?;
            }
            Ok(store.cleanup_request(&request.key()).unwrap())
        })
        .unwrap();
    let key = admitted.key();
    let settle = |repository: &mut AuthorityRepository| {
        repository.update_change(&fixture.project, &target, &[], &[], |store| {
            Ok(store.finish_cleanup(&key)?)
        })
    };
    repository
        .configure_test_writer(
            "CREATE TEMP TRIGGER reject_membership_delete BEFORE DELETE ON main.initiative_membership
             BEGIN SELECT RAISE(ABORT, 'membership write failed'); END;",
        )
        .unwrap();
    let result = settle(&mut repository);
    assert!(
        result.as_ref().is_err_and(|error| error
            .as_error()
            .to_string()
            .contains("membership write failed")),
        "expected membership write failure, got {result:?}"
    );
    drop(repository);
    let mut repository = open();
    assert_eq!(fixture.record(&target), change);
    assert_eq!(
        plans.read_initiative(&original.initiative_id).unwrap(),
        original
    );
    assert_eq!(
        plans
            .initiative_for_change(target.as_str())
            .unwrap()
            .as_deref(),
        Some(original.initiative_id.as_str())
    );
    repository
        .configure_test_writer("DROP TRIGGER reject_membership_delete")
        .unwrap();
    let retry = repository
        .update_change(&fixture.project, &target, &[], &[], |store| {
            Ok(store.begin_cleanup(
                &fixture.project,
                &target,
                change.revision,
                CleanupKind::Delete,
            )?)
        })
        .unwrap();
    assert_eq!(retry, admitted);
    let deleted = settle(&mut repository).unwrap();
    assert_eq!(fixture.record(&target).stage, Stage::Cancelled);
    assert_eq!(
        plans.read_initiative(&original.initiative_id).unwrap(),
        expected
    );
    assert_eq!(
        plans.initiative_for_change(target.as_str()).unwrap(),
        manual_membership
    );
    assert_eq!(
        plans
            .initiative_for_change(successor.as_str())
            .unwrap()
            .as_deref(),
        Some(original.initiative_id.as_str())
    );
    assert_eq!(settle(&mut repository).unwrap(), deleted);
}
