#![cfg(test)]
use super::*;

#[test]
fn load_errors_and_panics_become_diagnostics() {
    let mut diagnostics = Vec::new();
    let failed: Vec<String> = load_or_default(&mut diagnostics, "failed", || {
        Err::<Vec<String>, _>("invalid data")
    });
    let panicked: Vec<String> = load_or_default(&mut diagnostics, "panicked", || {
        panic!("broken loader");
        #[allow(unreachable_code)]
        Ok::<Vec<String>, ErrorInput>(Vec::new())
    });
    assert!(failed.is_empty());
    assert!(panicked.is_empty());
    assert_eq!(diagnostics.len(), 2);
    assert_eq!(
        diagnostics[0].code,
        ErrorScope::named("startupLoadFailed")
            .descriptor()
            .code
            .get()
    );
    assert_eq!(
        diagnostics[1].code,
        ErrorScope::named("startupPanicked").descriptor().code.get()
    );
    assert_eq!(diagnostics[0].scenario, "startup.load");
    assert_eq!(diagnostics[1].scenario, "startup.panic");
    assert!(diagnostics[0].technical_detail.contains("invalid data"));
    assert!(diagnostics[1].technical_detail.contains("broken loader"));
    assert_eq!(diagnostics[0].data["scenario"], "startup.load");
    assert_eq!(diagnostics[1].data["scenario"], "startup.panic");
}

#[test]
fn typed_load_and_operation_failures_keep_source_identity_and_causes() {
    let mut diagnostics = Vec::new();
    let mut cause = ErrorScope::named("projectPreparation")
        .source(std::io::Error::other("fixture storage source"));
    cause.context = serde_json::json!({"object": "project.layout", "version": 2});
    let code = cause.code.get();
    let _: Vec<String> = load_or_default(&mut diagnostics, "project", || {
        Err::<Vec<String>, _>(cause.clone())
    });
    capture_result(&mut diagnostics, "recovery", "reconcile", || {
        Err::<(), _>(cause.clone())
    });

    assert_eq!(diagnostics[0].code, code);
    assert_eq!(diagnostics[0].scenario, "projectPreparation");
    assert_eq!(diagnostics[0].data["context"]["object"], "project.layout");
    assert_eq!(
        diagnostics[0].data["sources"][0]["message"],
        "fixture storage source"
    );
    assert_eq!(diagnostics[1].code, code);
    assert_eq!(diagnostics[1].scenario, "projectPreparation");
    assert_eq!(
        diagnostics[1].data["sources"][0]["message"],
        "fixture storage source"
    );
    assert!(diagnostics[0].data["scopes"].as_array().unwrap().len() >= 2);
}

#[test]
fn a_failed_load_prevents_default_state_from_overwriting_the_store() {
    let mut diagnostics = Vec::new();
    let _: Vec<String> = load_or_default(&mut diagnostics, "agents", || {
        Err::<Vec<String>, _>("invalid persisted routes")
    });
    let mut persisted = false;

    capture_result(&mut diagnostics, "agents", "persistence", || {
        persisted = true;
        Ok::<(), ErrorInput>(())
    });

    assert!(!persisted);
    assert_eq!(diagnostics.len(), 1);
}

#[test]
fn successful_loader_and_operation_leave_diagnostics_unchanged() {
    let mut diagnostics = Vec::new();
    let loaded = load_or_default(&mut diagnostics, "agents", || {
        Ok::<_, ErrorInput>(vec!["agent".to_owned()])
    });
    capture_result(&mut diagnostics, "recovery", "start", || {
        Ok::<_, ErrorInput>(())
    });

    assert_eq!(loaded, vec!["agent"]);
    assert!(diagnostics.is_empty());
}

#[test]
fn standard_error_is_adapted_at_the_startup_owner_with_its_source() {
    let mut diagnostics = Vec::new();
    let _: Vec<String> = load_or_default(&mut diagnostics, "agentMetadata", || {
        Err::<Vec<String>, _>(std::io::Error::other("fixture loader io failure"))
    });

    assert_eq!(
        diagnostics[0].code,
        ErrorScope::named("startupLoadFailed")
            .descriptor()
            .code
            .get()
    );
    assert_eq!(
        diagnostics[0].data["sources"][0]["message"],
        "fixture loader io failure"
    );
}
