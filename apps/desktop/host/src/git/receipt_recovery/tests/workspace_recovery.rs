#![cfg(test)]
use super::*;
use sdable_core::{
    authority::{
        AttemptId, ChangeRecord, CreateChangeInput, EffectReceipt, ReceiptState,
        WorkspaceRecoveryBasis as CoreRecoveryBasis, WriterLease,
    },
    authority_storage::{AuthorityReader, AuthorityRepository},
    project_storage::ProjectDataPaths,
};

use crate::git::tests::{allocate_at_head, committed_repo, exact_head, git as native_git};
struct Fixture {
    _source: tempfile::TempDir,
    _management: tempfile::TempDir,
    project: Project,
    database: PathBuf,
}
impl Fixture {
    fn new() -> Self {
        let source = committed_repo();
        native_git(source.path(), &["config", "user.name", "Recovery Test"]);
        native_git(
            source.path(),
            &["config", "user.email", "recovery@example.test"],
        );
        let management = tempfile::tempdir().unwrap();
        let project = sdable_core::ProjectRegistry::prepare_registration(
            source.path().canonicalize().unwrap(),
            management.path(),
            sdable_core::GitStatus::Existing,
        );
        fs::create_dir_all(&project.management_path).unwrap();
        crate::project_data::prepare_new(&project).unwrap();
        let database = ProjectDataPaths::for_project(&project).unwrap().database;
        fs::write(
            source.path().join("README.md"),
            "uncommitted source material\n",
        )
        .unwrap();
        Self {
            _source: source,
            _management: management,
            project,
            database,
        }
    }
}

fn write_reference(
    session: &GitSession,
    workspace: &Path,
    name: &str,
) -> Result<(), GitMaterialError> {
    session.with_write(workspace, |operation| {
        operation.run_git(workspace, &["update-ref", name, "HEAD"])?;
        Ok(())
    })
}

struct RecoveryFixture {
    original: Fixture,
    running: ChangeRecord,
    git_basis: WorkspaceRecoveryBasis,
    basis: CoreRecoveryBasis,
    receipt: EffectReceipt,
    lease: WriterLease,
}

impl RecoveryFixture {
    fn new(legacy: bool) -> Self {
        let original = Fixture::new();
        let project = &original.project.id;
        let source = original._source.path();
        let git = crate::git::tests::test_session();
        let head = exact_head(source);
        let branch = git.observe(source).unwrap().branch.unwrap();
        let mut repository =
            AuthorityRepository::open_project(&original.database, project).unwrap();
        let draft = repository
            .create_change(
                project,
                "recovery:create".to_owned().into(),
                CreateChangeInput {
                    title: "Original reconstruction".into(),
                    description: "Restore only the approved fixed Workspace".into(),
                    destination_ref: Some(branch.clone()),
                    ..Default::default()
                },
            )
            .unwrap();
        let running = repository
            .begin_running_with_basis(
                project,
                &draft.id,
                "recovery:run".to_owned().into(),
                draft.revision,
                AttemptId::from("recovery-attempt".to_owned()),
                draft.workspace.id.clone().unwrap(),
                branch,
                head.clone(),
                "catalog".into(),
                vec![],
            )
            .unwrap();
        let workspace = git
            .ensure_workspace_at_commit(
                source,
                running.workspace.id.as_ref().unwrap().as_str(),
                &head,
                None,
            )
            .unwrap();
        fs::remove_dir_all(&workspace.path).unwrap();
        let git_basis = git
            .prepare_workspace_recovery(source, &workspace.id, &head)
            .unwrap();
        let basis = CoreRecoveryBasis {
            change_revision: running.revision,
            attempt_id: running.attempt_id.clone().unwrap(),
            workspace_id: running.workspace.id.clone().unwrap(),
            workspace_revision: running.workspace.revision,
            worktree_path: git_basis.path.to_string_lossy().into_owned(),
            branch: git_basis.branch.clone(),
            commit: git_basis.commit.clone(),
            material_basis: serde_json::json!({
                "commandId": "original-reconstruction",
                "approval": {"git": &git_basis, "otherBusinessFields": "retained"},
            })
            .to_string(),
        };
        let lease = repository
            .acquire_writer_lease(project, "recovery-owner")
            .unwrap();
        let receipt = repository
            .prepare_workspace_recovery(
                project,
                &running.id,
                "recovery:prepare".to_owned().into(),
                &basis,
                &lease,
            )
            .unwrap();
        drop(repository);
        if legacy {
            rusqlite::Connection::open(&original.database)
                .unwrap()
                .execute(
                    "UPDATE effect_receipts SET result=NULL WHERE id=?1",
                    [receipt.id.as_str()],
                )
                .unwrap();
        }
        let receipt = AuthorityReader::open_project(&original.database, project)
            .unwrap()
            .pending_workspace_recoveries(project)
            .unwrap()
            .remove(0)
            .0;
        Self {
            original,
            running,
            git_basis,
            basis,
            receipt,
            lease,
        }
    }

