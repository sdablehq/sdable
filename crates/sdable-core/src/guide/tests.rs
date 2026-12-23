#![cfg(test)]
use super::*;

fn save(path: &Path, value: &GuideStore) {
    let identity =
        crate::managed_storage::Identity::project("project.guides", project().as_str(), 1);
    if path.exists() {
        let owner =
            crate::managed_storage::ManagedJson::<GuideStore>::open(path, identity, |candidate| {
                candidate.validate_storage(&project())
            })
            .unwrap();
        let revision = owner.snapshot().unwrap().revision;
        owner
            .update(&revision, |candidate| {
                *candidate = value.clone();
                Ok(())
            })
            .unwrap();
    } else {
        crate::managed_storage::ManagedJson::create(
            path,
            identity,
            value.clone(),
            |candidate: &GuideStore| candidate.validate_storage(&project()),
        )
        .unwrap();
    }
}

fn load(path: &Path) -> GuideStore {
    crate::managed_storage::read_current(
        path,
        &crate::managed_storage::Identity::project("project.guides", project().as_str(), 1),
        |candidate: &GuideStore| candidate.validate_storage(&project()),
    )
    .unwrap()
    .value
}

fn project() -> ProjectId {
    ProjectId::from("project:test".to_string())
}

fn change() -> ChangeId {
    ChangeId::from("change:test".to_string())
}

fn requirement() -> RequirementId {
    RequirementId::from("requirement:test".to_string())
}

fn create(store: &mut GuideStore) -> GuideRecord {
    store
        .create_draft(
            project(),
            Some(change()),
            Some(requirement()),
            GuideSource::HumanGuided,
            "Reach the Board".into(),
            "The Board columns and Change list are visible".into(),
        )
        .unwrap()
}

#[test]
fn accepted_experience_is_broad_and_persists_without_requirement_binding() {
    let mut store = GuideStore::default();
    let record = create(&mut store);
    assert_eq!(store.impacts_for_change(&change()).len(), 1);
    let accepted = store.accept_change(&project(), &change(), 42);
    assert_eq!(accepted[0].id, record.id);
    let active = store.accepted_for_project(&project());
    assert_eq!(
        active[0].body,
        "The Board columns and Change list are visible"
    );
    assert_eq!(active[0].accepted_at_ms, Some(42));
}

#[test]
fn editing_an_accepted_record_creates_a_draft_revision() {
    let mut store = GuideStore::default();
    let record = create(&mut store);
    store.accept_change(&project(), &change(), 42);
    let updated = store
        .update(
            &project(),
            &record.id,
            1,
            Some(ChangeId::from("change:next".to_string())),
            Some(RequirementId::from("requirement:next".to_string())),
            "Reach the Board".into(),
            "Board is visible".into(),
        )
        .unwrap();
    assert_eq!(updated.status, GuideStatus::Draft);
    assert_eq!(store.accepted_for_project(&project()).len(), 1);
    assert_eq!(store.for_project(&project()).len(), 2);
    let before = serde_json::to_value(&store).unwrap();
    let stale = store
        .update(
            &project(),
            &record.id,
            1,
            Some(change()),
            Some(requirement()),
            "Stale path".into(),
            "Board is visible".into(),
        )
        .unwrap_err();
    assert!(stale.is_rejection());
    assert!(
        stale
            .as_error()
            .to_string()
            .contains("stale Guide revision")
    );
    assert_eq!(serde_json::to_value(&store).unwrap(), before);
    let impact = store.impacts_for_change(&ChangeId::from("change:next".to_string()));
    assert_eq!(impact[0].disposition, GuideDisposition::Updated);
    assert_eq!(impact[0].guide_revision, 2);
}

#[test]
fn direct_human_maintenance_publishes_the_latest_revision() {
    let mut store = GuideStore::default();
    let draft = store
        .create_draft(
            project(),
            None,
            None,
            GuideSource::HumanGuided,
            "Reach the Board".into(),
            "Board is visible".into(),
        )
        .unwrap();
    store.accept_direct(&project(), &draft.id, 1, 42).unwrap();
    let revised = store
        .update(
            &project(),
            &draft.id,
            1,
            None,
            None,
            "Reach the Board".into(),
            "Board columns are visible".into(),
        )
        .unwrap();
    store
        .accept_direct(&project(), &draft.id, revised.revision, 43)
        .unwrap();
    let accepted = store.accepted_for_project(&project());
    assert_eq!(accepted.len(), 1);
    assert_eq!(accepted[0].revision, 2);
    assert_eq!(accepted[0].body, "Board columns are visible");
}

