#![cfg(test)]
use super::*;
use crate::config_store::ConfigurationStore;
use sdable_core::project_storage::{ProjectDataPaths, ProjectRemovalStore};

pub(crate) struct IntakeFixture {
    pub(crate) root: tempfile::TempDir,
    pub(crate) source: PathBuf,
    pub(crate) registry: ConfigurationStore<ProjectRegistry>,
    pub(crate) removals: Mutex<ProjectRemovalStore>,
    pub(crate) git: Arc<crate::git::Git>,
}
impl IntakeFixture {
    pub(crate) fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("source");
        std::fs::create_dir(&source).unwrap();
        std::fs::write(source.join("user.txt"), b"keep source").unwrap();
        let app = root.path().join("app.sqlite3");
        let registry = ConfigurationStore::fixture(
            &app,
            ProjectRegistry::storage_identity(),
            ProjectRegistry::default(),
            ProjectRegistry::validate_storage,
        )
        .unwrap();
        let db = rusqlite::Connection::open(&app).unwrap();
        sdable_core::project_storage::initialize_removal_schema(&db).unwrap();
        let removals = Mutex::new(ProjectRemovalStore::open(&app).unwrap());
        Self {
            git: crate::git::Git::new(crate::control_plane::process::command_executor()),
            root,
            source,
            registry,
            removals,
        }
    }
    pub(crate) fn managed(&self) -> PathBuf {
        self.root.path().join("managed")
    }
    pub(crate) fn register(&self, consent: bool) -> Result<Project, crate::response::AppError> {
        register_source(
            &self.git.session(),
            &self.registry,
            &self.removals,
            &self.managed(),
            &self.source,
            consent,
        )
    }
    pub(crate) fn user_bytes(&self) -> Vec<u8> {
        std::fs::read(self.source.join("user.txt")).unwrap()
    }
}

#[test]
fn consent_and_unknown_control_rejection_preserve_source_without_git_effects() {
    let fixture = IntakeFixture::new();
    assert!(fixture.register(false).is_err());
    assert!(!fixture.source.join(".git").exists());
    std::fs::create_dir(fixture.source.join(".sdable")).unwrap();
    std::fs::write(fixture.source.join(".sdable/unknown"), b"other owner").unwrap();
    assert!(fixture.register(true).is_err());
    assert_eq!(
        std::fs::read(fixture.source.join(".sdable/unknown")).unwrap(),
        b"other owner"
    );
    assert!(!fixture.source.join(".git").exists());
    assert!(!fixture.managed().exists());
    assert!(fixture.registry.lock().unwrap().projects().is_empty());
    assert_eq!(fixture.user_bytes(), b"keep source");
}

#[test]
fn first_registration_excludes_control_files_in_new_and_existing_git_repositories() {
    for existing in [false, true] {
        let fixture = IntakeFixture::new();
        let exclude = fixture.source.join(".git/info/exclude");
        let user_rule = b"# preserve the user rule\n/user-local";
        if existing {
            fixture
                .git
                .session()
                .initialize(&fixture.source, true)
                .unwrap();
            std::fs::write(&exclude, user_rule).unwrap();
        }
        let project = fixture.register(true).unwrap();
        let rules = std::fs::read(&exclude).unwrap();
        if existing {
            assert!(rules.starts_with(user_rule));
        }
        assert!(rules.ends_with(b"/.sdable/\n"));
        assert!(project.sdable_path.join("manifest.json").is_file());
        assert!(!fixture.source.join(".gitignore").exists());
        let observation = fixture
            .git
            .session()
            .observe_settled_checkout(&fixture.source)
            .unwrap();
        assert!(observation.untracked.contains(&PathBuf::from("user.txt")));
        assert!(
            !observation
                .untracked
                .iter()
                .any(|path| path.starts_with(".sdable"))
        );
        assert_eq!(fixture.register(true).unwrap(), project);
        assert_eq!(std::fs::read(&exclude).unwrap(), rules);
    }
}

#[test]
fn registration_retries_after_conflicting_project_ignore_is_resolved() {
    let fixture = IntakeFixture::new();
    let ignore = fixture.source.join(".gitignore");
    std::fs::write(&ignore, b"!/.sdable/\n").unwrap();
    assert!(fixture.register(true).is_err());
    assert!(fixture.registry.lock().unwrap().projects().is_empty());
    assert!(!fixture.source.join(".sdable").exists());
    assert_eq!(std::fs::read(&ignore).unwrap(), b"!/.sdable/\n");
    let exclude = fixture.source.join(".git/info/exclude");
    let rules = std::fs::read(&exclude).unwrap();
    std::fs::remove_file(&ignore).unwrap();
    assert!(fixture.register(true).is_ok());
    assert_eq!(std::fs::read(&exclude).unwrap(), rules);
}

