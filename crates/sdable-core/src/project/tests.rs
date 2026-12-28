#![cfg(test)]
use super::*;

trait ProjectResourceFixture {
    fn prepare_and_register(
        &mut self,
        source: &Path,
        root: &Path,
        consent: bool,
        git: bool,
    ) -> Result<Project, RegistryError>;
    fn remove_and_unregister(
        &mut self,
        id: &ProjectId,
        root: &Path,
    ) -> Result<Project, RegistryError>;
}
impl ProjectResourceFixture for ProjectRegistry {
    fn prepare_and_register(
        &mut self,
        source: &Path,
        root: &Path,
        consent: bool,
        git: bool,
    ) -> Result<Project, RegistryError> {
        let project = crate::project::fixture::prepare_project_fixture(source, root, consent, git)?;
        self.register(project)
    }
    fn remove_and_unregister(
        &mut self,
        id: &ProjectId,
        root: &Path,
    ) -> Result<Project, RegistryError> {
        let project = self
            .projects()
            .iter()
            .find(|p| &p.id == id)
            .cloned()
            .ok_or_else(|| RegistryError::ProjectNotFound(id.clone()))?;
        remove_project_management(&project, root)?;
        self.unregister(id)
    }
}

#[test]
fn registration_requires_explicit_consent() {
    let folder = tempfile::tempdir().expect("temp folder");
    let mut registry = ProjectRegistry::default();
    let result =
        registry.prepare_and_register(folder.path(), &folder.path().join("managed"), false, false);
    assert!(matches!(result, Err(RegistryError::ConsentRequired)));
}

#[test]
fn registration_is_stable_and_detects_duplicates() {
    let folder = tempfile::tempdir().expect("temp folder");
    fs::create_dir(folder.path().join(".git")).expect("git marker");
    let management = folder.path().join("managed");
    let mut registry = ProjectRegistry::default();
    let first = registry
        .prepare_and_register(folder.path(), &management, true, true)
        .expect("register project");
    let duplicate = registry.prepare_and_register(folder.path(), &management, true, true);
    assert!(matches!(duplicate, Err(RegistryError::DuplicateProject(id)) if id == first.id));
    assert_eq!(first.git_status, GitStatus::Existing);
}

#[test]
fn missing_git_is_initialized_only_after_consent() {
    let folder = tempfile::tempdir().expect("temp folder");
    let management = folder.path().join("managed");
    let mut registry = ProjectRegistry::default();
    let project = registry
        .prepare_and_register(folder.path(), &management, true, true)
        .expect("register and initialize git");
    assert_eq!(project.git_status, GitStatus::Initialized);
    assert!(folder.path().join(".git").is_dir());
}

#[test]
fn registration_creates_visible_control_and_ignores_worktree_and_runtime() {
    let folder = tempfile::tempdir().expect("temp folder");
    fs::create_dir(folder.path().join(".git")).expect("git marker");
    let management = folder.path().join("managed");
    let mut registry = ProjectRegistry::default();
    let project = registry
        .prepare_and_register(folder.path(), &management, true, true)
        .expect("register");

    assert_eq!(project.sdable_path, project.source_path.join(".sdable"));
    assert!(project.sdable_path.is_dir());
    assert_eq!(
        fs::read_to_string(project.sdable_path.join(".gitignore")).expect("read gitignore"),
        "/worktree/\n/runtime/\n"
    );
    let manifest: SdableManifest = serde_json::from_str(
        &fs::read_to_string(project.sdable_path.join("manifest.json")).expect("read manifest"),
    )
    .expect("parse manifest");
    assert_eq!(manifest.project_id, project.id);
    assert_eq!(manifest.worktree_directory, "worktree");
}

