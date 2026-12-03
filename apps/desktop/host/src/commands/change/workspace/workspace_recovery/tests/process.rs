#![cfg(test)]
use super::*;
use crate::control_plane::process::effect::EffectOwner;
use sdable_core::authority::WorkspaceRecoveryBasis;

fn other_project_session(git: &Arc<crate::git::Git>) -> crate::git::GitSession {
    git.session().with_receipt_owner(crate::git::ReceiptOwner {
        project_id: ProjectId::from("other-project".to_owned()),
        command_id: "independent-write".into(),
    })
}

fn assert_pending(failure: crate::git::GitMaterialError) {
    let cause = ErrorInput::source(failure);
    assert_eq!(
        cause
            .find_source::<sdable_core::error::ScopedError>()
            .unwrap()
            .code,
        sdable_core::error::ErrorScope::named("gitOperationPending")
            .message("pending")
            .code
    );
}

#[test]
fn unknown_original_process_blocks_rebuild_and_supersession_without_releasing_git() {
    let (fixture, _before, mut approval, lease, git) = missing();
    let (basis, receipt) =
        material::prepare(&git, &fixture.controller, &approval, "recover", &lease).unwrap();
    assert_eq!(
        WorkspaceRecoveryBasis::recorded_process(&receipt).unwrap(),
        None
    );
    let unknown = fixture
        .controller
        .update_authority(&fixture.project, &fixture.change, &[], &[], |store| {
            store
                .settle_change_effect(
                    &receipt.id,
                    &lease,
                    &fixture.change,
                    ReceiptState::Prepared,
                    None,
                )
                .map_err(ErrorInput::from)
        })
        .unwrap();
    assert!(WorkspaceRecoveryBasis::recorded_process(&unknown).is_err());
    assert!(
        material::rebuild(
            &git,
            &fixture.controller,
            &fixture.source,
            &approval,
            &basis,
            &unknown,
            &lease,
        )
        .is_err()
    );
    approval.superseded_receipt = Some(receipt.id.clone());
    assert!(
        material::prepare(&git, &fixture.controller, &approval, "new-recovery", &lease,).is_err()
    );
    let retained = fixture
        .controller
        .authority
        .read_owned(&fixture.project, |authority| {
            authority.effect_receipt(&receipt.id)
        })
        .unwrap()
        .unwrap();
    assert_eq!(retained, unknown);
    assert!(!approval.git.path.exists());
    let refusal = other_project_session(&git)
        .ensure_workspace_at_commit(
            &fixture.source,
            approval.workspace_id.as_str(),
            &approval.git.commit,
            None,
        )
        .unwrap_err();
    assert_pending(refusal);
}

