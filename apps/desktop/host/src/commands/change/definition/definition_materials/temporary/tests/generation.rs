#![cfg(test)]
use super::*;

#[test]
fn registered_generation_scope_is_exact_and_has_no_filesystem_side_effects() {
    let (root, _) = repository();
    let generation = "d".repeat(48);
    let scope = super::super::generation::GenerationScope::from_registered(
        &test_git(),
        root.path(),
        "session:owner",
        "request:one",
        &generation,
    )
    .unwrap();
    assert_eq!(
        scope.root,
        root.path()
            .canonicalize()
            .unwrap()
            .join(".sdable/runtime/definition")
            .join(&generation)
    );
    assert_eq!(scope.source, root.path().canonicalize().unwrap());
    assert_eq!(
        scope.common,
        test_git().git_common_directory(root.path()).unwrap()
    );
    assert!(!scope.root.exists());
    assert!(
        super::super::generation::GenerationScope::from_registered(
            &test_git(),
            root.path(),
            "session:owner",
            "request:one",
            "../bad"
        )
        .is_err()
    );
}