#[test]
fn rebind_restored_folder_preserves_project_identity_and_management_path() {
    let root = tempfile::tempdir().expect("temp folder");
    let source = root.path().join("source");
    let restored = root.path().join("restored");
    fs::create_dir_all(source.join(".git")).expect("source git");
    fs::create_dir_all(restored.join(".git")).expect("restored git");
    let management = root.path().join("managed");
    let mut registry = ProjectRegistry::default();
    let project = registry
        .prepare_and_register(&source, &management, true, true)
        .expect("register");

    fs::create_dir(restored.join(".sdable")).expect("restored sdable");
    fs::copy(
        source.join(".sdable/manifest.json"),
        restored.join(".sdable/manifest.json"),
    )
    .expect("manifest");
    fs::copy(
        source.join(".sdable/.gitignore"),
        restored.join(".sdable/.gitignore"),
    )
    .expect("gitignore");

    let rebound = registry
        .rebind_project(
            &project.id,
            restored.canonicalize().unwrap(),
            &load_sdable_manifest(&restored).unwrap(),
        )
        .expect("rebind");
    assert_eq!(rebound.id, project.id);
    assert_eq!(rebound.management_path, project.management_path);
    assert_eq!(
        rebound.source_path,
        restored.canonicalize().expect("canonical restored")
    );
    assert_eq!(registry.projects(), &[rebound]);
}

#[test]
fn rebind_rejects_a_different_sdable_identity_without_mutating_registry() {
    let root = tempfile::tempdir().expect("temp folder");
    let source = root.path().join("source");
    let other = root.path().join("other");
    fs::create_dir_all(source.join(".git")).expect("source git");
    fs::create_dir_all(other.join(".git")).expect("other git");
    let management = root.path().join("managed");
    let mut registry = ProjectRegistry::default();
    let project = registry
        .prepare_and_register(&source, &management, true, true)
        .expect("register");
    fs::create_dir_all(other.join(".sdable")).expect("other sdable");
    let other_manifest = SdableManifest {
        schema_version: 1,
        project_id: ProjectId::from("project:other".to_string()),
        worktree_directory: "worktree".to_string(),
        open_spec: None,
    };
    fs::write(
        other.join(".sdable/manifest.json"),
        serde_json::to_string(&other_manifest).expect("manifest json"),
    )
    .expect("other manifest");
    fs::write(other.join(".sdable/.gitignore"), "/worktree/\n").expect("other gitignore");
    let before = registry.projects().to_vec();

    let result = registry.rebind_project(
        &project.id,
        other.canonicalize().unwrap(),
        &load_sdable_manifest(&other).unwrap(),
    );
    assert!(matches!(
        result,
        Err(RegistryError::ProjectIdentityMismatch { expected, actual })
            if expected == project.id && actual == ProjectId::from("project:other".to_string())
    ));
    assert_eq!(registry.projects(), before.as_slice());
}

#[test]
fn registration_does_not_take_over_an_unowned_sdable_directory() {
    let folder = tempfile::tempdir().expect("temp folder");
    fs::create_dir(folder.path().join(".git")).expect("git marker");
    fs::create_dir(folder.path().join(".sdable")).expect("sdable directory");
    fs::write(folder.path().join(".sdable").join("notes.txt"), "keep").expect("notes");
    let management = folder.path().join("managed");
    let mut registry = ProjectRegistry::default();

    let result = registry.prepare_and_register(folder.path(), &management, true, true);

    assert!(matches!(
        result,
        Err(RegistryError::ProjectControlConflict(path))
            if path == folder.path().canonicalize().expect("canonical folder").join(".sdable")
    ));
    assert!(folder.path().join(".sdable/notes.txt").exists());
    assert!(!management.exists());
    assert!(registry.projects().is_empty());
}

#[test]
fn registration_adopts_worktree_only_sdable_without_touching_material() {
    let folder = tempfile::tempdir().expect("temp folder");
    fs::create_dir(folder.path().join(".git")).expect("git marker");
    fs::create_dir_all(folder.path().join(".sdable/worktree/legacy-attempt"))
        .expect("legacy worktree");
    fs::write(
        folder
            .path()
            .join(".sdable/worktree/legacy-attempt/README.md"),
        "preserve me",
    )
    .expect("legacy material");
    let management = folder.path().join("managed");
    let mut registry = ProjectRegistry::default();

    let project = registry
        .prepare_and_register(folder.path(), &management, true, true)
        .expect("adopt worktree-only control directory");

    assert_eq!(
        project.sdable_path,
        folder
            .path()
            .canonicalize()
            .expect("canonical project")
            .join(".sdable")
    );
    assert_eq!(
        fs::read_to_string(folder.path().join(".sdable/.gitignore")).expect("read gitignore"),
        "/worktree/\n/runtime/\n"
    );
    assert!(folder.path().join(".sdable/manifest.json").is_file());
    assert_eq!(
        fs::read_to_string(
            folder
                .path()
                .join(".sdable/worktree/legacy-attempt/README.md")
        )
        .expect("legacy material remains"),
        "preserve me"
    );
}

