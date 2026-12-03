#![cfg(test)]
use super::*;
use crate::control_plane::change::tests::{database_path, make_controller, reopen_controller};
use sdable_core::{
    authority::{AuthorityStore, ChangeRecord, CommandId},
    evidence::EvidenceError,
};
fn fixture() -> (tempfile::TempDir, ChangeController, ChangeRecord, String) {
    let directory = tempfile::tempdir().unwrap();
    let project = ProjectId::from("p".to_owned());
    let mut authority = AuthorityStore::default();
    let draft = authority
        .create_change_with_description(
            &project,
            CommandId::from("create".to_owned()),
            "Capture admission".into(),
            "Human capture admission".into(),
            vec![],
            vec![],
            vec![],
            Some("main".into()),
        )
        .unwrap();
    let change = authority
        .begin_running_with_basis(
            &project,
            &draft.id,
            CommandId::from("run".to_owned()),
            draft.revision,
            AttemptId::from("attempt".to_owned()),
            draft.workspace.id.clone().unwrap(),
            "main".into(),
            "head".into(),
            "catalog".into(),
            vec![],
        )
        .unwrap();
    let controller = make_controller(authority, directory.path().join("authority.json"));
    let image = controller
        .retain_image(&project, "data:image/png;base64,AQID")
        .unwrap()
        .to_string();
    (directory, controller, change, image)
}

fn request(
    change: &ChangeRecord,
    content: &str,
    summary: &str,
    command: &str,
) -> CaptureEvidenceAdmission {
    CaptureEvidenceAdmission {
        project: ProjectId::from("p".to_owned()),
        change: change.id.clone(),
        attempt: AttemptId::from("attempt".to_owned()),
        session: SessionId::from("session".to_owned()),
        material_basis: "basis".into(),
        capture_id: "capture".into(),
        summary: summary.into(),
        content: content.into(),
        bindings: vec![],
        command: command.into(),
    }
}

#[test]
fn capture_domain_owner_validates_summary_and_keeps_replay_immutable() {
    let (_directory, controller, change, image) = fixture();
    let project = ProjectId::from("p".to_owned());
    let scope = ActionReadScope::Change(change.id.clone());
    let path = database_path(&controller, &project);
    let connection = rusqlite::Connection::open(&path).unwrap();
    let history_count = || {
        connection
            .query_row("SELECT COUNT(*) FROM change_history_events", [], |row| {
                row.get::<_, i64>(0)
            })
            .unwrap()
    };
    let before = history_count();
    let mut mismatched = request(&change, &image, "Original capture", "stale-admission");
    mismatched.attempt = AttemptId::from("other".to_owned());
    let rejected = controller.admit_capture_evidence(mismatched).unwrap_err();
    assert!(matches!(
        rejected.find_source::<EvidenceError>(),
        Some(EvidenceError::EvidenceAuthorityMismatch)
    ));
    for invalid in ["", "   ", "two\nparagraphs"] {
        let error = controller
            .admit_capture_evidence(request(&change, &image, invalid, "capture-submit"))
            .unwrap_err();
        assert!(matches!(
            error.find_source::<EvidenceError>(),
            Some(EvidenceError::InvalidSummary)
        ));
        let work = controller
            .read_fixture_domains(&project, &scope.fixture_selection())
            .unwrap();
        assert!(
            work.evidence
                .evidence_for_change(&project, &change.id)
                .is_empty()
        );
        assert!(work.actions.executions_for_project(&project).is_empty());
        assert_eq!(history_count(), before);
    }
    let record = controller
        .admit_capture_evidence(request(
            &change,
            &image,
            "  Actual capture; native scope remains explicit  ",
            "capture-submit",
        ))
        .unwrap();
    assert_eq!(
        record.summary.as_deref(),
        Some("Actual capture; native scope remains explicit")
    );
    assert_eq!(record.source, EvidenceSource::HumanAdmission);
    let work = controller
        .read_fixture_domains(&project, &scope.fixture_selection())
        .unwrap();
    let action = work
        .actions
        .execution(&ActionExecutionId::from(
            "human-evidence-admission:capture-submit".to_owned(),
        ))
        .unwrap();
    assert_eq!(action.source_command_id.as_deref(), Some("capture-submit"));
    assert_eq!(action.status, ActionStatus::Completed);
    let committed_history = history_count();
    assert_eq!(
        controller
            .admit_capture_evidence(request(
                &change,
                &image,
                "Actual capture; native scope remains explicit",
                "capture-submit"
            ))
            .unwrap(),
        record
    );
    let before_conflict = serde_json::to_value(&work.evidence).unwrap();
    let conflict = controller
        .admit_capture_evidence(request(
            &change,
            &image,
            "Changed observation",
            "capture-submit",
        ))
        .unwrap_err();
    assert!(
        matches!(conflict.find_source::<EvidenceError>(), Some(EvidenceError::CommandPayloadMismatch(command)) if command == "capture-submit")
    );
    assert_eq!(
        serde_json::to_value(
            &controller
                .read_fixture_domains(&project, &scope.fixture_selection())
                .unwrap()
                .evidence
        )
        .unwrap(),
        before_conflict
    );
    assert_eq!(history_count(), committed_history);
    drop(controller);
    let reopened = reopen_controller(path);
    assert_eq!(
        reopened
            .replay_capture_admission(
                &project,
                &change.id,
                "capture",
                &[],
                "Actual capture; native scope remains explicit",
                "capture-submit",
            )
            .unwrap()
            .unwrap(),
        record
    );
}