#[test]
fn data_preparation_failure_keeps_effects_and_retry_uses_same_identity() {
    let fixture = IntakeFixture::new();
    let prepared = prepare_registration_resources(
        &fixture.git.session(),
        &fixture.source,
        &fixture.managed(),
        true,
        true,
    )
    .unwrap();
    let control = std::fs::read(prepared.sdable_path.join("manifest.json")).unwrap();
    let lease = sdable_core::managed_storage::WriterLease::try_acquire(
        &sdable_core::project_storage::project_lease_path(&prepared).unwrap(),
    )
    .unwrap();
    assert!(fixture.register(true).is_err());
    assert!(fixture.registry.lock().unwrap().projects().is_empty());
    assert!(fixture.source.join(".git").exists());
    assert_eq!(
        std::fs::read(prepared.sdable_path.join("manifest.json")).unwrap(),
        control
    );
    drop(lease);
    let registered = fixture.register(true).unwrap();
    assert_eq!(registered.id, prepared.id);
    assert_eq!(fixture.register(false).unwrap(), registered);
    assert_eq!(fixture.user_bytes(), b"keep source");
}

#[test]
fn failed_registry_commit_preserves_published_data_and_retry_does_not_reinitialize() {
    let fixture = IntakeFixture::new();
    let db = rusqlite::Connection::open(fixture.root.path().join("app.sqlite3")).unwrap();
    db.execute_batch("CREATE TRIGGER reject_registry BEFORE UPDATE ON configuration_values BEGIN SELECT RAISE(ABORT, 'injected registry failure'); END;").unwrap();
    assert!(fixture.register(true).is_err());
    assert!(fixture.registry.lock().unwrap().projects().is_empty());
    let prepared = ProjectRegistry::prepare_registration(
        fixture.source.canonicalize().unwrap(),
        &fixture.managed(),
        sdable_core::GitStatus::Existing,
    );
    let paths = ProjectDataPaths::for_project(&prepared).unwrap();
    let published = paths.validate_active().unwrap();
    let manifest = std::fs::read(prepared.sdable_path.join("manifest.json")).unwrap();
    db.execute_batch("DROP TRIGGER reject_registry").unwrap();
    let registered = fixture.register(true).unwrap();
    assert_eq!(registered.id, prepared.id);
    assert_eq!(paths.validate_active().unwrap(), published);
    assert_eq!(
        std::fs::read(prepared.sdable_path.join("manifest.json")).unwrap(),
        manifest
    );
    assert_eq!(fixture.registry.lock().unwrap().projects(), &[registered]);
    assert_eq!(fixture.user_bytes(), b"keep source");
}

#[test]
fn registered_project_open_failure_preserves_identity_and_does_not_recreate_data() {
    let fixture = IntakeFixture::new();
    let registered = fixture.register(true).unwrap();
    let paths = ProjectDataPaths::for_project(&registered).unwrap();
    let saved = fixture.root.path().join("saved-project.sqlite3");
    std::fs::rename(&paths.database, &saved).unwrap();
    assert!(
        sdable_core::project_storage::ProjectDatabase::open(&paths.database, &registered.id)
            .is_err()
    );
    assert_eq!(fixture.register(true).unwrap(), registered);
    assert!(!paths.database.exists());
    std::fs::rename(saved, &paths.database).unwrap();
    assert!(
        sdable_core::project_storage::ProjectDatabase::open(&paths.database, &registered.id)
            .is_ok()
    );
}

#[test]
fn pending_removal_blocks_repeat_registration_and_keeps_receipt_for_resume() {
    let fixture = IntakeFixture::new();
    let registered = fixture.register(true).unwrap();
    let receipt = fixture
        .removals
        .lock()
        .unwrap()
        .begin(&registered, "remove-original")
        .unwrap();
    assert!(fixture.register(true).is_err());
    assert_eq!(
        fixture
            .removals
            .lock()
            .unwrap()
            .pending(&registered.id)
            .unwrap(),
        Some(receipt)
    );
    assert_eq!(fixture.registry.lock().unwrap().projects(), &[registered]);
    assert_eq!(fixture.user_bytes(), b"keep source");
}