#[test]
fn registration_refuses_unowned_manifest_lock_material() {
    let folder = tempfile::tempdir().unwrap();
    fs::create_dir(folder.path().join(".git")).unwrap();
    fs::create_dir(folder.path().join(".sdable")).unwrap();
    let sidecar = folder.path().join(".sdable/manifest.json.lock");
    fs::write(&sidecar, b"other owner").unwrap();
    let mut registry = ProjectRegistry::default();
    assert!(matches!(
        registry.prepare_and_register(folder.path(), &folder.path().join("managed"), true, true,),
        Err(RegistryError::ProjectControlConflict(_))
    ));
    assert_eq!(fs::read(&sidecar).unwrap(), b"other owner");
    assert!(!folder.path().join(".sdable/manifest.json").exists());
}

#[test]
fn rejected_missing_git_does_not_leave_management_artifact() {
    let folder = tempfile::tempdir().expect("temp folder");
    let management = folder.path().join("managed");
    let mut registry = ProjectRegistry::default();
    let result = registry.prepare_and_register(folder.path(), &management, true, false);
    assert!(matches!(result, Err(RegistryError::GitInitFailed(_))));
    assert!(!management.exists());
    assert!(registry.projects().is_empty());
}

#[test]
fn persistence_round_trip_is_recoverable() {
    let folder = tempfile::tempdir().expect("temp folder");
    let registry_path = folder.path().join("registry.json");
    let mut registry = ProjectRegistry::default();
    fs::create_dir(folder.path().join(".git")).expect("git marker");
    registry
        .prepare_and_register(folder.path(), &folder.path().join("managed"), true, true)
        .expect("register");
    let identity = crate::managed_storage::Identity::application("app.projects", 1);
    let owner = crate::managed_storage::ManagedJson::create(
        &registry_path,
        identity.clone(),
        registry.clone(),
        ProjectRegistry::validate_storage,
    )
    .expect("persist");
    drop(owner);
    let loaded: ProjectRegistry = crate::managed_storage::read_current(
        &registry_path,
        &identity,
        ProjectRegistry::validate_storage,
    )
    .expect("load")
    .value;
    assert_eq!(loaded.projects(), registry.projects());
}

#[test]
fn unregister_removes_owned_project_control_but_preserves_source() {
    let folder = tempfile::tempdir().expect("temp folder");
    let management = folder.path().join("managed");
    let mut registry = ProjectRegistry::default();
    fs::create_dir(folder.path().join(".git")).expect("git marker");
    let project = registry
        .prepare_and_register(folder.path(), &management, true, true)
        .expect("register");
    fs::write(folder.path().join("keep.txt"), "source").expect("source file");

    let removed = registry
        .remove_and_unregister(&project.id, &management)
        .expect("unregister");
    assert_eq!(removed, project);
    assert!(!management.join(project.id.as_str()).exists());
    assert!(!folder.path().join(".sdable/manifest.json").exists());
    assert!(folder.path().join(".sdable/manifest.json.lock").is_file());
    assert!(folder.path().join("keep.txt").exists());
    assert!(folder.path().join(".git").exists());
    assert!(registry.projects().is_empty());
}

