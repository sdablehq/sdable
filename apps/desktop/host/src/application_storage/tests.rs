#![cfg(test)]
use super::*;
use sdable_core::principle::{PrincipleApplication, PrincipleScope, PrincipleStore};

fn application_principles(root: &Path) -> PrincipleStore {
    let db = Connection::open(database_path(root)).unwrap();
    let value = configuration::read_value(&db, &ApplicationStore::Principles.current_identity())
        .unwrap()
        .value;
    serde_json::from_value(value).unwrap()
}

#[test]
fn clean_install_seeds_one_global_eli5_and_restart_preserves_it() {
    let dir = tempfile::tempdir().unwrap();
    prepare_application(dir.path(), &mut |_| Ok(())).unwrap();
    let seeded = application_principles(dir.path());
    assert_eq!(seeded.records().len(), 1);
    let principle = &seeded.records()[0];
    assert_eq!(principle.title, "ELI5");
    assert_eq!(
        principle.content,
        "Talk to me ELI5 by default and go deeper if I ask."
    );
    assert_eq!(principle.scope, PrincipleScope::Global);
    assert_eq!(principle.application, PrincipleApplication::Base);
    assert_eq!(principle.revision, 1);

    prepare_application(dir.path(), &mut |_| Ok(())).unwrap();
    assert_eq!(
        application_principles(dir.path()).records(),
        seeded.records()
    );
}

#[test]
fn reopening_existing_application_keeps_user_edited_initial_principle() {
    let dir = tempfile::tempdir().unwrap();
    prepare_application(dir.path(), &mut |_| Ok(())).unwrap();
    let owner = crate::config_store::principle_fixture(&database_path(dir.path()));
    let mut read = owner.lock().unwrap();
    let snapshot = read.view();
    let key = snapshot.data.records()[0].key.clone();
    let mut edited = snapshot.data;
    edited
        .update(
            &sdable_core::ProjectId::from("project:any".to_string()),
            &key,
            1,
            PrincipleScope::Global,
            PrincipleApplication::Optional,
            "Renamed ELI5".into(),
            "Edited initial content.".into(),
        )
        .unwrap();
    read.commit(edited).unwrap();
    drop(read);
    drop(owner);
    prepare_application(dir.path(), &mut |_| Ok(())).unwrap();
    let reopened = application_principles(dir.path());
    assert_eq!(reopened.records().len(), 1);
    assert_eq!(reopened.records()[0].title, "Renamed ELI5");
    assert_eq!(reopened.records()[0].content, "Edited initial content.");
    assert_eq!(
        reopened.records()[0].application,
        PrincipleApplication::Optional
    );
}

#[test]
fn interrupted_first_install_retry_seeds_exactly_one_initial_principle() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    assert!(
        prepare_application(root, &mut |phase| {
            if phase == PreparationPhase::Publish {
                Err(PREPARATION_SCOPE.message("publication interrupted"))
            } else {
                Ok(())
            }
        })
        .is_err()
    );
    assert!(!database_path(root).exists());
    prepare_application(root, &mut |_| Ok(())).unwrap();
    let seeded = application_principles(root);
    assert_eq!(seeded.records().len(), 1);
    assert_eq!(seeded.records()[0].title, "ELI5");
    assert_eq!(seeded.records()[0].application, PrincipleApplication::Base);
}

#[test]
fn clean_install_creates_one_prepared_database_and_second_start_is_read_only() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(
        inspect_activation(dir.path()).unwrap(),
        sdable_core::storage_compatibility::CompatibilityClass::Missing
    );
    assert!(fs::read_dir(dir.path()).unwrap().next().is_none());
    prepare_application(dir.path(), &mut |_| Ok(())).unwrap();
    assert!(is_current(dir.path()).unwrap());
    let before = fs::read(database_path(dir.path())).unwrap();
    prepare_application(dir.path(), &mut |_| Ok(())).unwrap();
    assert_eq!(before, fs::read(database_path(dir.path())).unwrap());
    assert!(!dir.path().join("preferences.json").exists());
}

