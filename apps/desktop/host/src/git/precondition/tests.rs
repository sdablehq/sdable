#![cfg(test)]
use super::*;

fn workspace() -> PathBuf {
    PathBuf::from("/fixture/workspace")
}

fn observation() -> GitObservation {
    GitObservation {
        head: Some("a".repeat(40)),
        branch: Some("work".into()),
        refs: Vec::new(),
        tracked_changes: vec![PathBuf::from("tracked.md")],
        untracked: (0..6)
            .map(|index| PathBuf::from(format!("openspec/changes/dirty-{index}/proposal.md")))
            .collect(),
        conflicts: vec![PathBuf::from("conflicted.md")],
    }
}

#[test]
fn dirty_observation_uses_the_success_envelope_with_actual_material_facts() {
    let result = GitPreconditionResult::dirty(&workspace(), &observation());
    assert_eq!(result.code, crate::i18n::CODE_OK);
    assert_eq!(result.data.kind, GitPreconditionKind::WorkspaceDirty);
    assert_eq!(result.data.tracked_count, 1);
    assert_eq!(result.data.untracked_count, 6);
    assert_eq!(result.data.conflict_count, 1);
    assert_eq!(
        result.data.tracked_changes,
        vec![PathBuf::from("tracked.md")]
    );
    assert_eq!(result.data.untracked.len(), 6);
    assert_eq!(result.data.conflicts, vec![PathBuf::from("conflicted.md")]);
    assert!(result.data.observed_at_ms > 0);
    assert!(result.data.observation_basis.contains("git status"));
    assert!(!result.message.is_empty());

    let wire = serde_json::to_value(&result).unwrap();
    assert_eq!(wire["code"], serde_json::json!(crate::i18n::CODE_OK));
    assert_eq!(wire["data"]["kind"], "workspaceDirty");
    assert!(wire["data"].get("observedAtMs").is_some());
    assert!(wire["data"].get("observationBasis").is_some());
    assert!(
        wire.get("msg").is_none(),
        "the envelope uses the existing message field"
    );
    assert!(wire.get("errorId").is_none());
    assert!(wire["data"].get("errorId").is_none());
}

#[test]
fn recognized_preconditions_are_classified_by_their_facts() {
    let workspace = workspace();
    let conflict = GitPreconditionResult::from_failure(
        &GitMaterialError::ConflictSource(vec![PathBuf::from("conflicted.md")]),
        &workspace,
    )
    .unwrap();
    assert_eq!(conflict.data.kind, GitPreconditionKind::WorkspaceConflict);
    assert_eq!(conflict.data.conflict_count, 1);

    let in_progress = GitPreconditionResult::from_failure(
        &GitMaterialError::WorkspaceOperationInProgress(GitWorktreeOperation::Rebase {
            branch: "work".into(),
            original_head: "a".repeat(40),
            onto: "b".repeat(40),
        }),
        &workspace,
    )
    .unwrap();
    assert_eq!(
        in_progress.data.kind,
        GitPreconditionKind::WorkspaceOperationInProgress
    );
    assert!(matches!(
        in_progress.data.operation,
        Some(GitWorktreeOperation::Rebase { .. })
    ));

    let changed = GitPreconditionResult::from_failure(
        &GitMaterialError::BasisChanged("material changed".into()),
        &workspace,
    )
    .unwrap();
    assert_eq!(changed.data.kind, GitPreconditionKind::BasisChanged);
    assert_eq!(changed.data.detail.as_deref(), Some("material changed"));

    let unsupported = GitPreconditionResult::from_failure(
        &GitMaterialError::UnsupportedExtension {
            operation: "rebase".into(),
            extension: "custom".into(),
        },
        &workspace,
    )
    .unwrap();
    assert_eq!(
        unsupported.data.kind,
        GitPreconditionKind::CapabilityUnsupported
    );

    let locked = GitPreconditionResult::from_failure(
        &GitMaterialError::IndexLocked("locked".into()),
        &workspace,
    )
    .unwrap();
    assert_eq!(locked.data.kind, GitPreconditionKind::ResourceCollision);
    let collision = GitPreconditionResult::from_failure(
        &GitMaterialError::WorktreeCollision(PathBuf::from("/fixture/other")),
        &workspace,
    )
    .unwrap();
    assert_eq!(collision.data.kind, GitPreconditionKind::ResourceCollision);
}

#[test]
fn unclassified_git_failures_remain_faults() {
    let workspace = workspace();
    for failure in [
        GitMaterialError::TimedOut("status"),
        GitMaterialError::CommandFailed("failed".into()),
        GitMaterialError::ReadFailed("failed".into()),
        GitMaterialError::SourceMissing(PathBuf::from("/fixture/missing")),
    ] {
        assert!(
            GitPreconditionResult::from_failure(&failure, &workspace).is_none(),
            "{failure:?} must keep its fault identity"
        );
    }
}

#[test]
fn request_violations_are_ordinary_refusals_not_preconditions_or_faults() {
    for failure in [
        GitMaterialError::InvalidAttemptId("bad".into()),
        GitMaterialError::UnsafeMaterialPath(PathBuf::from("../escape")),
        GitMaterialError::ManagedPathOutsideRoot(PathBuf::from("/outside")),
        GitMaterialError::WorkspaceIdentityMismatch("changed".into()),
    ] {
        assert!(failure.is_request_violation(), "{failure:?}");
        assert!(
            GitPreconditionResult::from_failure(&failure, &workspace()).is_none(),
            "{failure:?} is not a material precondition"
        );
    }
    for failure in [
        GitMaterialError::TimedOut("status"),
        GitMaterialError::CommandFailed("failed".into()),
        GitMaterialError::ReadFailed("failed".into()),
        GitMaterialError::DirtySource(observation()),
    ] {
        assert!(!failure.is_request_violation(), "{failure:?}");
    }
}

#[test]
fn a_chain_with_a_handling_failure_is_not_downgraded_to_a_precondition() {
    let failure = GitMaterialError::DirtySource(observation())
        .with_handling_failure(ErrorInput::message("secondary read failed"));
    assert!(GitPreconditionResult::from_failure(&failure, &workspace()).is_none());
    assert!(
        GitPreconditionResult::from_direct_failure(&failure, &workspace()).is_none(),
        "the operation could not confirm the observed state"
    );
}