#[test]
fn manifest_writer_rejects_stale_and_corrupt_sources_without_overwriting_them() {
    let folder = tempfile::tempdir().unwrap();
    fs::create_dir(folder.path().join(".git")).unwrap();
    let mut registry = ProjectRegistry::default();
    let project = registry
        .prepare_and_register(folder.path(), &folder.path().join("managed"), true, true)
        .unwrap();
    let path = project.sdable_path.join("manifest.json");
    let original = fs::read(&path).unwrap();
    let mut stale = load_sdable_manifest(folder.path()).unwrap();
    stale.open_spec = Some(OpenSpecOwnership::default());
    assert!(matches!(
        persist_sdable_manifest(folder.path(), &stale),
        Err(RegistryError::ProjectControlConflict(_))
    ));
    assert_eq!(fs::read(&path).unwrap(), original);

    fs::write(&path, b"{broken").unwrap();
    assert!(matches!(
        persist_sdable_manifest(folder.path(), &stale)
            .unwrap_err()
            .root_failure(),
        RegistryError::ProjectControlInvalid(_)
    ));
    assert_eq!(fs::read(&path).unwrap(), b"{broken");
}

#[test]
fn interrupted_manifest_publication_keeps_previous_bytes() {
    let folder = tempfile::tempdir().unwrap();
    fs::create_dir(folder.path().join(".git")).unwrap();
    let mut registry = ProjectRegistry::default();
    registry
        .prepare_and_register(folder.path(), &folder.path().join("managed"), true, true)
        .unwrap();
    let path = folder.path().join(".sdable/manifest.json");
    let lease = lease_sdable_manifest(folder.path()).unwrap();
    let (mut manifest, basis) = read_sdable_manifest_with_basis(folder.path(), &lease).unwrap();
    let original = fs::read(&path).unwrap();
    manifest.open_spec = Some(OpenSpecOwnership::default());
    let rejected = publish_sdable_manifest_with_lease(
        folder.path(),
        &manifest,
        Some(b"wrong source basis"),
        &lease,
    );
    assert!(matches!(
        rejected,
        Err(RegistryError::ProjectControlConflict(_))
    ));
    assert_eq!(fs::read(&path).unwrap(), original);
    let unrelated = crate::managed_storage::WriterLease::try_acquire(
        &folder.path().join(".sdable/unrelated.json"),
    )
    .unwrap();
    assert!(
        publish_sdable_manifest_with_lease(folder.path(), &manifest, Some(&basis), &unrelated,)
            .is_err()
    );
    assert_eq!(fs::read(&path).unwrap(), original);
    publish_sdable_manifest_with_lease(folder.path(), &manifest, Some(&basis), &lease).unwrap();
    assert!(
        load_sdable_manifest(folder.path())
            .unwrap()
            .open_spec
            .is_some()
    );
}

#[test]
fn unregister_preserves_active_writer_lock_inode_as_coordination_tombstone() {
    let folder = tempfile::tempdir().unwrap();
    let management = folder.path().join("managed");
    fs::create_dir(folder.path().join(".git")).unwrap();
    let mut registry = ProjectRegistry::default();
    let project = registry
        .prepare_and_register(folder.path(), &management, true, true)
        .unwrap();
    let lease_target = crate::project_storage::project_lease_path(&project).unwrap();
    let lease = crate::managed_storage::WriterLease::try_acquire(&lease_target).unwrap();
    registry
        .remove_and_unregister(&project.id, &management)
        .unwrap();
    let sidecar = crate::managed_storage::lock_path_for(&lease_target).unwrap();
    assert!(sidecar.is_file());
    assert!(matches!(
        crate::managed_storage::WriterLease::try_acquire(&lease_target),
        Err(crate::managed_storage::StorageError::Busy)
    ));
    drop(lease);
    assert!(crate::managed_storage::WriterLease::try_acquire(&lease_target).is_ok());
    assert!(sidecar.is_file());
}

#[test]
fn unregister_refuses_busy_manifest_before_removing_management_data() {
    let folder = tempfile::tempdir().unwrap();
    let management = folder.path().join("managed");
    fs::create_dir(folder.path().join(".git")).unwrap();
    let mut registry = ProjectRegistry::default();
    let project = registry
        .prepare_and_register(folder.path(), &management, true, true)
        .unwrap();
    let manifest = project.sdable_path.join("manifest.json");
    let original = fs::read(&manifest).unwrap();
    let lease = lease_sdable_manifest(folder.path()).unwrap();
    assert!(matches!(
        registry
            .remove_and_unregister(&project.id, &management)
            .unwrap_err()
            .root_failure(),
        RegistryError::ProjectControlBusy(_)
    ));
    assert_eq!(fs::read(&manifest).unwrap(), original);
    assert!(management.join(project.id.as_str()).exists());
    assert_eq!(registry.projects(), &[project.clone()]);
    drop(lease);
    registry
        .remove_and_unregister(&project.id, &management)
        .unwrap();
}