#[test]
fn activated_copy_with_a_retained_legacy_source_reopens_without_rewriting_it() {
    let original = tempfile::tempdir().unwrap();
    prepare_application(original.path(), &mut |_| Ok(())).unwrap();
    let copy = tempfile::tempdir().unwrap();
    let files = [
        "state/app.sqlite3",
        "state/migrations/application.json",
        "projects.json",
    ];
    fs::create_dir_all(copy.path().join("state/migrations")).unwrap();
    for file in files {
        fs::copy(original.path().join(file), copy.path().join(file)).unwrap();
    }
    let legacy_path = copy.path().join("reachability.json");
    let retained = br#"{"entries":[]}"#;
    fs::write(&legacy_path, retained).unwrap();

    prepare_application(copy.path(), &mut |_| Ok(())).unwrap();

    for file in files {
        assert_eq!(
            fs::read(copy.path().join(file)).unwrap(),
            fs::read(original.path().join(file)).unwrap()
        );
    }
    assert_eq!(fs::read(legacy_path).unwrap(), retained);
}

#[test]
fn completed_historical_activation_keeps_its_receipt_and_requires_its_barrier() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    prepare_application(root, &mut |_| Ok(())).unwrap();
    let mut historical = persistence::read_receipt(&receipt_path(root))
        .unwrap()
        .unwrap();
    historical.version = 2;
    historical.target_layout = 6;
    historical.step_checksum = "historical executor".into();
    historical
        .sources
        .insert("app.projects".into(), Some("historical source".into()));
    persistence::save_receipt(&receipt_path(root), &historical).unwrap();
    let receipt = fs::read(receipt_path(root)).unwrap();
    let database = fs::read(database_path(root)).unwrap();
    prepare_application(root, &mut |_| Ok(())).unwrap();
    fs::remove_file(ApplicationStore::Projects.path(root)).unwrap();
    assert!(prepare_application(root, &mut |_| Ok(())).is_err());
    assert_eq!(fs::read(receipt_path(root)).unwrap(), receipt);
    assert_eq!(fs::read(database_path(root)).unwrap(), database);
}

#[test]
fn application_layout_rejects_unknown_objects_without_rewriting_them() {
    let dir = tempfile::tempdir().unwrap();
    prepare_application(dir.path(), &mut |_| Ok(())).unwrap();
    let db = Connection::open(database_path(dir.path())).unwrap();
    db.execute_batch("CREATE TABLE unregistered_authority(value TEXT); INSERT INTO unregistered_authority VALUES('preserve');").unwrap();
    drop(db);
    let before = fs::read(database_path(dir.path())).unwrap();
    assert!(
        prepare_application(dir.path(), &mut |_| Ok(()))
            .unwrap_err()
            .to_string()
            .contains("unsupported or missing objects")
    );
    assert_eq!(fs::read(database_path(dir.path())).unwrap(), before);
}

#[test]
fn unpromoted_development_application_layout_is_rejected_without_rewrite() {
    let dir = tempfile::tempdir().unwrap();
    prepare_application(dir.path(), &mut |_| Ok(())).unwrap();
    let database = database_path(dir.path());
    let db = Connection::open(&database).unwrap();
    db.pragma_update(None, "user_version", 6).unwrap();
    drop(db);
    let before = fs::read(&database).unwrap();
    let error = prepare_application(dir.path(), &mut |_| Ok(())).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("Unsupported application database layout 6")
    );
    assert_eq!(fs::read(&database).unwrap(), before);
}

#[test]
fn first_open_preserves_development_sources_and_rejects_import() {
    for name in [
        "projects.json",
        "preferences.json",
        "agents.json",
        "preview-runtime/runtime-foundations.json",
        "project-removals.sqlite3",
        "authority.sqlite3",
        "sessions.sqlite3",
        "runtime.json",
        "reachability.json",
        "guide.json",
        "guides.json",
        "projects/retained/data",
        ".project-removals.sqlite3.maintenance-removal-upgrade-original.json",
    ] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let retained: &[u8] = if name == "projects.json" {
            br#"{"projects":[]}"#
        } else {
            b"retained"
        };
        fs::write(&path, retained).unwrap();
        assert!(
            prepare_application(dir.path(), &mut |_| Ok(())).is_err(),
            "{name}"
        );
        assert!(!database_path(dir.path()).exists(), "{name}");
        assert!(!receipt_path(dir.path()).exists(), "{name}");
        assert_eq!(fs::read(path).unwrap(), retained);
    }
}

