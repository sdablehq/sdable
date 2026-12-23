#![cfg(test)]
use super::*;
use std::cell::Cell;

#[test]
fn every_builtin_runtime_uses_its_declared_source() {
    let configuration = AgentConfiguration::default();
    for definition in integration_definitions_for(&configuration) {
        for option in definition.runtime_options {
            if definition.adapter == "cursor" {
                assert_eq!(option.id, "cursor-sdk");
                continue;
            }
            let shell_calls = Cell::new(0);
            let app_calls = Cell::new(0);
            let program = runtime_option_executable_with::<Option<PathBuf>>(
                &definition.adapter,
                &option.id,
                |command| {
                    shell_calls.set(shell_calls.get() + 1);
                    assert_eq!(
                        command,
                        agent_definition(&definition.adapter).unwrap().command
                    );
                    Ok(Some(PathBuf::from("/declared-shell-command")))
                },
                || {
                    app_calls.set(app_calls.get() + 1);
                    Ok(Some(PathBuf::from("/declared-app-entrypoint")))
                },
            )
            .unwrap()
            .unwrap();
            if option.id == CODEX_APP_RUNTIME {
                assert_eq!(program, PathBuf::from("/declared-app-entrypoint"));
                assert_eq!((shell_calls.get(), app_calls.get()), (0, 1));
            } else {
                assert_eq!(program, PathBuf::from("/declared-shell-command"));
                assert_eq!((shell_calls.get(), app_calls.get()), (1, 0));
            }
        }
    }
}

#[test]
fn a_source_failure_does_not_borrow_another_runtime() {
    let error = runtime_option_executable_with::<Option<PathBuf>>(
        "codex",
        CODEX_APP_RUNTIME,
        |_| panic!("App failure must not select the shell CLI"),
        || Err("App declaration is invalid".into()),
    )
    .unwrap_err();
    assert_eq!(error.as_error().to_string(), "App declaration is invalid");
    for definition in AGENTS {
        if definition.id == "cursor" {
            continue;
        }
        let option = integration_definition(definition.id)
            .unwrap()
            .runtime_options
            .remove(0);
        let error = runtime_option_executable_with::<Option<PathBuf>>(
            definition.id,
            &option.id,
            |_| Err("login shell failed".into()),
            || panic!("CLI failure must not select an App"),
        )
        .unwrap_err();
        assert_eq!(error.as_error().to_string(), "login shell failed");
        assert!(
            runtime_option_executable_with::<Option<PathBuf>>(
                definition.id,
                &option.id,
                |_| Ok(None),
                || panic!("missing CLI must remain missing"),
            )
            .unwrap()
            .is_none()
        );
    }
}
