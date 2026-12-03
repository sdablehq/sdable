#![cfg(test)]
use super::*;
#[test]
fn actual_workspace_accepts_path_alias_but_rejects_a_different_worktree() {
    let parent = tempfile::tempdir().unwrap();
    let different = tempfile::tempdir().unwrap();
    let bound = parent.path().canonicalize().unwrap();
    assert!(require_same_workspace(&bound, &parent.path().join(".")).is_ok());
    assert!(
        require_same_workspace(&bound, different.path())
            .unwrap_err()
            .is_rejection()
    );
    assert!(
        !require_same_workspace(&bound, &parent.path().join("missing"))
            .unwrap_err()
            .is_rejection()
    );
}
