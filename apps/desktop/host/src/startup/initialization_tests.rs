#![cfg(test)]
use super::*;
use tauri::Manager;

#[test]
fn failed_initialization_keeps_diagnostics_and_denies_business_commands() {
    for panic in [false, true] {
        let mut diagnostics = vec![];
        let initialized = initialize(&mut diagnostics, |_| -> Result<(), ErrorInput> {
            if panic {
                panic!("fixture initialization panic");
            }
            Err("fixture evidence load failure".into())
        });
        assert!(initialized.is_err());
        assert_eq!(diagnostics.len(), 1);
        assert!(diagnostics[0].technical_detail.contains("fixture"));
        for command in [
            "get_startup_diagnostics",
            "inspect_storage_status",
            "inspect_runtime_storage",
            "get_startup_preparation",
            "retry_startup_preparation",
            "request_preparation_exit",
            "get_app_exit_request",
            "resolve_app_exit",
            "force_quit_app",
        ] {
            assert!(command_allowed(false, command));
        }
        for command in ["list_projects", "create_guide", "delete_change"] {
            assert!(!command_allowed(false, command));
        }
    }
}

#[test]
fn classified_initialization_error_keeps_identity_and_data() {
    let mut diagnostics = vec![];
    let mut failure = ErrorScope::named("projectPreparation")
        .source(std::io::Error::other("fixture initialization cause"));
    failure.context = serde_json::json!({"phase": "publish"});
    let code = failure.code.get();

    let initialized = initialize(&mut diagnostics, |_| Err::<(), _>(failure.clone()));
    let returned = initialized.unwrap_err();

    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0].code, code);
    assert_eq!(diagnostics[0].scenario, "projectPreparation");
    assert_eq!(diagnostics[0].data["context"]["phase"], "publish");
    assert_eq!(
        diagnostics[0].data["sources"][0]["message"],
        "fixture initialization cause"
    );
    assert_eq!(diagnostics[0].technical_detail, failure.technical_detail);
    assert_eq!(returned.code.get(), code);
    assert_eq!(returned.diagnostic_data(), diagnostics[0].data);
}

#[test]
fn successful_initialization_returns_state_without_creating_diagnostics() {
    let mut diagnostics = vec![];

    let initialized = initialize(&mut diagnostics, |_| Ok::<_, ErrorInput>("ready"));

    assert_eq!(initialized.unwrap(), "ready");
    assert!(diagnostics.is_empty());
}

#[test]
fn preparation_retry_does_not_erase_app_diagnostics_without_a_log() {
    let app = tauri::test::mock_builder()
        .manage(StartupDiagnostics::default())
        .build(tauri::test::mock_context(tauri::test::noop_assets()))
        .unwrap();
    let state = app.state::<StartupDiagnostics>();
    let error = ErrorScope::named("startupInitializationFailed")
        .message("diagnostic directory is not writable");
    let id = error.error_id().unwrap().to_owned();
    state.append_host(StartupDiagnostic {
        id: id.clone(),
        code: error.code.get(),
        scenario: "startupInitializationFailed".into(),
        component: "hostTasks".into(),
        summary: "Local diagnostic attachment unavailable".into(),
        technical_detail: error.technical_detail.clone(),
        data: error.minimal_diagnostic_data(),
    });
    state.replace_preparation(app.handle(), Vec::new());
    let diagnostics = state.snapshot();
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0].id, id);
    assert_eq!(diagnostics[0].data["errorId"], id);
}
