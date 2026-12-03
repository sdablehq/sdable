#![cfg(test)]

use super::*;
use sdable_core::configuration_storage::SqliteConfiguration;

#[test]
fn project_inspection_reports_current_and_unrecognized_formats() {
    use CompatibilityClass::Unknown;
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    application_storage::prepare_application(root, &mut |_| Ok(())).unwrap();
    let path = application_storage::database_path(root);
    let project = Project {
        id: "current".to_owned().into(),
        name: "Current Project".into(),
        source_path: root.join("source"),
        sdable_path: root.join("source/.sdable"),
        management_path: root.join("projects/current"),
        git_status: sdable_core::GitStatus::Existing,
    };
    std::fs::create_dir_all(&project.source_path).unwrap();
    std::fs::create_dir_all(&project.management_path).unwrap();
    let registry = SqliteConfiguration::open(
        &path,
        ProjectRegistry::storage_identity(),
        ProjectRegistry::validate_storage,
    )
    .unwrap();
    registry
        .update(&registry.snapshot().unwrap().revision, |registry| {
            registry
                .register(project.clone())
                .map(|_| ())
                .map_err(|error| error.to_string())
        })
        .unwrap();
    crate::project_data::prepare_new(&project).unwrap();
    let project_path = project_storage::ProjectDataPaths::for_project(&project)
        .unwrap()
        .database;
    let report = inspect(root);
    let row = report
        .iter()
        .find(|row| row.project_name.as_deref() == Some("Current Project"))
        .unwrap();
    assert_eq!(row.status, Some(CompatibilityClass::Current));

    let db = Connection::open(&project_path).unwrap();
    db.pragma_update(None, "user_version", 63).unwrap();
    let row = project_finding(&project);
    assert_eq!(row.status, Some(Unknown));
    assert_eq!(row.stores[0].detail, "Unrecognized Project database format");
}

#[test]
fn original_restore_request_precedes_app_format_guidance() {
    use std::fs;
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    application_storage::prepare_application(root, &mut |_| Ok(())).unwrap();
    let database = application_storage::database_path(root);
    Connection::open(&database)
        .unwrap()
        .pragma_update(None, "user_version", 6)
        .unwrap();
    let path = root.join("state/migrations/application.json");
    let mut receipt: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    receipt["version"] = 2.into();
    receipt["targetLayout"] = 6.into();
    let original = fs::read(&database).unwrap();
    for (started, restored, phase) in [
        (false, false, None),
        (true, false, Some("restoreStarted")),
        (true, true, Some("restored")),
    ] {
        receipt["restoreStarted"] = started.into();
        receipt["restored"] = restored.into();
        let bytes = serde_json::to_vec(&receipt).unwrap();
        fs::write(&path, &bytes).unwrap();
        let failure = application_storage::prepare_application(root, &mut |_| Ok(())).unwrap_err();
        let finding = &inspect(root)[0];
        assert_eq!(finding.status, Some(CompatibilityClass::Unknown));
        if let Some(phase) = phase {
            let expected = serde_json::json!({"requestId":receipt["request"],"phase":phase});
            assert_eq!(failure.context, expected);
            assert_eq!(
                serde_json::to_value(&finding.original_request).unwrap(),
                expected
            );
        } else {
            assert!(finding.original_request.is_none());
        }
        assert_eq!(fs::read(&path).unwrap(), bytes);
        assert_eq!(fs::read(&database).unwrap(), original);
    }
}

#[test]
fn object_maintenance_receipts_survive_startup_and_diagnostics() {
    use std::fs;
    let sample: serde_json::Value =
        serde_json::from_str(include_str!("fixtures/object-receipts.json")).unwrap();
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    let source = root.join("preferences.json");
    for (key, input) in [
        ("upgradePrepared", "legacySource"),
        ("upgradeCompleted", "publishedSource"),
        ("restorePublished", "restoredSource"),
    ] {
        let receipt = &sample[key];
        let request = receipt["plan"]["requestId"].as_str().unwrap();
        let receipt_file = root.join(format!(".preferences.json.receipt-{request}.json"));
        let bytes = serde_json::to_vec_pretty(receipt).unwrap();
        fs::write(&receipt_file, &bytes).unwrap();
        let original = sample[input].as_str().unwrap().as_bytes();
        fs::write(&source, original).unwrap();
        let failure = application_storage::prepare_application(root, &mut |_| Ok(())).unwrap_err();
        let expected = serde_json::json!({"requestId":request,"phase":receipt["phase"]});
        assert_eq!(failure.context, expected);
        let findings = inspect(root);
        assert_eq!(
            serde_json::to_value(&findings[0].original_request).unwrap(),
            expected
        );
        assert_eq!(fs::read(&source).unwrap(), original);
        assert_eq!(fs::read(&receipt_file).unwrap(), bytes);
        assert!(!application_storage::database_path(root).exists());
    }
}
