#![cfg(test)]
use super::*;
use crate::control_plane::{behavior::BehaviorController, project_handle::ProjectLifecycle};
use sdable_core::{
    ProjectId,
    principle::{PrincipleApplication, PrincipleStore, basis_fingerprint},
    project_storage::{ProjectDatabase, upgrade},
};
use serde_json::json;

pub(super) fn strip_later_project_layouts(db: &Connection) {
    db.execute_batch(
        "ALTER TABLE change_definitions DROP COLUMN draft_originals_json;
         DROP VIEW idea_sessions;
         DROP TABLE idea_batches; DROP TABLE idea_queue_state;
         DROP TABLE idea_receipts; DROP TABLE idea_fingerprints;
         DROP TABLE idea_threads; DROP TABLE idea_exclusions;
         DROP TABLE idea_links; DROP TABLE idea_members;
         DROP TABLE idea_provenance; DROP TABLE idea_topics;
         DROP TABLE idea_sources; DROP TABLE idea_points;
         DROP TABLE project_upgrade_archive;
         ALTER TABLE change_requirements RENAME TO latest_requirements;
         CREATE TABLE change_requirements (
    id TEXT PRIMARY KEY NOT NULL,
    change_id TEXT NOT NULL REFERENCES changes(id),
    ordinal INTEGER NOT NULL CHECK(ordinal >= 0),
    kind TEXT NOT NULL CHECK(kind IN ('openSpec','visualResult')),
    spec TEXT NOT NULL,
    operation TEXT NOT NULL CHECK(operation IN ('added','modified','removed')),
    content TEXT NOT NULL,
    scenarios_json TEXT NOT NULL CHECK((json_valid(scenarios_json) AND json_type(scenarios_json)='array')),
    content_fingerprint TEXT NOT NULL,
    UNIQUE(change_id, ordinal)
) STRICT;
         INSERT INTO change_requirements SELECT * FROM latest_requirements;
         DROP TABLE latest_requirements;
         DROP TABLE exploration_dispatches;
         DROP TABLE exploration_workspace_files; DROP TABLE exploration_workspaces;
         DROP TABLE IF EXISTS exploration_change_origins;
         DROP TABLE IF EXISTS exploration_prior_changes;
         DROP TABLE IF EXISTS exploration_change_homes;
         DROP TABLE IF EXISTS exploration_experiment_homes;
         DROP VIEW IF EXISTS related_space_changes; DROP TABLE IF EXISTS experiment_changes; DROP TABLE IF EXISTS experiment_spaces; DROP TABLE IF EXISTS change_spaces;
         DROP TABLE exploration_steps; DROP TABLE exploration_files;
         DROP TABLE exploration_blobs; DROP TABLE exploration_holds;
         DROP TABLE exploration_editions; DROP TABLE exploration_works;
         DROP TABLE exploration_experiments;
         DROP TRIGGER exploration_before_rewrite; DROP TRIGGER exploration_before_remove;
         DROP TABLE exploration_receipts;
         DROP TABLE exploration_consultations;
         DROP TABLE exploration_activity;
         DROP TABLE exploration_notes;
         DROP TABLE exploration_prefix;
         DROP TABLE exploration_images;
         DROP TABLE exploration_versions;
         DROP TABLE exploration_sessions;
         DROP TABLE exploration_spaces;
         DROP TABLE exploration_profiles;
         DROP TABLE session_history_references;
         DROP TABLE session_history_images;
         DROP TABLE session_history_gaps;
         DROP TABLE session_history;",
    )
    .unwrap();
}

fn sequential(path: &Path, project: Option<&ProjectId>, records: serde_json::Value) {
    let db = Connection::open(path).unwrap();
    let identity = project
        .map(PrincipleStore::storage_identity)
        .unwrap_or_else(PrincipleStore::global_storage_identity);
    let mut snapshot = configuration::read_value(&db, &identity).unwrap();
    snapshot.value = json!({"nextId":7,"principles":records});
    configuration::write_snapshot(&db, &identity, &snapshot).unwrap();
    if project.is_some() {
        strip_later_project_layouts(&db);
    }
    db.pragma_update(None, "user_version", if project.is_some() { 10 } else { 1 })
        .unwrap();
}

fn migrated(root: &Path, path: &Path, project: &ProjectId) -> BehaviorController {
    prepare_application(root, &mut |_| Ok(())).unwrap();
    let mut db = Connection::open(path).unwrap();
    for step in upgrade::STEPS {
        if upgrade::version(&db).unwrap() == step.from {
            upgrade::migrate(&mut db, project, step).unwrap();
        }
    }
    drop(db);
    let controller = BehaviorController::new(
        crate::config_store::principle_fixture(&database_path(root)),
        root.join("global-principles.json"),
        None,
    );
    let lifecycle = ProjectLifecycle::preparing();
    lifecycle.set("Activating");
    controller
        .register_with_lifecycle(
            project,
            path.into(),
            root.join("principles.transfer.json"),
            lifecycle.clone(),
        )
        .unwrap();
    controller
        .recover_transfers_for_activation(project, &lifecycle)
        .unwrap();
    lifecycle.set("Active");
    controller
}