#[test]
fn continuation_releases_only_the_abandoned_receipt_from_its_original_intent() {
    let (fixture, _before, mut approval, lease, git) = missing();
    let (old_basis, old) =
        material::prepare(&git, &fixture.controller, &approval, "old-recovery", &lease).unwrap();
    approval.superseded_receipt = Some(old.id.clone());
    let mut basis = old_basis.clone();
    basis.material_basis = serde_json::to_string(&RecoveryIntent {
        command_id: "new-recovery".into(),
        approval: approval.clone(),
    })
    .unwrap();
    let key = sdable_core::authority::CommandId::from("new-recovery:prepare".to_owned());
    let replacement = fixture
        .controller
        .update_authority(
            &fixture.project,
            &fixture.change,
            &[key.clone()],
            &[],
            |store| {
                store.abandon_workspace_recovery(
                    &fixture.project,
                    &fixture.change,
                    &old.id,
                    &old_basis,
                    &lease,
                )?;
                store
                    .prepare_workspace_recovery(
                        &fixture.project,
                        &fixture.change,
                        key,
                        &basis,
                        &lease,
                    )
                    .map_err(ErrorInput::from)
            },
        )
        .unwrap();
    let abandoned = fixture
        .controller
        .authority
        .read_owned(&fixture.project, |authority| {
            authority.effect_receipt(&old.id)
        })
        .unwrap()
        .unwrap();
    assert_eq!(abandoned.state, ReceiptState::Failed);
    let new_owner = git
        .session()
        .with_receipt_owner(crate::git::workspace_recovery_owner(
            &fixture.project,
            &replacement,
        ));
    assert_pending(
        new_owner
            .recover_workspace(&fixture.source, &approval.git)
            .unwrap_err(),
    );
    approval.superseded_receipt = None;
    approval.continuation = Some(RecoveryContinuation {
        command_id: "new-recovery".into(),
        receipt_id: replacement.id.clone(),
        basis: basis.clone(),
    });
    for _ in 0..2 {
        let (resumed_basis, resumed) =
            material::prepare(&git, &fixture.controller, &approval, "new-recovery", &lease)
                .unwrap();
        assert_eq!(resumed_basis, basis);
        assert_eq!(resumed, replacement);
        assert_pending(
            other_project_session(&git)
                .ensure_workspace_at_commit(
                    &fixture.source,
                    approval.workspace_id.as_str(),
                    &approval.git.commit,
                    None,
                )
                .unwrap_err(),
        );
        assert_eq!(
            fixture
                .controller
                .authority
                .read_owned(&fixture.project, |authority| {
                    authority.effect_receipt(&old.id)
                })
                .unwrap()
                .unwrap(),
            abandoned
        );
        assert!(!approval.git.path.exists());
    }
    material::rebuild(
        &git,
        &fixture.controller,
        &fixture.source,
        &approval,
        &basis,
        &replacement,
        &lease,
    )
    .unwrap();
    git.session()
        .ensure_workspace_writer_admission(&approval.git.path)
        .unwrap();
}

#[cfg(unix)]
struct OwnedChild(std::process::Child);

#[cfg(unix)]
impl OwnedChild {
    fn start() -> Self {
        use std::os::unix::process::CommandExt;
        Self(
            std::process::Command::new("/bin/sleep")
                .arg("60")
                .process_group(0)
                .spawn()
                .unwrap(),
        )
    }

    fn reap(&mut self) {
        self.0.kill().unwrap();
        self.0.wait().unwrap();
    }
}

