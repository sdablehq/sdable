use super::*;
use crate::application_storage::{database_path, open_application_with_git};
use crate::commands::project_semantics_registry::project_registration::prepare_registration_resources;
use crate::control_plane::behavior::transfer::{self, PrincipleTransfer, TransferPointer};
use sdable_core::{
    ProjectRegistry,
    authority::{CreateChangeInput, WorkspaceRecoveryBasis},
    authority_storage::AuthorityRepository,
    configuration_storage::SqliteConfiguration,
    principle::{PrincipleApplication, PrincipleScope, PrincipleStore},
    project_storage::{ProjectDatabase, upgrade},
};

pub(super) struct Fixture {
    pub old: Project,
    pub healthy: Project,
    pub bad: Project,
    pub basis: crate::git::WorkspaceRecoveryBasis,
    pub old_bytes: Vec<u8>,
    pub requests: Vec<(PathBuf, Vec<u8>)>,
}

pub(super) fn database(project: &Project) -> PathBuf {
    ProjectDataPaths::for_project(project).unwrap().database
}

fn published_project(root: &Path, application: &Path) -> Project {
    let source = root.join("published");
    let project = Project {
        id: "layout-probe".to_owned().into(),
        name: "Published v1".into(),
        sdable_path: source.join(".sdable"),
        source_path: source,
        management_path: application.join("projects/layout-probe"),
        git_status: sdable_core::GitStatus::Existing,
    };
    fs::create_dir_all(&project.sdable_path).unwrap();
    fs::create_dir_all(&project.management_path).unwrap();
    project_data::prepare_new(&project).unwrap();
    let path = database(&project);
    let original = Connection::open_in_memory().unwrap();
    original
        .execute_batch(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../crates/sdable-core/src/project_storage/database/upgrade/published_v1.sql"
        )))
        .unwrap();
    original.execute_batch(include_str!(concat!(env!("CARGO_MANIFEST_DIR"),
        "/../../../crates/sdable-core/src/project_storage/database/upgrade/published_v1_seed.sql"))).unwrap();
    original
        .backup(
            rusqlite::MAIN_DB,
            &path,
            None::<fn(rusqlite::backup::Progress)>,
        )
        .unwrap();
    let db =
        Connection::open_with_flags(&path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    assert_eq!(upgrade::version(&db).unwrap(), 1);
    upgrade::inspect(&db, &project.id, 1).unwrap();
    assert!(sdable_core::storage_compatibility::project_requires_upgrade(&project).unwrap());
    assert!(ProjectDatabase::open_read(&path, &project.id).is_err());
    project
}