#[test]
fn activated_application_rejects_a_different_generation_or_a_damaged_database() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    prepare_application(root, &mut |_| Ok(())).unwrap();
    let original_receipt = fs::read(receipt_path(root)).unwrap();
    let original_barrier = fs::read(ApplicationStore::Projects.path(root)).unwrap();
    let database = database_path(root);
    let other = Revision::fresh().unwrap();
    Connection::open(&database)
        .unwrap()
        .execute(
            "UPDATE application_layout SET generation = ?1",
            [other.as_str()],
        )
        .unwrap();
    let replaced = fs::read(&database).unwrap();
    let failure = prepare_application(root, &mut |_| Ok(())).unwrap_err();
    assert!(failure.to_string().contains("generation mismatch"));
    assert_eq!(fs::read(&database).unwrap(), replaced);
    fs::write(&database, b"damaged SQLite header").unwrap();
    assert!(prepare_application(root, &mut |_| Ok(())).is_err());
    assert_eq!(fs::read(database).unwrap(), b"damaged SQLite header");
    assert_eq!(fs::read(receipt_path(root)).unwrap(), original_receipt);
    assert_eq!(
        fs::read(ApplicationStore::Projects.path(root)).unwrap(),
        original_barrier
    );
}

#[test]
fn lost_publish_acknowledgement_settles_the_original_generation() {
    let dir = tempfile::tempdir().unwrap();
    prepare_application(dir.path(), &mut |_| Ok(())).unwrap();
    let mut receipt = persistence::read_receipt(&receipt_path(dir.path()))
        .unwrap()
        .unwrap();
    let bytes = fs::read(database_path(dir.path())).unwrap();
    receipt.completed = false;
    persistence::save_receipt(&receipt_path(dir.path()), &receipt).unwrap();
    prepare_application(dir.path(), &mut |_| Ok(())).unwrap();
    assert_eq!(bytes, fs::read(database_path(dir.path())).unwrap());
    assert!(
        persistence::read_receipt(&receipt_path(dir.path()))
            .unwrap()
            .unwrap()
            .completed
    );
}

#[test]
fn interrupted_first_install_resumes_its_generation_and_preserves_the_phase_error() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let injected = PREPARATION_SCOPE.message("publication interrupted");
    let failure = prepare_application(root, &mut |phase| {
        if phase == PreparationPhase::Publish {
            Err(injected.clone())
        } else {
            Ok(())
        }
    })
    .unwrap_err();
    assert_eq!(failure.code, injected.code);
    assert!(
        failure
            .diagnostic_data()
            .to_string()
            .contains("publication interrupted")
    );
    let pending = persistence::read_receipt(&receipt_path(root))
        .unwrap()
        .unwrap();
    let receipt_before = fs::read(receipt_path(root)).unwrap();
    assert_eq!(
        inspect_activation(root).unwrap(),
        sdable_core::storage_compatibility::CompatibilityClass::Pending
    );
    assert_eq!(fs::read(receipt_path(root)).unwrap(), receipt_before);
    assert!(!pending.completed);
    assert!(!database_path(root).exists());
    prepare_application(root, &mut |_| Ok(())).unwrap();
    assert_eq!(
        validate_database(&database_path(root)).unwrap(),
        pending.request
    );
}

#[test]
fn unfinished_old_requests_are_preserved_in_their_original_environment() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    prepare_application(root, &mut |_| Ok(())).unwrap();
    let path = receipt_path(root);
    let mut receipt = persistence::read_receipt(&path).unwrap().unwrap();
    receipt
        .sources
        .insert("app.projects".into(), Some("original digest".into()));
    let before = fs::read(database_path(root)).unwrap();
    for restoring in [false, true] {
        receipt.completed = restoring;
        receipt.restore_started = restoring;
        persistence::save_receipt(&path, &receipt).unwrap();
        let original = fs::read(&path).unwrap();
        assert!(prepare_application(root, &mut |_| Ok(())).is_err());
        assert_eq!(fs::read(&path).unwrap(), original);
        assert_eq!(fs::read(database_path(root)).unwrap(), before);
    }
}