    fn settled_receipt(&self) -> Result<EffectReceipt, ErrorInput> {
        let mut repository =
            AuthorityRepository::open_project(&self.original.database, &self.original.project.id)
                .unwrap();
        repository.update_change(
            &self.original.project.id,
            &self.running.id,
            &[],
            &[],
            |store| {
                store
                    .settle_change_effect(
                        &self.receipt.id,
                        &self.lease,
                        &self.running.id,
                        ReceiptState::Settled,
                        Some(self.basis.effect_description()),
                    )
                    .map_err(ErrorInput::from)
            },
        )?;
        Ok(repository
            .effect_receipt(&self.receipt.id)
            .unwrap()
            .unwrap())
    }
}

#[test]
fn prepared_core_receipt_readback_restricts_shared_repository_and_missing_workspace() {
    let fixture = RecoveryFixture::new(true);
    let linked = allocate_at_head(fixture.original._source.path(), "other-project-workspace");
    let project = &fixture.original.project.id;
    let discovered = AuthorityReader::open_project(&fixture.original.database, project)
        .unwrap()
        .pending_workspace_recoveries(project)
        .unwrap();
    assert_eq!(
        discovered,
        vec![(fixture.receipt.clone(), fixture.basis.clone())]
    );
    assert_eq!(fixture.receipt.state, ReceiptState::Prepared);
    assert!(fixture.receipt.result.is_none());
    assert!(CoreRecoveryBasis::recorded_process(&fixture.receipt).is_err());
    assert!(
        AuthorityRepository::open_project(&fixture.original.database, project)
            .unwrap()
            .record_workspace_recovery_process(
                project,
                &fixture.running.id,
                &fixture.receipt.id,
                &fixture.lease,
                None,
                None,
            )
            .is_err(),
        "an unknown legacy process cannot be silently cleared"
    );
    assert!(fixture.settled_receipt().is_err());
    let restarted = Git::new(crate::control_plane::process::command_executor());
    restarted
        .discover_project(&fixture.original.project)
        .unwrap();
    assert!(
        !fixture.git_basis.path.exists(),
        "discovery never reconstructs files"
    );
    assert!(
        restarted
            .repositories
            .ensure_workspace_writer_admission(&fixture.git_basis.path)
            .is_err()
    );
    restarted
        .repositories
        .ensure_workspace_writer_admission(&linked.path)
        .unwrap();
    let foreign = restarted.session().with_receipt_owner(ReceiptOwner {
        project_id: ProjectId::from("another-project".to_owned()),
        command_id: "another-original-request".into(),
    });
    assert!(write_reference(&foreign, &linked.path, "refs/heads/foreign-request").is_err());
    assert!(
        write_reference(
            &restarted.maintenance_session(),
            &linked.path,
            "refs/heads/maintenance-conflict"
        )
        .is_err(),
        "maintenance must observe the same recovered repository exclusion"
    );
    assert!(
        restarted
            .release_workspace_recovery(project, &fixture.receipt, &fixture.basis)
            .is_err()
    );
    assert!(
        write_reference(
            &restarted.session(),
            &linked.path,
            "refs/heads/premature-release"
        )
        .is_err()
    );
    assert_eq!(
        AuthorityReader::open_project(&fixture.original.database, project)
            .unwrap()
            .pending_workspace_recoveries(project)
            .unwrap(),
        discovered
    );
}

