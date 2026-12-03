#![cfg(test)]
use super::*;
use std::cell::Cell;

#[test]
fn diagnostic_projection_failure_stays_with_original_occurrence_without_republishing() {
    for outcome in 0..3 {
        let app = tauri::test::mock_builder()
            .manage(crate::startup::StartupDiagnostics::default())
            .build(tauri::test::mock_context(tauri::test::noop_assets()))
            .unwrap();
        let source = ErrorScope::named("enqueue_session_message").message("queue claim failed");
        let id = source.error_id().unwrap().to_owned();
        let deliveries = Cell::new(0);
        let _ = report_with_projection(app.handle(), "hostTasks", source.clone(), |_| {
            deliveries.set(deliveries.get() + 1);
            match outcome {
                0 => Ok(()),
                1 => Err(ErrorInput::from("diagnostic event delivery failed")),
                _ => panic!("diagnostic event delivery panicked"),
            }
        });
        assert_eq!(deliveries.get(), 1);
        let snapshots =
            crate::startup::diagnostic_snapshot(&app.state::<crate::startup::StartupDiagnostics>());
        let current = snapshots.iter().find(|value| value.id == id).unwrap();
        assert_eq!(current.code, source.code.get());
        assert_eq!(current.data["errorId"], id);
        assert_eq!(current.technical_detail, source.technical_detail);
        let projection_failures = current.data["handlingErrors"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|handling| {
                handling["data"]["technicalDetail"]
                    .as_str()
                    .is_some_and(|detail| detail.contains("diagnostic event delivery"))
            })
            .count();
        assert_eq!(projection_failures, usize::from(outcome != 0));
    }
}

#[test]
fn owner_close_is_not_an_incident_but_its_handling_failure_remains_visible() {
    let app = tauri::test::mock_builder()
        .manage(crate::startup::StartupDiagnostics::default())
        .build(tauri::test::mock_context(tauri::test::noop_assets()))
        .unwrap();
    let stopped = ErrorScope::named("refresh_agent_models").capture(
        crate::control_plane::resource_closing::ResourceClosing::interrupted("fixture owner"),
    );
    let id = stopped.error_id().unwrap().to_owned();
    let returned = report_with_projection(app.handle(), "hostTasks", stopped, |_| {
        panic!("normal close was published")
    });
    assert_eq!(returned.error_id(), Some(id.as_str()));
    assert!(
        app.state::<crate::startup::StartupDiagnostics>()
            .snapshot()
            .is_empty()
    );
    let mut failed = returned;
    failed.handling_failed(ErrorScope::named("processTaskFailed").message("cleanup failed"));
    let deliveries = Cell::new(0);
    let retained = report_with_projection(app.handle(), "hostTasks", failed, |_| {
        deliveries.set(deliveries.get() + 1);
        Ok(())
    });
    assert_eq!(deliveries.get(), 1);
    assert_eq!(retained.error_id(), Some(id.as_str()));
    assert_eq!(
        app.state::<crate::startup::StartupDiagnostics>()
            .snapshot()
            .len(),
        1
    );
}