#[test]
fn rebound_source_uses_existing_identity_to_block_pending_removal() {
    let fixture = IntakeFixture::new();
    let registered = fixture.register(true).unwrap();
    let restored = fixture.root.path().join("restored");
    std::fs::rename(&fixture.source, &restored).unwrap();
    let rebound = {
        let mut owner = fixture.registry.lock().unwrap();
        let mut next = owner.clone();
        let rebound =
            rebind_project_source(&fixture.git.session(), &mut next, &registered.id, &restored)
                .unwrap();
        owner.commit(next).unwrap();
        rebound
    };
    assert_eq!(rebound.id, registered.id);
    assert_eq!(rebound.management_path, registered.management_path);
    assert_ne!(sdable_core::project_id(&rebound.source_path), rebound.id);
    let receipt = fixture
        .removals
        .lock()
        .unwrap()
        .begin(&rebound, "remove-rebound")
        .unwrap();
    assert!(
        register_source(
            &fixture.git.session(),
            &fixture.registry,
            &fixture.removals,
            &fixture.managed(),
            &restored,
            true
        )
        .is_err()
    );
    assert_eq!(
        fixture
            .removals
            .lock()
            .unwrap()
            .pending(&registered.id)
            .unwrap(),
        Some(receipt)
    );
    assert_eq!(
        std::fs::read(restored.join("user.txt")).unwrap(),
        b"keep source"
    );
}

#[test]
fn rebind_without_existing_git_keeps_previous_registration() {
    let fixture = IntakeFixture::new();
    let registered = fixture.register(true).unwrap();
    let restored = fixture.root.path().join("restored");
    std::fs::create_dir_all(restored.join(".sdable")).unwrap();
    for name in ["manifest.json", ".gitignore"] {
        std::fs::copy(
            registered.sdable_path.join(name),
            restored.join(".sdable").join(name),
        )
        .unwrap();
    }
    let mut registry = fixture.registry.lock().unwrap().clone();
    let error = rebind_project_source(
        &fixture.git.session(),
        &mut registry,
        &registered.id,
        &restored,
    )
    .unwrap_err();
    assert!(matches!(
        error.root_failure(),
        sdable_core::RegistryError::GitInitFailed(_)
    ));
    assert_eq!(registry.projects(), &[registered]);
    assert!(!restored.join(".git").exists());
}

#[test]
fn registration_common_directory_wait_retains_project_and_initialize_operation() {
    use std::sync::{
        atomic::{AtomicBool, Ordering},
        mpsc,
    };
    use std::time::Duration;
    let fixture = IntakeFixture::new();
    fixture
        .git
        .session()
        .initialize(&fixture.source, true)
        .unwrap();
    let project = sdable_core::project_id(&fixture.source.canonicalize().unwrap());
    let cancelled = Arc::new(AtomicBool::new(false));
    let signal = cancelled.clone();
    let (notice_tx, notice_rx) = mpsc::channel();
    fixture
        .git
        .observe_write_waits(Arc::new(move |notice| {
            if notice["gitWriteWait"]["status"] == "waiting" {
                notice_tx.send(notice).unwrap();
                signal.store(true, Ordering::SeqCst);
            }
        }))
        .unwrap();
    let check = cancelled.clone();
    let registering = fixture.git.session().with_request_check(Arc::new(move || {
        if check.load(Ordering::SeqCst) {
            Err("stop registration wait".into())
        } else {
            Ok(())
        }
    }));
    let (held_tx, held_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    std::thread::scope(|threads| {
        let holder = fixture.git.session();
        let source = &fixture.source;
        let project = project.clone();
        let worker = threads.spawn(move || {
            holder.with_workspace_write(
                source,
                crate::git::ReceiptOwner {
                    project_id: project,
                    command_id: "other-writer".into(),
                },
                |_| {
                    held_tx.send(()).unwrap();
                    release_rx.recv_timeout(Duration::from_secs(10)).unwrap();
                    Ok(())
                },
            )
        });
        held_rx.recv_timeout(Duration::from_secs(10)).unwrap();
        let result = prepare_registration_resources(
            &registering,
            &fixture.source,
            &fixture.managed(),
            true,
            true,
        );
        release_tx.send(()).unwrap();
        worker.join().unwrap().unwrap();
        assert!(result.is_err());
    });
    let notice = notice_rx.recv_timeout(Duration::from_secs(1)).unwrap();
    let context = &notice["gitWriteWait"]["requester"]["context"];
    assert_eq!(context["projectId"], serde_json::json!(project));
    assert!(context["changeId"].is_null());
    assert_eq!(context["operation"], "initialize");
    assert!(!fixture.source.join(".sdable").exists());
    assert!(!fixture.managed().join(project.as_str()).exists());
    prepare_registration_resources(
        &fixture.git.session(),
        &fixture.source,
        &fixture.managed(),
        true,
        true,
    )
    .unwrap();
    println!("registration_wait={notice}");
}