#[test]
fn direct_review_accepts_the_unchanged_draft_and_rejects_stale_or_repeated_requests() {
    let mut store = GuideStore::default();
    let initial = create(&mut store);
    store
        .accept_direct(&project(), &initial.id, initial.revision, 42)
        .unwrap();
    let draft = store
        .update(
            &project(),
            &initial.id,
            initial.revision,
            Some(ChangeId::from("change:next".to_string())),
            Some(RequirementId::from("requirement:next".to_string())),
            "Reach the Board".into(),
            "Use the new path".into(),
        )
        .unwrap();
    assert_eq!(
        store.accepted_for_project(&project())[0].revision,
        initial.revision
    );
    let before = store.clone();
    assert!(
        store
            .accept_direct(&project(), &draft.id, initial.revision, 43)
            .is_err()
    );
    assert!(
        store
            .accept_direct(
                &ProjectId::from("project:other".to_string()),
                &draft.id,
                draft.revision,
                43
            )
            .is_err()
    );
    assert_eq!(store, before);
    let reviewed = store
        .accept_direct(&project(), &draft.id, draft.revision, 43)
        .unwrap();
    assert_eq!(reviewed.revision, draft.revision);
    assert_eq!(reviewed.title, draft.title);
    assert_eq!(reviewed.body, draft.body);
    assert_eq!(reviewed.status, GuideStatus::Accepted);
    assert_eq!(store.accepted_for_project(&project())[0], reviewed);
    assert_eq!(
        store.impacts_for_change(&ChangeId::from("change:next".to_string())),
        before.impacts_for_change(&ChangeId::from("change:next".to_string()))
    );
    let after = store.clone();
    assert!(
        store
            .accept_direct(&project(), &draft.id, draft.revision, 44)
            .is_err()
    );
    assert_eq!(store, after);
}

#[test]
fn early_guide_review_does_not_conflict_with_change_accept_or_later_agent_revision() {
    let mut store = GuideStore::default();
    let draft = create(&mut store);
    let accepted = store
        .accept_direct(&project(), &draft.id, draft.revision, 42)
        .unwrap();
    let before = store.clone();
    assert!(store.accept_change(&project(), &change(), 43).is_empty());
    assert_eq!(store, before);
    assert_eq!(store.accepted_for_project(&project()), vec![accepted]);

    let next = store
        .update(
            &project(),
            &draft.id,
            draft.revision,
            Some(change()),
            Some(requirement()),
            "Reach the Board".into(),
            "Use the revised path".into(),
        )
        .unwrap();
    assert_eq!(next.status, GuideStatus::Draft);
    assert_eq!(
        store.accepted_for_project(&project())[0].revision,
        draft.revision
    );
    let accepted_at_completion = store.accept_change(&project(), &change(), 44);
    assert_eq!(accepted_at_completion.len(), 1);
    assert_eq!(accepted_at_completion[0].revision, next.revision);
    assert_eq!(accepted_at_completion[0].body, next.body);
}

#[test]
fn independent_revision_does_not_inherit_an_older_change_owner() {
    let mut store = GuideStore::default();
    let first = create(&mut store);
    store
        .accept_direct(&project(), &first.id, first.revision, 42)
        .unwrap();

    let independent = store
        .update(
            &project(),
            &first.id,
            first.revision,
            None,
            None,
            "Reach the Board".into(),
            "Try a new path".into(),
        )
        .unwrap();
    assert_eq!(independent.created_change_id, None);
    assert!(store.accept_change(&project(), &change(), 43).is_empty());
    assert_eq!(
        store.for_project(&project()).last().unwrap().status,
        GuideStatus::Draft
    );

    store
        .records
        .get_mut(&first.id)
        .unwrap()
        .last_mut()
        .unwrap()
        .created_change_id = Some(change());
    assert!(store.accept_change(&project(), &change(), 44).is_empty());

    let next_change = ChangeId::from("change:next".to_string());
    let linked = store
        .update(
            &project(),
            &first.id,
            independent.revision,
            Some(next_change.clone()),
            Some(requirement()),
            "Reach the Board".into(),
            "Use the reviewed path".into(),
        )
        .unwrap();
    assert_eq!(linked.created_change_id, Some(next_change.clone()));
    assert!(store.accept_change(&project(), &change(), 44).is_empty());
    assert_eq!(store.accept_change(&project(), &next_change, 45).len(), 1);
}

#[test]
fn deletion_removes_active_knowledge_but_preserves_change_history() {
    let mut store = GuideStore::default();
    let record = create(&mut store);
    store.accept_change(&project(), &change(), 42);
    store
        .delete(
            &project(),
            &record.id,
            1,
            Some((
                ChangeId::from("change:delete".to_string()),
                RequirementId::from("requirement:delete".to_string()),
            )),
        )
        .unwrap();
    assert!(store.accepted_for_project(&project()).is_empty());
    let history = store.impacts_for_change(&ChangeId::from("change:delete".to_string()));
    assert_eq!(history[0].disposition, GuideDisposition::Deleted);
    assert_eq!(history[0].snapshot.id, record.id);
}