#[cfg(unix)]
impl Drop for OwnedChild {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
#[cfg(unix)]
fn persisted_live_process_blocks_replay_and_closed_process_can_settle_and_release() {
    let (fixture, _before, approval, lease, git) = missing();
    let (basis, receipt) =
        material::prepare(&git, &fixture.controller, &approval, "recover", &lease).unwrap();
    let owner = super::super::process::Owner::new(
        fixture
            .controller
            .authority
            .writer(&fixture.project)
            .unwrap(),
        fixture
            .controller
            .authority
            .reader(&fixture.project)
            .unwrap(),
        fixture.controller.authority.path(&fixture.project).unwrap(),
        &receipt,
        &basis,
    )
    .unwrap();
    let mut child = OwnedChild::start();
    let identity = crate::resource_owner::process_identity(child.0.id()).unwrap();
    assert!(owner.process(Some(identity.clone())).unwrap());
    let readback = fixture
        .controller
        .authority
        .read_owned(&fixture.project, |authority| {
            authority.effect_receipt(&receipt.id)
        })
        .unwrap()
        .unwrap();
    let recorded = WorkspaceRecoveryBasis::recorded_process(&readback)
        .unwrap()
        .unwrap();
    assert_eq!(recorded.supervisor_pid, identity.supervisor_pid);
    assert_eq!(
        recorded.supervisor_started_at,
        identity.supervisor_started_at
    );
    assert!(owner.recover_process().is_err());
    assert!(
        material::rebuild(
            &git,
            &fixture.controller,
            &fixture.source,
            &approval,
            &basis,
            &readback,
            &lease,
        )
        .is_err()
    );
    assert_eq!(
        fixture
            .controller
            .authority
            .read_owned(&fixture.project, |authority| {
                authority.effect_receipt(&receipt.id)
            })
            .unwrap()
            .unwrap(),
        readback
    );
    assert!(!approval.git.path.exists());
    assert_pending(
        other_project_session(&git)
            .ensure_workspace_at_commit(
                &fixture.source,
                approval.workspace_id.as_str(),
                &approval.git.commit,
                None,
            )
            .unwrap_err(),
    );
    child.reap();
    owner.recover_process().unwrap();
    let closed = fixture
        .controller
        .authority
        .read_owned(&fixture.project, |authority| {
            authority.effect_receipt(&receipt.id)
        })
        .unwrap()
        .unwrap();
    assert_eq!(
        WorkspaceRecoveryBasis::recorded_process(&closed).unwrap(),
        None
    );
    material::rebuild(
        &git,
        &fixture.controller,
        &fixture.source,
        &approval,
        &basis,
        &closed,
        &lease,
    )
    .unwrap();
    let settled = fixture
        .controller
        .authority
        .read_owned(&fixture.project, |authority| {
            authority.effect_receipt(&receipt.id)
        })
        .unwrap()
        .unwrap();
    assert_eq!(settled.state, ReceiptState::Settled);
    assert_eq!(settled.result, Some(basis.effect_description()));
    assert!(
        fixture
            .controller
            .authority
            .read_owned(&fixture.project, |authority| {
                authority.require_registered_workspace_recovery(&fixture.project, &fixture.change)
            })
            .is_err()
    );
    let actual = other_project_session(&git)
        .ensure_workspace_at_commit(
            &fixture.source,
            approval.workspace_id.as_str(),
            &approval.git.commit,
            None,
        )
        .unwrap();
    assert_eq!(actual.head.as_deref(), Some(approval.git.commit.as_str()));
    git.session()
        .ensure_workspace_writer_admission(&actual.path)
        .unwrap();
}

#[test]
fn recovery_current_bypasses_queued_writer_and_retains_close_fence() {
    use sdable_core::authority_storage::AuthorityRepository;
    use std::{sync::mpsc, time::Duration};
    let (fixture, _before, approval, lease, git) = missing();
    let (basis, receipt) = material::prepare(
        &git,
        &fixture.controller,
        &approval,
        "reader-recovery",
        &lease,
    )
    .unwrap();
    let writer = fixture
        .controller
        .authority
        .writer(&fixture.project)
        .unwrap();
    let owner_gate = fixture
        .controller
        .authority
        .reader(&fixture.project)
        .unwrap();
    let owner_path = fixture.controller.authority.path(&fixture.project).unwrap();
    let owner = super::super::process::Owner::new(
        writer.clone(),
        owner_gate.clone(),
        owner_path.clone(),
        &receipt,
        &basis,
    )
    .unwrap();
    let mut active = AuthorityRepository::open_project(&owner_path, &fixture.project).unwrap();
    let mut transaction = active
        .begin_change(&fixture.project, &fixture.change, &[], &[])
        .unwrap();
    let fact = sdable_core::command_execution::ProcessFact {
        supervisor_pid: 123,
        supervisor_started_at: "reader-test".into(),
    };
    transaction
        .record_workspace_recovery_process(
            &fixture.project,
            &fixture.change,
            &receipt.id,
            &lease,
            None,
            Some(fact.clone()),
        )
        .unwrap();
    let project = fixture.project.clone();
    let (waiting_tx, waiting_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let queued = std::thread::spawn(move || {
        writer
            .write(move |repository| {
                waiting_tx.send(()).unwrap();
                release_rx.recv_timeout(Duration::from_secs(5)).unwrap();
                repository.begin_project(&project, &[], &[])?;
                Ok(())
            })
            .unwrap();
    });
    waiting_rx.recv_timeout(Duration::from_secs(5)).unwrap();
    let observer = owner.clone();
    let (tx, rx) = mpsc::channel();
    let observing = std::thread::spawn(move || tx.send(observer.current()).unwrap());
    let old = rx.recv_timeout(Duration::from_secs(2));
    transaction.commit().unwrap();
    release_tx.send(()).unwrap();
    queued.join().unwrap();
    observing.join().unwrap();
    assert_eq!(
        old.expect("current must bypass the queued Authority writer")
            .unwrap(),
        receipt
    );
    let current = owner.current().unwrap();
    assert_eq!(
        WorkspaceRecoveryBasis::recorded_process(&current).unwrap(),
        Some(fact)
    );
    owner_gate.close();
    assert!(owner.current().is_err());
}