#[test]
fn verified_core_result_releases_only_original_git_owner_without_registering_workspace() {
    let fixture = RecoveryFixture::new(false);
    assert!(
        CoreRecoveryBasis::recorded_process(&fixture.receipt)
            .unwrap()
            .is_none()
    );
    let project = &fixture.original.project.id;
    let restarted = Git::new(crate::control_plane::process::command_executor());
    restarted
        .discover_project(&fixture.original.project)
        .unwrap();
    let owner = workspace_recovery_owner(project, &fixture.receipt);
    assert_eq!(
        owner.command_id,
        format!("workspace-recovery:{}", fixture.receipt.id.as_str())
    );
    restarted
        .session()
        .with_receipt_owner(owner)
        .recover_workspace(fixture.original._source.path(), &fixture.git_basis)
        .unwrap();
    let settled = fixture.settled_receipt().unwrap();
    restarted
        .discover_project(&fixture.original.project)
        .unwrap();
    assert!(
        restarted
            .repositories
            .ensure_workspace_writer_admission(&fixture.git_basis.path)
            .is_err(),
        "a later snapshot does not release an already restored reservation"
    );
    let other = ReceiptOwner {
        project_id: ProjectId::from("other-project".to_owned()),
        command_id: "retained-other-effect".into(),
    };
    restarted
        .reserve(&fixture.git_basis.common_dir, other.clone())
        .unwrap();
    restarted
        .release_workspace_recovery(project, &settled, &fixture.basis)
        .unwrap();
    restarted
        .repositories
        .ensure_workspace_writer_admission(&fixture.git_basis.path)
        .unwrap();
    assert!(
        write_reference(
            &restarted.session(),
            &fixture.git_basis.path,
            "refs/heads/other-effect-retained"
        )
        .is_err()
    );
    restarted
        .release(&fixture.git_basis.common_dir, &other)
        .unwrap();
    write_reference(
        &restarted.session(),
        &fixture.git_basis.path,
        "refs/heads/after-original-release",
    )
    .unwrap();
    let fresh = Git::new(crate::control_plane::process::command_executor());
    fresh.discover_project(&fixture.original.project).unwrap();
    fresh
        .repositories
        .ensure_workspace_writer_admission(&fixture.git_basis.path)
        .unwrap();
    assert!(
        AuthorityRepository::open_project(&fixture.original.database, project)
            .unwrap()
            .require_registered_workspace_recovery(project, &fixture.running.id)
            .is_err(),
        "Core registration remains independent after Git has settled"
    );
}

#[cfg(unix)]
#[test]
fn changed_reconstruction_ancestry_keeps_global_discovery_closed_until_retry() {
    let fixture = RecoveryFixture::new(true);
    let unrelated = committed_repo();
    let outside = tempfile::tempdir().unwrap();
    let parent = fixture.git_basis.path.parent().unwrap();
    let retained = parent.with_extension("original");
    fs::rename(parent, &retained).unwrap();
    std::os::unix::fs::symlink(outside.path(), parent).unwrap();
    let restarted = Git::new(crate::control_plane::process::command_executor());
    assert!(
        restarted
            .discover_project(&fixture.original.project)
            .is_err()
    );
    assert!(
        write_reference(
            &restarted.session(),
            unrelated.path(),
            "refs/heads/discovery-blocked"
        )
        .is_err()
    );
    assert!(!fixture.git_basis.path.exists());
    fs::remove_file(parent).unwrap();
    fs::rename(&retained, parent).unwrap();
    restarted
        .discover_project(&fixture.original.project)
        .unwrap();
    write_reference(
        &restarted.session(),
        unrelated.path(),
        "refs/heads/discovery-recovered",
    )
    .unwrap();
    assert!(
        restarted
            .repositories
            .ensure_workspace_writer_admission(&fixture.git_basis.path)
            .is_err()
    );
    assert!(
        !fixture.git_basis.path.exists(),
        "retry only restores the original exclusion"
    );
}