#[test]
fn current_catalog_and_inflight_use_preserve_their_own_accepted_revisions() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("guide.json");
    let mut store = GuideStore::default();
    let record = create(&mut store);
    store.accept_direct(&project(), &record.id, 1, 42).unwrap();
    save(&path, &store);
    let mut store = load(&path);
    let loaded = store.accepted_for_project(&project());
    assert_eq!(
        loaded[0].body,
        "The Board columns and Change list are visible"
    );
    let other = ProjectId::from("project:other".to_string());
    assert!(store.accepted_for_project(&other).is_empty());
    assert!(
        store
            .record_use(&other, change(), requirement(), &record.id, 1)
            .is_err()
    );
    store
        .record_use(&project(), change(), requirement(), &record.id, 1)
        .unwrap();
    let revised = store
        .update(
            &project(),
            &record.id,
            1,
            None,
            None,
            "Reach prepared Board".into(),
            "Board columns are visible".into(),
        )
        .unwrap();
    assert_eq!(store.accepted_for_project(&project())[0].revision, 1);
    assert!(
        store
            .record_use(
                &project(),
                change(),
                requirement(),
                &record.id,
                revised.revision
            )
            .is_err()
    );
    store
        .record_use(&project(), change(), requirement(), &record.id, 1)
        .unwrap();
    store
        .accept_direct(&project(), &record.id, revised.revision, 43)
        .unwrap();
    save(&path, &store);
    let mut store = load(&path);
    let before = store.impacts_for_change(&change());
    let in_flight = store
        .record_use(&project(), change(), requirement(), &record.id, 1)
        .unwrap();
    assert_eq!(in_flight.guide_revision, 1);
    assert_eq!(in_flight.snapshot.body, record.body);
    assert_eq!(in_flight.snapshot.status, GuideStatus::Accepted);
    assert_eq!(store.impacts_for_change(&change()).len(), before.len() + 1);
    let current = store.accepted_for_project(&project()).remove(0);
    assert_eq!(current.revision, revised.revision);
    store
        .record_use(
            &project(),
            change(),
            requirement(),
            &record.id,
            current.revision,
        )
        .unwrap();
    store
        .delete(&project(), &record.id, current.revision, None)
        .unwrap();
    let history = store.impacts_for_change(&change());
    assert!(
        store
            .record_use(
                &project(),
                change(),
                requirement(),
                &record.id,
                current.revision
            )
            .is_err()
    );
    assert_eq!(store.impacts_for_change(&change()), history);
    assert!(history.iter().any(|impact| impact.guide_revision == 1));
    assert!(store.accepted_for_project(&project()).is_empty());
}

#[test]
fn persistence_round_trip_keeps_active_and_historical_records() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("guide.json");
    let mut store = GuideStore::default();
    create(&mut store);
    store.accept_change(&project(), &change(), 42);
    save(&path, &store);
    assert_eq!(load(&path).accepted_for_project(&project()).len(), 1);
}

#[test]
fn sqlite_directory_keeps_accepted_titles_and_checks_project_and_envelope() {
    use crate::{
        configuration_storage::SqliteConfiguration,
        managed_storage::StorageError,
        project_storage::ProjectDatabase,
    };

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("project.sqlite3");
    ProjectDatabase::create(&path, &project()).unwrap();
    let guides = SqliteConfiguration::<GuideStore>::open(
        &path,
        GuideStore::storage_identity(&project()),
        |store| store.validate_storage(&project()),
    )
    .unwrap();
    let mut store = GuideStore::default();
    let record = create(&mut store);
    store.accept_change(&project(), &change(), 42);
    store
        .update(
            &project(),
            &record.id,
            1,
            None,
            None,
            "Draft title".into(),
            "New body".into(),
        )
        .unwrap();
    create(&mut store);
    guides
        .update(&guides.snapshot().unwrap().revision, |value| {
            *value = store;
            Ok(())
        })
        .unwrap();
    assert_eq!(
        guides.accepted_guide_directory(&project()).unwrap(),
        vec![GuideDirectoryEntry {
            id: record.id,
            title: record.title,
        }]
    );
    let other = ProjectId::from("project:other".to_owned());
    assert!(guides.accepted_guide_directory(&other).is_err());
    let db = ProjectDatabase::open(&path, &project()).unwrap();
    db.execute(
        "UPDATE configuration_values SET envelope=CAST(json_set(CAST(envelope AS TEXT),
         '$.owner.projectId',?1) AS BLOB) WHERE kind='project.guides'",
        [other.as_str()],
    )
    .unwrap();
    let error = guides.accepted_guide_directory(&project()).unwrap_err();
    assert!(matches!(error.root_failure(), StorageError::Corrupt(_)));
}