#[test]
fn reused_project_number_keeps_both_rules_and_binds_old_references_only_to_the_original() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let path = root.join("project.sqlite3");
    let project = ProjectId::from("project:test".to_owned());
    prepare_application(root, &mut |_| Ok(())).unwrap();
    ProjectDatabase::create(&path, &project).unwrap();
    let key = "principle:project:project:test:7";
    let original = json!({"key":key,"title":"Original","content":"Previous","revision":2,"application":"optional","scope":{"kind":"global"}});
    let reused = json!({"key":key,"title":"New","content":"Other","revision":1,"application":"base","scope":{"kind":"project","projectId":project.as_str()}});
    sequential(&database_path(root), None, json!([original]));
    sequential(&path, Some(&project), json!([reused]));
    assert_eq!(
        inspect_activation(root).unwrap(),
        sdable_core::storage_compatibility::CompatibilityClass::Upgradeable
    );
    let controller = migrated(root, &path, &project);
    let view = controller.snapshot(&project).unwrap();
    assert_eq!(view.records().len(), 2);
    let old = &view.records()[0];
    let new = &view.records()[1];
    assert_ne!(old.key, new.key);
    assert!(old.matches_key(key));
    assert!(!new.matches_key(key));
    assert_eq!(
        view.selected_optional_keys(&project, &[key.into(), old.key.clone()])
            .unwrap(),
        [old.key.clone()]
    );
    assert_eq!(
        basis_fingerprint("catalog", std::slice::from_ref(old)),
        basis_fingerprint("catalog", &[serde_json::from_value(original).unwrap()])
    );
    drop(controller);
    let reopened = migrated(root, &path, &project);
    assert_eq!(reopened.snapshot(&project).unwrap(), view);
    let moved = reopened
        .update_principle(
            &project,
            &old.key,
            2,
            "project",
            PrincipleApplication::Optional,
            old.title.clone(),
            old.content.clone(),
        )
        .unwrap();
    assert_eq!(moved.key, old.key);
    assert!(moved.matches_key(key));
    reopened.delete_principle(&project, &old.key, 3).unwrap();
    assert!(
        reopened
            .snapshot(&project)
            .unwrap()
            .selected_optional_keys(&project, &[key.into()])
            .is_err()
    );
}

#[test]
fn invalid_source_preserves_the_application_and_does_not_seed_or_rekey() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    prepare_application(root, &mut |_| Ok(())).unwrap();
    let path = database_path(root);
    sequential(
        &path,
        None,
        json!([{"key":"principle:1","title":"Bad","content":"Invalid","revision":0,"application":"base","scope":{"kind":"global"}}]),
    );
    let bytes = fs::read(&path).unwrap();
    assert!(prepare_application(root, &mut |_| Ok(())).is_err());
    assert_eq!(fs::read(path).unwrap(), bytes);
}

#[test]
fn failed_project_rekey_rolls_back_then_retry_preserves_the_committed_identity() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("project.sqlite3");
    let project = ProjectId::from("project:retry".to_owned());
    ProjectDatabase::create(&path, &project).unwrap();
    sequential(
        &path,
        Some(&project),
        json!([{
            "key":"principle:6","title":"Local","content":"Unchanged","revision":3,
            "application":"optional","scope":{"kind":"project","projectId":project.as_str()}
        }]),
    );
    let mut db = Connection::open(&path).unwrap();
    let identity = PrincipleStore::storage_identity(&project);
    let original = configuration::read_value(&db, &identity).unwrap();
    db.execute_batch(
        "CREATE TEMP TRIGGER abort_conversion AFTER UPDATE ON configuration_values
        BEGIN SELECT RAISE(ABORT, 'interrupted'); END;",
    )
    .unwrap();
    assert!(upgrade::migrate(&mut db, &project, &upgrade::PRINCIPLE_KEY_STEP).is_err());
    assert_eq!(upgrade::version(&db).unwrap(), 10);
    assert_eq!(
        configuration::read_value(&db, &identity).unwrap().value,
        original.value
    );
    db.execute_batch("DROP TRIGGER abort_conversion").unwrap();
    upgrade::migrate(&mut db, &project, &upgrade::PRINCIPLE_KEY_STEP).unwrap();
    let committed = configuration::read_value(&db, &identity).unwrap();
    assert_eq!(committed.revision, original.revision);
    assert_eq!(committed.value["principles"][0]["legacyKey"], "principle:6");
    assert_eq!(committed.value["principles"][0]["revision"], 3);
    upgrade::migrate(&mut db, &project, &upgrade::PRINCIPLE_KEY_STEP).unwrap();
    assert_eq!(
        configuration::read_value(&db, &identity).unwrap().value,
        committed.value
    );
}