fn pending_recovery(project: &Project, git: &Arc<Git>) -> crate::git::WorkspaceRecoveryBasis {
    let source = &project.source_path;
    let status = std::process::Command::new("git")
        .arg("-C")
        .arg(source)
        .args([
            "-c",
            "user.name=Recovery",
            "-c",
            "user.email=recovery@example.test",
            "-c",
            "commit.gpgSign=false",
            "commit",
            "--allow-empty",
            "-m",
            "initial",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let session = git.maintenance_session();
    let observation = session.observe(source).unwrap();
    let head = observation.head.unwrap();
    let branch = observation.branch.unwrap();
    let id = &project.id;
    let mut repository = AuthorityRepository::open_project(&database(project), id).unwrap();
    let draft = repository
        .create_change(
            id,
            "recovery:create".to_owned().into(),
            CreateChangeInput {
                title: "Original reconstruction".into(),
                description: "Restore the approved Workspace".into(),
                destination_ref: Some(branch.clone()),
                ..Default::default()
            },
        )
        .unwrap();
    let running = repository
        .begin_running_with_basis(
            id,
            &draft.id,
            "recovery:run".to_owned().into(),
            draft.revision,
            "recovery-attempt".to_owned().into(),
            draft.workspace.id.unwrap(),
            branch,
            head.clone(),
            "catalog".into(),
            vec![],
        )
        .unwrap();
    let workspace = running.workspace.id.unwrap();
    let material = session
        .prepare_workspace_recovery(source, workspace.as_str(), &head)
        .unwrap();
    let basis = WorkspaceRecoveryBasis {
        change_revision: running.revision,
        attempt_id: running.attempt_id.unwrap(),
        workspace_id: workspace,
        workspace_revision: running.workspace.revision,
        worktree_path: material.path.to_string_lossy().into_owned(),
        branch: material.branch.clone(),
        commit: material.commit.clone(),
        material_basis: json!({"commandId":"original-reconstruction","approval":{"git":&material}})
            .to_string(),
    };
    let lease = repository
        .acquire_writer_lease(id, "recovery-owner")
        .unwrap();
    repository
        .prepare_workspace_recovery(
            id,
            &running.id,
            "recovery:prepare".to_owned().into(),
            &basis,
            &lease,
        )
        .unwrap();
    drop(repository);
    assert_eq!(
        sdable_core::storage_compatibility::observe_project_recovery(project)
            .unwrap()
            .len(),
        1
    );
    let moved = source.parent().unwrap().join("moved.git");
    fs::rename(&material.common_dir, &moved).unwrap();
    fs::write(
        source.join(".git"),
        format!("gitdir: {}\n", moved.display()),
    )
    .unwrap();
    assert_eq!(session.git_common_directory(source).unwrap(), moved);
    material
}

fn transfer_request(application: &Path, project: &Project) -> Vec<(PathBuf, Vec<u8>)> {
    let global = SqliteConfiguration::open(
        database_path(application),
        PrincipleStore::global_storage_identity(),
        PrincipleStore::validate_application_storage,
    )
    .unwrap();
    let mut store = PrincipleStore::default();
    let before = store
        .create(
            PrincipleScope::Global,
            PrincipleApplication::Base,
            "Before".into(),
            "Retained content".into(),
        )
        .unwrap();
    global
        .update(&global.snapshot().unwrap().revision, |value| {
            *value = store;
            Ok(())
        })
        .unwrap();
    let mut after = before.clone();
    after.revision += 1;
    after.scope = PrincipleScope::Project {
        project_id: project.id.clone(),
    };
    let paths = ProjectDataPaths::for_project(project).unwrap();
    fs::create_dir_all(&paths.config).unwrap();
    let receipt = paths.principles.with_extension("transfer.json");
    let pointer = application.join("global-principles.transfer.json");
    transfer::write_json(
        &receipt,
        &PrincipleTransfer {
            schema_version: 1,
            project_id: project.id.clone(),
            before,
            after,
            applied: false,
        },
        true,
    )
    .unwrap();
    transfer::write_json(
        &pointer,
        &TransferPointer {
            schema_version: 1,
            project_id: project.id.clone(),
        },
        true,
    )
    .unwrap();
    [pointer, receipt]
        .map(|path| {
            let bytes = fs::read(&path).unwrap();
            (path, bytes)
        })
        .into()
}

fn current(root: &Path, application: &Path, git: &Arc<Git>, name: &str) -> Project {
    let source = root.join(name);
    fs::create_dir_all(&source).unwrap();
    let project = prepare_registration_resources(
        &git.maintenance_session(),
        &source,
        &application.join("projects"),
        true,
        true,
    )
    .unwrap();
    project_data::prepare_new(&project).unwrap();
    project
}

pub(crate) fn healthy_project(root: &Path, application: &Path, git: &Arc<Git>) -> Project {
    let healthy = current(root, application, git, "healthy");
    let local = SqliteConfiguration::open(
        database(&healthy),
        PrincipleStore::storage_identity(&healthy.id),
        PrincipleStore::validate_current,
    )
    .unwrap();
    local
        .update(&local.snapshot().unwrap().revision, |store| {
            store
                .create(
                    PrincipleScope::Project {
                        project_id: healthy.id.clone(),
                    },
                    PrincipleApplication::Base,
                    "Healthy".into(),
                    "Healthy project marker".into(),
                )
                .map(|_| ())
                .map_err(|error| error.as_error().to_string())
        })
        .unwrap();
    healthy
}

pub(crate) fn register(application: &Path, projects: &[&Project]) {
    let registry = SqliteConfiguration::open(
        database_path(application),
        ProjectRegistry::storage_identity(),
        ProjectRegistry::validate_storage,
    )
    .unwrap();
    registry
        .update(&registry.snapshot().unwrap().revision, |value| {
            for &project in projects {
                value
                    .register(project.clone())
                    .map_err(|error| error.to_string())?;
            }
            Ok(())
        })
        .unwrap();
}

pub(super) fn seed(root: &Path, application: &Path, git: &Arc<Git>, critical: bool) -> Fixture {
    drop(open_application_with_git(application, git, &mut |_| Ok(()), &mut |_| Ok(())).unwrap());
    let old = published_project(root, application);
    let healthy = healthy_project(root, application, git);
    let bad = current(root, application, git, "history");
    register(application, &[&old, &bad, &healthy]);
    let basis = pending_recovery(&bad, git);
    let requests = if critical {
        transfer_request(application, &bad)
    } else {
        vec![]
    };
    Fixture {
        old_bytes: fs::read(database(&old)).unwrap(),
        old,
        healthy,
        bad,
        basis,
        requests,
    }
}
