#![cfg(test)]
use super::*;

#[test]
fn dependency_polls_keep_one_occurrence_and_do_not_replace_original_diagnostics() {
    let pending: AttemptServiceBinding = serde_json::from_value(serde_json::json!({
        "projectId": "p", "changeId": "c", "attemptId": "a", "serviceId": "dependent",
        "runtimeRevision": 2, "runtimeBasisDigest": "same-startup", "runtimeInstanceName": "instance",
        "worktreePath": "/fixture", "state": "pending",
    })).unwrap();
    let mut diagnostics = BTreeMap::new();
    let mut first = pending.clone();
    dependency_failed(&mut first, &mut diagnostics);
    let mut reread = pending.clone();
    dependency_failed(&mut reread, &mut diagnostics);
    assert_eq!(first.diagnostic, reread.diagnostic);
    assert!(
        first.diagnostic.as_ref().unwrap()["data"]["errorId"]
            .as_str()
            .is_some()
    );

    let original = serde_json::json!({
        "code": 50511, "data": {"context": {"source": "original"}, "audit": "retained without errorId"},
        "message": "Original producer diagnostic",
    });
    let mut observed = pending;
    observed.diagnostic = Some(original.clone());
    dependency_failed(&mut observed, &mut diagnostics);
    assert_eq!(observed.diagnostic.as_ref(), Some(&original));
    let error =
        crate::response::error_from_response(observed.diagnostic.as_ref().unwrap()).unwrap();
    assert_eq!(error.diagnostic_data(), original["data"]);
    assert!(error.error_id().is_none());
}
