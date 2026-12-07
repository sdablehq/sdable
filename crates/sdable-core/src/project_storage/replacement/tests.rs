#![cfg(test)]

use super::*;
use crate::{
    project_storage::tests::{activate, project},
    storage_compatibility::{CompatibilityClass, preflight_project, project_requires_upgrade},
};

#[test]
fn three_pending_phases_survive_preparation_refusal() {
    let directory = tempfile::tempdir().unwrap();
    let project = project(directory.path(), "pending");
    activate(&project, "original");
    let paths = ProjectDataPaths::for_project(&project).unwrap();
    let source = paths.validate_active().unwrap();
    let request = "replacement-original";
    let file = receipt_path(&paths.management_root, request);
    for phase in [
        ReplacementPhase::Preparing,
        ReplacementPhase::BackedUp,
        ReplacementPhase::Sealed,
    ] {
        let receipt = ReplacementReceipt {
            request_id: request.into(),
            project_id: project.id.clone(),
            source: source.clone(),
            target: ActivationManifest {
                publication_id: "replacement".into(),
                kind: PublicationKind::MaintenanceUpgrade,
                ..source.clone()
            },
            source_checksum: "original-checksum".into(),
            plan: serde_json::json!({"requestId":request}),
            phase,
        };
        let bytes = serde_json::to_vec(&receipt).unwrap();
        fs::write(&file, &bytes).unwrap();
        let report = preflight_project(&project).unwrap();
        let error = project_requires_upgrade(&project).unwrap_err();
        assert_eq!(report.class, CompatibilityClass::Pending);
        let finding = &report.stores[0];
        let rejected = &error.context["stores"][0];
        assert_eq!(rejected["store"], finding.store);
        assert_eq!(rejected["class"], serde_json::json!(finding.class));
        assert_eq!(rejected["detail"], finding.detail);
        let diagnostic = finding.diagnostics.as_ref().unwrap();
        assert_eq!(
            rejected["diagnostics"]["data"]["context"],
            diagnostic["data"]["context"]
        );
        assert_eq!(
            diagnostic["data"]["context"],
            serde_json::json!({"requestId": request, "phase":phase})
        );
        assert!(
            error.diagnostic_data()["sources"]
                .to_string()
                .contains(&format!(
                    "Project maintenance pending: {request} ({phase:?})"
                ))
        );
        assert!(finding.detail.contains("original environment"));
        assert_eq!(fs::read(&file).unwrap(), bytes);
    }
}