#[test]
fn unregister_rejects_remaining_project_data_without_recursively_deleting_it() {
    let folder = tempfile::tempdir().unwrap();
    let management = folder.path().join("managed");
    let mut registry = ProjectRegistry::default();
    fs::create_dir(folder.path().join(".git")).unwrap();
    let project = registry
        .prepare_and_register(folder.path(), &management, true, true)
        .unwrap();
    let data = project.management_path.join("data");
    fs::create_dir(&data).unwrap();
    fs::write(data.join("retained.txt"), "must survive").unwrap();
    assert!(
        registry
            .remove_and_unregister(&project.id, &management)
            .is_err()
    );
    assert_eq!(
        fs::read_to_string(data.join("retained.txt")).unwrap(),
        "must survive"
    );
    assert_eq!(registry.projects().len(), 1);
}

#[test]
fn unregister_preserves_user_files_inside_visible_sdable_directory() {
    let folder = tempfile::tempdir().expect("temp folder");
    let management = folder.path().join("managed");
    let mut registry = ProjectRegistry::default();
    fs::create_dir(folder.path().join(".git")).expect("git marker");
    let project = registry
        .prepare_and_register(folder.path(), &management, true, true)
        .expect("register");
    fs::write(folder.path().join(".sdable/notes.txt"), "keep").expect("notes");

    registry
        .remove_and_unregister(&project.id, &management)
        .expect("unregister");

    assert!(folder.path().join(".sdable/notes.txt").exists());
    assert!(!folder.path().join(".sdable/manifest.json").exists());
    assert!(!folder.path().join(".sdable/.gitignore").exists());
}

#[test]
fn unregister_blocks_when_managed_worktree_contains_material() {
    let folder = tempfile::tempdir().expect("temp folder");
    let management = folder.path().join("managed");
    let mut registry = ProjectRegistry::default();
    fs::create_dir(folder.path().join(".git")).expect("git marker");
    let project = registry
        .prepare_and_register(folder.path(), &management, true, true)
        .expect("register");
    fs::create_dir_all(folder.path().join(".sdable/worktree/attempt-1")).expect("worktree");
    fs::write(
        folder.path().join(".sdable/worktree/attempt-1/README.md"),
        "managed material",
    )
    .expect("material");

    let result = registry.remove_and_unregister(&project.id, &management);
    assert!(
        matches!(result, Err(RegistryError::ProjectControlBusy(path)) if path.ends_with(".sdable/worktree"))
    );
    assert_eq!(registry.projects().len(), 1);
    assert!(management.join(project.id.as_str()).exists());
    assert!(
        folder
            .path()
            .join(".sdable/worktree/attempt-1/README.md")
            .exists()
    );
}

#[test]
fn unregister_preserves_modified_project_control_for_manual_recovery() {
    let folder = tempfile::tempdir().expect("temp folder");
    let management = folder.path().join("managed");
    let mut registry = ProjectRegistry::default();
    fs::create_dir(folder.path().join(".git")).expect("git marker");
    let project = registry
        .prepare_and_register(folder.path(), &management, true, true)
        .expect("register");
    fs::write(
        folder.path().join(".sdable/.gitignore"),
        "/worktree/\n# local\n",
    )
    .expect("modify control");

    let result = registry.remove_and_unregister(&project.id, &management);
    assert!(
        matches!(result, Err(RegistryError::ProjectControlConflict(path)) if path.ends_with(".sdable"))
    );
    assert_eq!(registry.projects().len(), 1);
    assert!(management.join(project.id.as_str()).exists());
    assert!(folder.path().join(".sdable/.gitignore").exists());
}

#[test]
fn registry_producer_retains_io_and_decode_causes_through_host_classification() {
    use crate::error::{ErrorInput, ErrorScope, ScopedError};
    let root = tempfile::tempdir().unwrap();
    let missing = root.path().join("missing");
    let error =
        crate::inspect_project_intake_source(&ProjectRegistry::default(), &missing).unwrap_err();
    assert!(matches!(error.root_failure(), RegistryError::SourceMissing(path) if path == &missing));
    let input = ErrorInput::from(error);
    assert_eq!(
        input.find_source::<std::io::Error>().unwrap().kind(),
        io::ErrorKind::NotFound
    );
    let projected = ErrorScope::named("projectPreparation").capture(input);
    assert_eq!(
        projected.code,
        ErrorScope::named("projectSourceMissing").descriptor().code
    );

    let folder = root.path().join("project");
    fs::create_dir_all(folder.join(".sdable")).unwrap();
    let path = folder.join(".sdable/manifest.json");
    fs::write(&path, b"{broken").unwrap();
    let error = load_sdable_manifest(&folder).unwrap_err();
    assert!(matches!(
        error.root_failure(),
        RegistryError::ProjectControlInvalid(_)
    ));
    let input = ErrorInput::from(error);
    assert!(input.find_source::<serde_json::Error>().is_some());
    let projected = ErrorScope::named("projectPreparation").capture(input);
    assert_eq!(
        projected.code,
        ErrorScope::named("projectControlInvalid").descriptor().code
    );
    assert!(
        projected.diagnostic_data()["sources"]
            .as_array()
            .unwrap()
            .iter()
            .any(|cause| cause["message"]
                .as_str()
                .is_some_and(|message| message.contains("key must be")))
    );
    assert_eq!(fs::read(&path).unwrap(), b"{broken");

    let manifest = SdableManifest {
        schema_version: SDABLE_SCHEMA_VERSION,
        project_id: ProjectId::from("project:repaired".to_string()),
        worktree_directory: SDABLE_WORKTREE_DIRECTORY.into(),
        open_spec: None,
    };
    fs::write(&path, serde_json::to_vec(&manifest).unwrap()).unwrap();
    assert_eq!(load_sdable_manifest(&folder).unwrap(), manifest);
    let validation: ScopedError = RegistryError::ConsentRequired.into();
    assert_eq!(
        validation.code,
        ErrorScope::named("projectConsentRequired")
            .descriptor()
            .code
    );
}

#[test]
fn uncertain_control_publication_preserves_companion_until_absence_is_proven() {
    use crate::error::{ErrorScope, ScopedError};
    let root = tempfile::tempdir().unwrap();
    let manifest = root.path().join("manifest.json");
    let companion = root.path().join(".gitignore");
    fs::write(&manifest, b"published").unwrap();
    fs::write(&companion, b"/worktree/\n").unwrap();
    let primary = RegistryError::from_cause(
        RegistryError::Persistence,
        io::Error::new(io::ErrorKind::Other, "publication sync failed"),
    );
    let retained = reconcile_control_publication_failure(
        primary.clone(),
        fs::symlink_metadata(&manifest),
        || panic!("visible publication must retain its companion"),
    );
    assert!(matches!(
        retained.root_failure(),
        RegistryError::Persistence(_)
    ));
    assert_eq!(fs::read(&companion).unwrap(), b"/worktree/\n");

    let blocker = root.path().join("not-a-directory");
    fs::write(&blocker, b"unchanged").unwrap();
    let metadata = fs::symlink_metadata(blocker.join("manifest.json"));
    assert_ne!(
        metadata.as_ref().unwrap_err().kind(),
        io::ErrorKind::NotFound
    );
    let failure = reconcile_control_publication_failure(primary.clone(), metadata, || {
        panic!("inspection failure is not proof of absence")
    });
    let projected: ScopedError = failure.into();
    assert_eq!(
        projected.code,
        ErrorScope::named("projectRegistryPersistence")
            .descriptor()
            .code
    );
    assert!(
        projected.diagnostic_data()["technicalDetail"]
            .as_str()
            .unwrap()
            .contains("publication sync failed")
    );
    assert!(
        projected.diagnostic_data()["handlingErrors"][0]["data"]
            .to_string()
            .contains("Could not inspect")
    );
    assert_eq!(fs::read(&manifest).unwrap(), b"published");
    assert_eq!(fs::read(&companion).unwrap(), b"/worktree/\n");

    fs::remove_file(&manifest).unwrap();
    let returned =
        reconcile_control_publication_failure(primary, fs::symlink_metadata(&manifest), || {
            fs::remove_file(&companion)
        });
    assert!(!companion.exists());
    let projected: ScopedError = returned.into();
    assert_eq!(
        projected.diagnostic_data()["handlingErrors"],
        serde_json::json!([])
    );
}

#[test]
fn registry_preparation_and_fact_changes_have_no_resource_effects() {
    let root = tempfile::tempdir().unwrap();
    let source = root.path().join("not-created");
    let managed = root.path().join("managed");
    let project =
        ProjectRegistry::prepare_registration(source.clone(), &managed, GitStatus::Existing);
    let mut registry = ProjectRegistry::default();
    registry.register(project.clone()).unwrap();
    assert!(!source.exists());
    assert!(!managed.exists());
    registry.unregister(&project.id).unwrap();
    assert!(registry.projects().is_empty());
}

#[test]
fn removal_preserves_definition_locks_but_refuses_active_and_unrecognized_files() {
    let folder = tempfile::tempdir().unwrap();
    let source = folder.path();
    fs::create_dir(source.join(".git")).unwrap();
    let management = source.join("managed");
    let mut registry = ProjectRegistry::default();
    let project = registry
        .prepare_and_register(source, &management, true, true)
        .unwrap();
    let root = &project.management_path;
    let _owner = WriterLease::try_acquire(&root.join(".project-data-owner")).unwrap();
    let target = root.join(format!(".definition-material-{}", "ab".repeat(32)));
    let lock = target.with_extension("lock");
    let active = WriterLease::try_acquire(&target).unwrap();
    assert!(matches!(
        remove_project_management(&project, &management),
        Err(RegistryError::ProjectControlBusy(_))
    ));
    drop(active);
    let unknown = root.join(".definition-material-unknown.lock");
    fs::write(&unknown, b"").unwrap();
    assert!(remove_project_management(&project, &management).is_err());
    assert!(unknown.exists());
    fs::remove_file(&unknown).unwrap();
    fs::write(&lock, b"not an empty lock").unwrap();
    assert!(remove_project_management(&project, &management).is_err());
    assert_eq!(fs::read(&lock).unwrap(), b"not an empty lock");
    fs::remove_file(&lock).unwrap();
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&target, &lock).unwrap();
        assert!(remove_project_management(&project, &management).is_err());
        assert!(lock.is_symlink());
        fs::remove_file(&lock).unwrap();
    }
    let _ = WriterLease::try_acquire(&target).unwrap();
    registry
        .remove_and_unregister(&project.id, &management)
        .unwrap();
    assert!(lock.is_file());
    assert!(source.join(".git").exists());
}

#[test]
fn register_again_after_definition_cleanup_accepts_only_empty_runtime_parents() {
    let folder = tempfile::tempdir().unwrap();
    let source = folder.path();
    fs::create_dir(source.join(".git")).unwrap();
    let management = source.join("managed");
    let mut registry = ProjectRegistry::default();
    let project = registry
        .prepare_and_register(source, &management, true, true)
        .unwrap();
    let runtime = source.join(".sdable/runtime");
    let definition = runtime.join("definition");
    fs::create_dir_all(&definition).unwrap();
    registry
        .remove_and_unregister(&project.id, &management)
        .unwrap();
    fs::write(definition.join("pending"), b"preserve").unwrap();
    assert!(inspect_project_control(source, &project.id).is_err());
    assert_eq!(fs::read(definition.join("pending")).unwrap(), b"preserve");
    fs::remove_file(definition.join("pending")).unwrap();
    fs::create_dir(runtime.join("unknown")).unwrap();
    assert!(inspect_project_control(source, &project.id).is_err());
    fs::remove_dir(runtime.join("unknown")).unwrap();
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&definition, runtime.join("isolated")).unwrap();
        assert!(inspect_project_control(source, &project.id).is_err());
        fs::remove_file(runtime.join("isolated")).unwrap();
    }
    let again = registry
        .prepare_and_register(source, &management, true, true)
        .unwrap();
    assert_eq!(project.id, again.id);
    assert!(definition.is_dir());
}
